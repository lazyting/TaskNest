use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::error::{AppError, AppResult};
use crate::models::occurrence::{STATUS_DONE, STATUS_TODO};
use crate::models::subtask::{
    Subtask, SubtaskDraft, SubtaskUpdateResult, UpdateSubtaskInput, MAX_SUBTASKS,
    MAX_SUBTASK_TITLE_CHARS,
};
use crate::models::task::TASK_TYPE_NORMAL;
use crate::services::{overdue_service, settings_service};
use crate::AppState;

/// 查询子项时统一的 SELECT 片段（JOIN 执行记录以带出 task_id）
const SUBTASK_SELECT: &str = "SELECT s.id, s.occurrence_id, o.task_id, s.title, s.is_done, s.done_at, s.sort_order, s.created_at, s.updated_at \
     FROM task_subtasks s JOIN task_occurrences o ON o.id = s.occurrence_id";

fn subtask_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Subtask> {
    Ok(Subtask {
        id: row.get("id")?,
        occurrence_id: row.get("occurrence_id")?,
        task_id: row.get("task_id")?,
        title: row.get("title")?,
        is_done: row.get::<_, i64>("is_done")? != 0,
        done_at: row.get("done_at")?,
        sort_order: row.get("sort_order")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn normalize_title(title: &str) -> AppResult<String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("子项名称不能为空".into()));
    }
    if trimmed.chars().count() > MAX_SUBTASK_TITLE_CHARS {
        return Err(AppError::Validation(format!(
            "子项名称不能超过 {MAX_SUBTASK_TITLE_CHARS} 个字符"
        )));
    }
    Ok(trimmed.to_string())
}

fn ensure_normal_task(task_type: i64) -> AppResult<()> {
    if task_type == TASK_TYPE_NORMAL {
        Ok(())
    } else {
        Err(AppError::Validation("周期任务暂不支持子项".into()))
    }
}

fn task_type_of(conn: &Connection, task_id: i64) -> AppResult<i64> {
    let task_type: Option<i64> = conn
        .query_row("SELECT task_type FROM tasks WHERE id = ?1", [task_id], |row| {
            row.get(0)
        })
        .optional()?;
    task_type.ok_or_else(|| AppError::NotFound(format!("任务 #{task_id}")))
}

/// 普通待办唯一的执行记录 ID
fn normal_occurrence_id(conn: &Connection, task_id: i64) -> AppResult<i64> {
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM task_occurrences WHERE task_id = ?1 ORDER BY id ASC LIMIT 1",
            [task_id],
            |row| row.get(0),
        )
        .optional()?;
    id.ok_or_else(|| AppError::NotFound(format!("任务 #{task_id} 的执行记录")))
}

// ---------------------------------------------------------------------------
// 查询
// ---------------------------------------------------------------------------

/// 批量加载多条执行记录的子项（按 sort_order、id 排序），供 OccurrenceDto 填充
pub fn load_for_occurrences(
    conn: &Connection,
    occurrence_ids: &[i64],
) -> AppResult<HashMap<i64, Vec<Subtask>>> {
    let mut map: HashMap<i64, Vec<Subtask>> = HashMap::new();
    let mut ids: Vec<i64> = occurrence_ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    // 分批查询，避免超过 SQLite 绑定参数数量上限
    for chunk in ids.chunks(400) {
        let placeholders = vec!["?"; chunk.len()].join(", ");
        let sql = format!(
            "{SUBTASK_SELECT} WHERE s.occurrence_id IN ({placeholders}) \
             ORDER BY s.occurrence_id ASC, s.sort_order ASC, s.id ASC"
        );
        let values: Vec<rusqlite::types::Value> = chunk
            .iter()
            .map(|id| rusqlite::types::Value::Integer(*id))
            .collect();
        let mut stmt = conn.prepare(&sql)?;
        let mapped = stmt.query_map(rusqlite::params_from_iter(values.iter()), subtask_from_row)?;
        for item in mapped {
            let subtask = item?;
            map.entry(subtask.occurrence_id).or_default().push(subtask);
        }
    }
    Ok(map)
}

/// 读取单个子项
pub fn get_subtask(conn: &Connection, id: i64) -> AppResult<Subtask> {
    let sql = format!("{SUBTASK_SELECT} WHERE s.id = ?1");
    let mut stmt = conn.prepare_cached(&sql)?;
    let mut rows = stmt.query([id])?;
    match rows.next()? {
        Some(row) => Ok(subtask_from_row(row)?),
        None => Err(AppError::NotFound(format!("子项 #{id}"))),
    }
}

/// 查询某个待办（普通任务）的全部子项
pub fn list_subtasks(conn: &Connection, task_id: i64) -> AppResult<Vec<Subtask>> {
    ensure_normal_task(task_type_of(conn, task_id)?)?;
    let occurrence_id = normal_occurrence_id(conn, task_id)?;
    let sql = format!(
        "{SUBTASK_SELECT} WHERE s.occurrence_id = ?1 ORDER BY s.sort_order ASC, s.id ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mapped = stmt.query_map([occurrence_id], subtask_from_row)?;
    let mut list = Vec::new();
    for item in mapped {
        list.push(item?);
    }
    Ok(list)
}

// ---------------------------------------------------------------------------
// 与任务创建 / 修改同步（任务表单保存子项全量列表）
// ---------------------------------------------------------------------------

/// 把创建入参中的标题列表转换为新增草稿
pub fn drafts_from_titles(titles: &[String]) -> Vec<SubtaskDraft> {
    titles
        .iter()
        .map(|title| SubtaskDraft {
            id: None,
            title: title.clone(),
        })
        .collect()
}

/// 在调用方的事务内同步某条执行记录的子项列表（全量覆盖语义）：
/// - 带 id 的子项：校验归属后更新标题与排序，保留完成状态与完成时间；
/// - 不带 id 的子项：新增（未完成）；
/// - 未出现在列表中的已有子项：删除。
/// 不触发父任务的自动完成 / 重新打开（仅切换子项勾选时触发）。
pub fn sync_subtasks_tx(
    tx: &Transaction<'_>,
    occurrence_id: i64,
    drafts: &[SubtaskDraft],
    now: &str,
) -> AppResult<()> {
    if drafts.len() > MAX_SUBTASKS {
        return Err(AppError::Validation(format!(
            "每个任务最多支持 {MAX_SUBTASKS} 个子项"
        )));
    }

    let mut normalized: Vec<(Option<i64>, String)> = Vec::with_capacity(drafts.len());
    let mut seen_ids: HashSet<i64> = HashSet::new();
    for draft in drafts {
        let title = normalize_title(&draft.title)?;
        if let Some(id) = draft.id {
            if !seen_ids.insert(id) {
                return Err(AppError::Validation(format!("子项 #{id} 重复提交")));
            }
        }
        normalized.push((draft.id, title));
    }

    let existing: HashSet<i64> = {
        let mut stmt = tx.prepare("SELECT id FROM task_subtasks WHERE occurrence_id = ?1")?;
        let mapped = stmt.query_map([occurrence_id], |row| row.get::<_, i64>(0))?;
        let mut ids = HashSet::new();
        for item in mapped {
            ids.insert(item?);
        }
        ids
    };
    for id in &seen_ids {
        if !existing.contains(id) {
            return Err(AppError::NotFound(format!("子项 #{id}")));
        }
    }

    // 删除未保留的已有子项
    for id in &existing {
        if !seen_ids.contains(id) {
            tx.execute("DELETE FROM task_subtasks WHERE id = ?1", [id])?;
        }
    }

    // 按提交顺序写入排序；已有子项更新标题与排序，新增子项插入
    for (index, (id, title)) in normalized.iter().enumerate() {
        let order = index as i64;
        match id {
            Some(id) => {
                tx.execute(
                    "UPDATE task_subtasks SET title = ?1, sort_order = ?2, updated_at = ?3 WHERE id = ?4",
                    params![title, order, now, id],
                )?;
            }
            None => {
                tx.execute(
                    "INSERT INTO task_subtasks (occurrence_id, title, is_done, done_at, sort_order, created_at, updated_at) \
                     VALUES (?1, ?2, 0, NULL, ?3, ?4, ?4)",
                    params![occurrence_id, title, order, now],
                )?;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 单个子项操作（卡片勾选 / MCP）
// ---------------------------------------------------------------------------

/// 为指定待办（普通任务）追加一个子项
pub fn create_subtask(
    state: &AppState,
    task_id: i64,
    title: impl Into<String>,
) -> AppResult<Subtask> {
    let mut conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;
    let title = title.into();
    let title = normalize_title(&title)?;

    let tx = conn.transaction()?;
    ensure_normal_task(task_type_of(&tx, task_id)?)?;
    let occurrence_id = normal_occurrence_id(&tx, task_id)?;

    let count: i64 = tx.query_row(
        "SELECT COUNT(*) FROM task_subtasks WHERE occurrence_id = ?1",
        [occurrence_id],
        |row| row.get(0),
    )?;
    if count >= MAX_SUBTASKS as i64 {
        return Err(AppError::Validation(format!(
            "每个任务最多支持 {MAX_SUBTASKS} 个子项"
        )));
    }
    let sort_order: i64 = tx.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM task_subtasks WHERE occurrence_id = ?1",
        [occurrence_id],
        |row| row.get(0),
    )?;
    let now = overdue_service::now_utc_iso();
    tx.execute(
        "INSERT INTO task_subtasks (occurrence_id, title, is_done, done_at, sort_order, created_at, updated_at) \
         VALUES (?1, ?2, 0, NULL, ?3, ?4, ?4)",
        params![occurrence_id, title, sort_order, now],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    get_subtask(&conn, id)
}

/// 修改子项标题和 / 或完成状态。
///
/// 完成规则（与父任务联动）：
/// - 勾选后若所有子项都已完成，且父任务仍为待办 → 自动完成父任务并记录完成时间；
/// - 对已完成的任务取消勾选任意子项 → 父任务回到待办并清空完成时间；
/// - 父任务已取消时只更新子项本身，不改变父任务状态；
/// - 父任务允许在子项未全部完成时手动完成。
pub fn update_subtask(state: &AppState, input: UpdateSubtaskInput) -> AppResult<SubtaskUpdateResult> {
    let mut conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;

    let UpdateSubtaskInput { id, title, is_done } = input;
    if title.is_none() && is_done.is_none() {
        return Err(AppError::Validation("没有需要更新的内容".into()));
    }
    let new_title = match title {
        Some(t) => Some(normalize_title(&t)?),
        None => None,
    };

    let tx = conn.transaction()?;
    let current = get_subtask(&tx, id)?;
    ensure_normal_task(task_type_of(&tx, current.task_id)?)?;

    let now = overdue_service::now_utc_iso();
    if let Some(title) = &new_title {
        tx.execute(
            "UPDATE task_subtasks SET title = ?1, updated_at = ?2 WHERE id = ?3",
            params![title, now, current.id],
        )?;
    }

    let mut parent_status: i64 = tx.query_row(
        "SELECT status FROM task_occurrences WHERE id = ?1",
        [current.occurrence_id],
        |row| row.get(0),
    )?;
    let mut completed_parent = false;
    let mut reopened_parent = false;

    if let Some(done) = is_done {
        if done != current.is_done {
            let done_at: Option<String> = if done { Some(now.clone()) } else { None };
            tx.execute(
                "UPDATE task_subtasks SET is_done = ?1, done_at = ?2, updated_at = ?3 WHERE id = ?4",
                params![if done { 1 } else { 0 }, done_at, now, current.id],
            )?;
            if done && parent_status == STATUS_TODO {
                let remaining: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM task_subtasks WHERE occurrence_id = ?1 AND is_done = 0",
                    [current.occurrence_id],
                    |row| row.get(0),
                )?;
                if remaining == 0 {
                    // 全部子项勾完 = 自动完成父任务，同时清空手动开始时间（退出进行中）
                    tx.execute(
                        "UPDATE task_occurrences SET status = ?1, completed_at = ?2, started_at = NULL WHERE id = ?3",
                        params![STATUS_DONE, now, current.occurrence_id],
                    )?;
                    parent_status = STATUS_DONE;
                    completed_parent = true;
                }
            } else if !done && parent_status == STATUS_DONE {
                // 取消勾选子项会重新打开已完成任务，回到普通待办（不自动恢复进行中）
                tx.execute(
                    "UPDATE task_occurrences SET status = ?1, completed_at = NULL, started_at = NULL WHERE id = ?2",
                    params![STATUS_TODO, current.occurrence_id],
                )?;
                parent_status = STATUS_TODO;
                reopened_parent = true;
            }
        }
    }

    let subtask = get_subtask(&tx, current.id)?;
    tx.commit()?;

    Ok(SubtaskUpdateResult {
        subtask,
        task_id: current.task_id,
        occurrence_id: current.occurrence_id,
        parent_status,
        completed_parent,
        reopened_parent,
    })
}

/// 删除子项，返回被删除的子项（不触发父任务完成状态变化）
pub fn delete_subtask(state: &AppState, id: i64) -> AppResult<Subtask> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;
    let existing = get_subtask(&conn, id)?;
    conn.execute("DELETE FROM task_subtasks WHERE id = ?1", [id])?;
    Ok(existing)
}

// ---------------------------------------------------------------------------
// 单元测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Mutex;

    use super::*;
    use crate::database::migrations;
    use crate::models::task::{CreateTaskInput, TaskFilter, UpdateTaskInput};
    use crate::services::occurrence_service;
    use crate::services::task_service;

    fn test_state() -> AppState {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        migrations::run(&conn).unwrap();
        AppState {
            db: Mutex::new(conn),
            db_path: PathBuf::from(":memory:"),
        }
    }

    fn create_task(state: &AppState, plan_date: Option<&str>, subtasks: &[&str]) -> crate::models::task::Task {
        task_service::create_task(
            state,
            CreateTaskInput {
                title: "测试任务".into(),
                description: None,
                plan_date: plan_date.map(str::to_string),
                plan_time: None,
                due_date: None,
                due_time: None,
                reminder: None,
                subtasks: subtasks.iter().map(|s| s.to_string()).collect(),
            },
        )
        .unwrap()
    }

    fn occurrence_of(state: &AppState, task_id: i64) -> crate::models::occurrence::OccurrenceDto {
        let summaries = task_service::get_tasks(
            state,
            Some(TaskFilter {
                task_type: Some(TASK_TYPE_NORMAL),
                ..Default::default()
            }),
        )
        .unwrap();
        let summary = summaries.into_iter().find(|s| s.task.id == task_id).unwrap();
        let occ = summary.normal_occurrence.unwrap();
        // 同时确认直接按 ID 查询也能带出子项
        let conn = state.conn().unwrap();
        let direct = occurrence_service::get_occurrence_dto(&conn, occ.id).unwrap();
        assert_eq!(direct.id, occ.id);
        assert_eq!(direct.subtasks.len(), occ.subtasks.len());
        direct
    }

    #[test]
    fn create_task_with_subtasks_and_embed_in_dto() {
        let state = test_state();
        let task = create_task(&state, Some("2099-12-25"), &["订机票", "订酒店"]);
        let occ = occurrence_of(&state, task.id);
        assert_eq!(occ.subtasks.len(), 2);
        assert_eq!(occ.subtasks[0].title, "订机票");
        assert_eq!(occ.subtasks[0].sort_order, 0);
        assert_eq!(occ.subtasks[1].title, "订酒店");
        assert_eq!(occ.subtasks[1].sort_order, 1);
        assert_eq!(occ.subtasks[0].task_id, task.id);
        assert_eq!(occ.subtasks[0].occurrence_id, occ.id);
        assert!(!occ.subtasks[0].is_done);
    }

    #[test]
    fn toggle_auto_completes_parent_and_uncheck_reopens() {
        let state = test_state();
        let task = create_task(&state, None, &["甲", "乙"]);
        let occ = occurrence_of(&state, task.id);
        let (a, b) = (occ.subtasks[0].id, occ.subtasks[1].id);

        // 勾选第一个：父任务仍为待办
        let r1 = update_subtask(
            &state,
            UpdateSubtaskInput {
                id: a,
                title: None,
                is_done: Some(true),
            },
        )
        .unwrap();
        assert!(r1.subtask.is_done);
        assert!(r1.subtask.done_at.is_some());
        assert!(!r1.completed_parent);
        assert_eq!(r1.parent_status, STATUS_TODO);

        // 勾选最后一个：自动完成父任务
        let r2 = update_subtask(
            &state,
            UpdateSubtaskInput {
                id: b,
                title: None,
                is_done: Some(true),
            },
        )
        .unwrap();
        assert!(r2.completed_parent);
        assert_eq!(r2.parent_status, STATUS_DONE);
        let done_occ = occurrence_of(&state, task.id);
        assert_eq!(done_occ.status, STATUS_DONE);
        assert!(done_occ.completed_at.is_some());

        // 取消勾选已完成任务的子项：父任务重新打开
        let r3 = update_subtask(
            &state,
            UpdateSubtaskInput {
                id: a,
                title: None,
                is_done: Some(false),
            },
        )
        .unwrap();
        assert!(r3.reopened_parent);
        assert_eq!(r3.parent_status, STATUS_TODO);
        assert!(r3.subtask.done_at.is_none());
        let reopened = occurrence_of(&state, task.id);
        assert_eq!(reopened.status, STATUS_TODO);
        assert!(reopened.completed_at.is_none());

        // 父任务待办时取消勾选：不触发任何标记
        let r4 = update_subtask(
            &state,
            UpdateSubtaskInput {
                id: b,
                title: None,
                is_done: Some(false),
            },
        )
        .unwrap();
        assert!(!r4.reopened_parent);
        assert!(!r4.completed_parent);
    }

    #[test]
    fn manual_complete_and_cancelled_parent_rules() {
        let state = test_state();
        let task = create_task(&state, None, &["甲"]);
        let occ = occurrence_of(&state, task.id);
        let sub_id = occ.subtasks[0].id;

        // 父任务允许在子项未完成时手动完成
        let completed = task_service::complete_occurrence(&state, occ.id).unwrap();
        assert_eq!(completed.status, STATUS_DONE);

        // 已完成状态下再勾选子项：父任务保持完成，不变更状态
        let r = update_subtask(
            &state,
            UpdateSubtaskInput {
                id: sub_id,
                title: None,
                is_done: Some(true),
            },
        )
        .unwrap();
        assert!(!r.completed_parent);
        assert!(!r.reopened_parent);
        assert_eq!(r.parent_status, STATUS_DONE);

        // 取消勾选：父任务回到待办
        let r = update_subtask(
            &state,
            UpdateSubtaskInput {
                id: sub_id,
                title: None,
                is_done: Some(false),
            },
        )
        .unwrap();
        assert!(r.reopened_parent);
        assert_eq!(r.parent_status, STATUS_TODO);

        // 已取消的任务：勾选完所有子项也不会自动变为完成
        task_service::cancel_occurrence(&state, occ.id).unwrap();
        let r = update_subtask(
            &state,
            UpdateSubtaskInput {
                id: sub_id,
                title: None,
                is_done: Some(true),
            },
        )
        .unwrap();
        assert!(!r.completed_parent);
        assert!(!r.reopened_parent);
        assert_eq!(r.parent_status, 2);
    }

    #[test]
    fn update_task_syncs_subtasks_and_preserves_done_state() {
        let state = test_state();
        let task = create_task(&state, None, &["甲", "乙"]);
        let occ = occurrence_of(&state, task.id);
        let a_id = occ.subtasks[0].id;

        // 先勾选甲（父任务仍待办）
        update_subtask(
            &state,
            UpdateSubtaskInput {
                id: a_id,
                title: None,
                is_done: Some(true),
            },
        )
        .unwrap();

        // 编辑任务：甲改名保留，乙移除，新增丙（排在第二）
        let updated = task_service::update_task(
            &state,
            UpdateTaskInput {
                id: task.id,
                title: task.title.clone(),
                description: Some(task.description.clone()),
                plan_date: None,
                plan_time: None,
                due_date: None,
                due_time: None,
                default_due_time: None,
                end_date: None,
                reminder: None,
                subtasks: Some(vec![
                    SubtaskDraft {
                        id: Some(a_id),
                        title: "甲（改）".into(),
                    },
                    SubtaskDraft {
                        id: None,
                        title: "丙".into(),
                    },
                ]),
            },
        )
        .unwrap();
        assert_eq!(updated.id, task.id);

        let synced = occurrence_of(&state, task.id);
        assert_eq!(synced.subtasks.len(), 2);
        assert_eq!(synced.subtasks[0].id, a_id);
        assert_eq!(synced.subtasks[0].title, "甲（改）");
        assert!(synced.subtasks[0].is_done, "已有子项的完成状态应保留");
        assert_eq!(synced.subtasks[1].title, "丙");
        assert_eq!(synced.subtasks[1].sort_order, 1);
        assert!(!synced.subtasks[1].is_done);
        // 同步不会触发父任务自动完成
        assert_eq!(synced.status, STATUS_TODO);

        // 清空子项
        task_service::update_task(
            &state,
            UpdateTaskInput {
                id: task.id,
                title: task.title.clone(),
                description: None,
                plan_date: None,
                plan_time: None,
                due_date: None,
                due_time: None,
                default_due_time: None,
                end_date: None,
                reminder: None,
                subtasks: Some(vec![]),
            },
        )
        .unwrap();
        assert!(occurrence_of(&state, task.id).subtasks.is_empty());
    }

    #[test]
    fn create_update_delete_single_subtasks() {
        let state = test_state();
        let task = create_task(&state, None, &[]);
        let sub = create_subtask(&state, task.id, "  单独添加  ").unwrap();
        assert_eq!(sub.title, "单独添加");
        assert!(!sub.is_done);

        let renamed = update_subtask(
            &state,
            UpdateSubtaskInput {
                id: sub.id,
                title: Some("改名".into()),
                is_done: None,
            },
        )
        .unwrap();
        assert_eq!(renamed.subtask.title, "改名");
        assert!(!renamed.completed_parent);

        let listed = list_subtasks(&state.conn().unwrap(), task.id).unwrap();
        assert_eq!(listed.len(), 1);

        let deleted = delete_subtask(&state, sub.id).unwrap();
        assert_eq!(deleted.id, sub.id);
        assert!(list_subtasks(&state.conn().unwrap(), task.id).unwrap().is_empty());
        assert!(delete_subtask(&state, sub.id).is_err());
    }

    #[test]
    fn validation_and_scope_rules() {
        let state = test_state();
        let task = create_task(&state, None, &[]);

        // 空标题 / 超长标题
        assert!(create_subtask(&state, task.id, "   ").unwrap_err().to_string().contains("不能为空"));
        assert!(create_subtask(&state, task.id, &"长".repeat(201))
            .unwrap_err()
            .to_string()
            .contains("不能超过"));

        // 没有需要更新的内容
        let sub = create_subtask(&state, task.id, "子项").unwrap();
        let err = update_subtask(
            &state,
            UpdateSubtaskInput {
                id: sub.id,
                title: None,
                is_done: None,
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("没有需要更新"));

        // 同步：重复 id / 不属于本任务的 id / 空标题 / 超过上限
        let err = task_service::update_task(
            &state,
            UpdateTaskInput {
                id: task.id,
                title: task.title.clone(),
                description: None,
                plan_date: None,
                plan_time: None,
                due_date: None,
                due_time: None,
                default_due_time: None,
                end_date: None,
                reminder: None,
                subtasks: Some(vec![
                    SubtaskDraft {
                        id: Some(sub.id),
                        title: "一".into(),
                    },
                    SubtaskDraft {
                        id: Some(sub.id),
                        title: "二".into(),
                    },
                ]),
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("重复提交"));

        let err = task_service::update_task(
            &state,
            UpdateTaskInput {
                id: task.id,
                title: task.title.clone(),
                description: None,
                plan_date: None,
                plan_time: None,
                due_date: None,
                due_time: None,
                default_due_time: None,
                end_date: None,
                reminder: None,
                subtasks: Some(vec![SubtaskDraft {
                    id: Some(999999),
                    title: "不存在".into(),
                }]),
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("未找到"));

        let too_many: Vec<SubtaskDraft> = (0..(MAX_SUBTASKS + 1))
            .map(|i| SubtaskDraft {
                id: None,
                title: format!("子项 {i}"),
            })
            .collect();
        let err = task_service::update_task(
            &state,
            UpdateTaskInput {
                id: task.id,
                title: task.title.clone(),
                description: None,
                plan_date: None,
                plan_time: None,
                due_date: None,
                due_time: None,
                default_due_time: None,
                end_date: None,
                reminder: None,
                subtasks: Some(too_many),
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("最多支持"));

        // 周期任务不支持子项
        let repeat_task = crate::services::repeat_service::create_repeat_task(
            &state,
            crate::models::task::CreateRepeatTaskInput {
                title: "每天喝水".into(),
                description: None,
                repeat_type: crate::models::task::REPEAT_DAILY,
                repeat_rule: crate::models::task::RepeatRule::Daily,
                start_date: "2026-12-20".into(),
                end_date: None,
                default_due_time: None,
                reminder: None,
            },
        )
        .unwrap();
        let err = create_subtask(&state, repeat_task.id, "多喝水").unwrap_err();
        assert!(err.to_string().contains("周期任务暂不支持子项"));
        assert!(list_subtasks(&state.conn().unwrap(), repeat_task.id)
            .unwrap_err()
            .to_string()
            .contains("周期任务暂不支持子项"));
    }

    #[test]
    fn deleting_task_cascades_subtasks() {
        let state = test_state();
        let task = create_task(&state, None, &["甲", "乙"]);
        let occ = occurrence_of(&state, task.id);
        assert_eq!(occ.subtasks.len(), 2);

        task_service::delete_task(&state, task.id).unwrap();
        let conn = state.conn().unwrap();
        let subtask_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM task_subtasks", [], |row| row.get(0))
            .unwrap();
        let occurrence_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM task_occurrences", [], |row| row.get(0))
            .unwrap();
        assert_eq!(subtask_count, 0);
        assert_eq!(occurrence_count, 0);
    }

    #[test]
    fn locked_state_rejects_subtask_writes() {
        let state = test_state();
        let task = create_task(&state, None, &["甲"]);
        let occ = occurrence_of(&state, task.id);
        let sub_id = occ.subtasks[0].id;
        {
            let conn = state.conn().unwrap();
            settings_service::set_raw(&conn, "locked", "true").unwrap();
        }
        assert!(create_subtask(&state, task.id, "乙").unwrap_err().to_string().contains("已锁定"));
        let err = update_subtask(
            &state,
            UpdateSubtaskInput {
                id: sub_id,
                title: None,
                is_done: Some(true),
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("已锁定"));
        assert!(delete_subtask(&state, sub_id).unwrap_err().to_string().contains("已锁定"));
        // 读取不受锁定影响
        assert_eq!(list_subtasks(&state.conn().unwrap(), task.id).unwrap().len(), 1);
    }
}
