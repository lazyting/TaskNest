use std::collections::HashMap;

use rusqlite::Connection;

use crate::error::{AppError, AppResult};
use crate::models::subtask::{MAX_SUBTASKS, MAX_SUBTASK_TITLE_CHARS};
use crate::models::task::{CreateTaskInput, Task};
use crate::models::work_item::{
    work_item_from_row, ConvertWorkItemInput, CreateWorkItemInput, LinkedTaskSummary,
    UpdateWorkItemInput, WorkItem, WorkItemFilter, WorkItemTaskDraft, ISSUE_STATUS_CLOSED,
    ISSUE_STATUS_RESOLVED, PRIORITY_HIGH, PRIORITY_LOW, PRIORITY_MEDIUM, PRIORITY_URGENT,
    REQUIREMENT_STATUS_DONE, REQUIREMENT_STATUS_SHELVED, WORK_ITEM_KIND_ISSUE,
    WORK_ITEM_KIND_REQUIREMENT, WORK_ITEM_SELECT_COLUMNS,
};
use crate::services::{overdue_service, settings_service, task_service, workspace_service};
use crate::AppState;

const MAX_TITLE_CHARS: usize = 200;
const MAX_DESCRIPTION_CHARS: usize = 5000;

/// 描述中列表行的前缀标记（行首去除空白后匹配）
const SUBTASK_LINE_MARKERS: [&str; 3] = ["- ", "* ", "• "];

// ---------------------------------------------------------------------------
// 校验与辅助
// ---------------------------------------------------------------------------

/// 用户可见称谓：0 问题，1 想法（内部仍沿用 issue / requirement 命名）
pub fn kind_name(kind: i64) -> &'static str {
    match kind {
        WORK_ITEM_KIND_ISSUE => "问题",
        WORK_ITEM_KIND_REQUIREMENT => "想法",
        _ => "事项",
    }
}

pub fn validate_kind(kind: i64) -> AppResult<()> {
    if kind == WORK_ITEM_KIND_ISSUE || kind == WORK_ITEM_KIND_REQUIREMENT {
        Ok(())
    } else {
        Err(AppError::Validation(
            "清单类型无效：0 为问题跟进，1 为想法清单".into(),
        ))
    }
}

/// 各清单允许的状态范围：问题 0..=3，需求 0..=4
pub fn validate_status(kind: i64, status: i64) -> AppResult<()> {
    let max = match kind {
        WORK_ITEM_KIND_ISSUE => ISSUE_STATUS_CLOSED,
        WORK_ITEM_KIND_REQUIREMENT => REQUIREMENT_STATUS_SHELVED,
        _ => return Err(AppError::Validation("清单类型无效".into())),
    };
    if !(0..=max).contains(&status) {
        return Err(AppError::Validation(format!(
            "{}状态无效：{status}",
            kind_name(kind)
        )));
    }
    Ok(())
}

/// 是否为终态：问题「已解决 / 已关闭」，需求「已完成 / 已搁置」（进入终态记录 closed_at）
pub fn is_closed_status(kind: i64, status: i64) -> bool {
    match kind {
        WORK_ITEM_KIND_ISSUE => status == ISSUE_STATUS_RESOLVED || status == ISSUE_STATUS_CLOSED,
        WORK_ITEM_KIND_REQUIREMENT => {
            status == REQUIREMENT_STATUS_DONE || status == REQUIREMENT_STATUS_SHELVED
        }
        _ => false,
    }
}

fn validate_priority(priority: i64) -> AppResult<()> {
    if matches!(priority, PRIORITY_LOW | PRIORITY_MEDIUM | PRIORITY_HIGH | PRIORITY_URGENT) {
        Ok(())
    } else {
        Err(AppError::Validation(format!(
            "优先级无效：{priority}（0 低、1 中、2 高、3 紧急）"
        )))
    }
}

fn normalize_title(kind: i64, title: &str) -> AppResult<String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(format!(
            "{}标题不能为空",
            kind_name(kind)
        )));
    }
    if trimmed.chars().count() > MAX_TITLE_CHARS {
        return Err(AppError::Validation(format!(
            "{}标题不能超过 {MAX_TITLE_CHARS} 个字符",
            kind_name(kind)
        )));
    }
    Ok(trimmed.to_string())
}

fn normalize_description(description: Option<String>) -> AppResult<String> {
    let trimmed = description.unwrap_or_default().trim().to_string();
    if trimmed.chars().count() > MAX_DESCRIPTION_CHARS {
        return Err(AppError::Validation(format!(
            "描述不能超过 {MAX_DESCRIPTION_CHARS} 个字符"
        )));
    }
    Ok(trimmed)
}

// ---------------------------------------------------------------------------
// 清单管理（单人模式；查询与写入均按当前工作空间隔离，为团队协作预留）
// ---------------------------------------------------------------------------

/// 读取单条清单条目（限定在当前空间内），并带出其关联的待办摘要
pub fn get_work_item(conn: &Connection, id: i64) -> AppResult<WorkItem> {
    let ctx = workspace_service::current_context(conn)?;
    let sql = format!(
        "SELECT {WORK_ITEM_SELECT_COLUMNS} FROM work_items WHERE id = ?1 AND workspace_id = ?2"
    );
    let mut item = {
        let mut stmt = conn.prepare_cached(&sql)?;
        let mut rows = stmt.query(rusqlite::params![id, ctx.workspace_id])?;
        match rows.next()? {
            Some(row) => work_item_from_row(row)?,
            None => return Err(AppError::NotFound(format!("清单条目 #{id}"))),
        }
    };
    let mut linked = load_linked_tasks(conn, &[item.id])?;
    item.linked_tasks = linked.remove(&item.id).unwrap_or_default();
    Ok(item)
}

/// 批量加载清单条目关联的待办摘要（按待办 id 升序；仅普通待办会建立来源关联）
fn load_linked_tasks(
    conn: &Connection,
    work_item_ids: &[i64],
) -> AppResult<HashMap<i64, Vec<LinkedTaskSummary>>> {
    let mut map: HashMap<i64, Vec<LinkedTaskSummary>> = HashMap::new();
    let mut ids: Vec<i64> = work_item_ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    // 分批查询，避免超过 SQLite 绑定参数数量上限
    for chunk in ids.chunks(400) {
        let placeholders = vec!["?"; chunk.len()].join(", ");
        let sql = format!(
            "SELECT t.id AS task_id, t.title AS task_title, t.source_work_item_id AS source_id, \
                    COALESCE((SELECT o.status FROM task_occurrences o WHERE o.task_id = t.id ORDER BY o.id ASC LIMIT 1), 0) AS task_status, \
                    (SELECT o.plan_date FROM task_occurrences o WHERE o.task_id = t.id ORDER BY o.id ASC LIMIT 1) AS plan_date \
             FROM tasks t \
             WHERE t.source_work_item_id IN ({placeholders}) AND t.task_type = 0 \
             ORDER BY t.id ASC"
        );
        let values: Vec<rusqlite::types::Value> = chunk
            .iter()
            .map(|id| rusqlite::types::Value::Integer(*id))
            .collect();
        let mut stmt = conn.prepare(&sql)?;
        let mapped = stmt.query_map(rusqlite::params_from_iter(values.iter()), |row| {
            let source_id: i64 = row.get("source_id")?;
            Ok((
                source_id,
                LinkedTaskSummary {
                    id: row.get("task_id")?,
                    title: row.get("task_title")?,
                    status: row.get("task_status")?,
                    plan_date: row.get("plan_date")?,
                },
            ))
        })?;
        for item in mapped {
            let (source_id, summary) = item?;
            map.entry(source_id).or_default().push(summary);
        }
    }
    Ok(map)
}

/// 把描述中以 `- `、`* `、`• ` 开头的行解析为候选子项：
/// 去掉标记并 trim（空内容忽略），说明行、备注与普通段落不算；
/// 单条超过 200 字截断，最多返回 50 条。
pub fn extract_subtask_titles(description: &str) -> Vec<String> {
    let mut titles: Vec<String> = Vec::new();
    for line in description.lines() {
        let trimmed = line.trim_start();
        let Some(rest) = SUBTASK_LINE_MARKERS
            .iter()
            .find_map(|marker| trimmed.strip_prefix(marker))
        else {
            continue;
        };
        let title: String = rest.trim().chars().take(MAX_SUBTASK_TITLE_CHARS).collect();
        if title.is_empty() {
            continue;
        }
        titles.push(title);
        if titles.len() >= MAX_SUBTASKS {
            break;
        }
    }
    titles
}

/// 清单条目转待办的预填草稿：标题、描述沿用条目原值，子项由描述中的列表行解析
pub fn get_work_item_task_draft(conn: &Connection, id: i64) -> AppResult<WorkItemTaskDraft> {
    let item = get_work_item(conn, id)?;
    Ok(WorkItemTaskDraft {
        subtasks: extract_subtask_titles(&item.description),
        work_item_id: item.id,
        title: item.title,
        description: item.description,
    })
}

/// 把清单条目转为普通待办并建立关联（`tasks.source_work_item_id`）：
/// - 不改变条目状态，一条条目可转多条待办；
/// - 未提供的 title / description 沿用条目原值；
/// - 未提供 subtasks 时解析描述中的列表行，传入数组（可为空）则完全以传入为准。
pub fn convert_work_item_to_task(state: &AppState, input: ConvertWorkItemInput) -> AppResult<Task> {
    let mut conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;

    let item = get_work_item(&conn, input.work_item_id)?;
    let subtasks = input
        .subtasks
        .unwrap_or_else(|| extract_subtask_titles(&item.description));
    let task_input = CreateTaskInput {
        title: input.title.unwrap_or_else(|| item.title.clone()),
        description: Some(input.description.unwrap_or_else(|| item.description.clone())),
        plan_date: input.plan_date,
        plan_time: input.plan_time,
        due_date: input.due_date,
        due_time: input.due_time,
        reminder: input.reminder,
        subtasks,
    };
    task_service::create_task_on_conn(&mut conn, task_input, Some(item.id))
}

/// 查询清单列表（限定在当前空间内），支持按类型 / 状态 / 优先级 / 关键词筛选。
/// 排序：未结束的在前；同组内优先级从高到低，其次最近更新优先。
pub fn list_work_items(
    conn: &Connection,
    filter: Option<WorkItemFilter>,
) -> AppResult<Vec<WorkItem>> {
    let ctx = workspace_service::current_context(conn)?;
    let filter = filter.unwrap_or_default();
    if let Some(kind) = filter.kind {
        validate_kind(kind)?;
    }
    if let Some(priority) = filter.priority {
        validate_priority(priority)?;
    }

    let mut sql = format!(
        "SELECT {WORK_ITEM_SELECT_COLUMNS} FROM work_items WHERE workspace_id = ?"
    );
    let mut values: Vec<rusqlite::types::Value> =
        vec![rusqlite::types::Value::Integer(ctx.workspace_id)];

    if let Some(kind) = filter.kind {
        sql.push_str(" AND kind = ?");
        values.push(rusqlite::types::Value::Integer(kind));
    }
    if let Some(status) = filter.status {
        sql.push_str(" AND status = ?");
        values.push(rusqlite::types::Value::Integer(status));
    }
    if let Some(priority) = filter.priority {
        sql.push_str(" AND priority = ?");
        values.push(rusqlite::types::Value::Integer(priority));
    }
    if let Some(search) = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        sql.push_str(" AND (LOWER(title) LIKE ? OR LOWER(description) LIKE ?)");
        let pattern = format!("%{}%", search.to_lowercase());
        values.push(rusqlite::types::Value::Text(pattern.clone()));
        values.push(rusqlite::types::Value::Text(pattern));
    }
    sql.push_str(
        " ORDER BY (closed_at IS NOT NULL) ASC, priority DESC, updated_at DESC, id DESC",
    );

    let mut stmt = conn.prepare(&sql)?;
    let mapped = stmt.query_map(rusqlite::params_from_iter(values.iter()), work_item_from_row)?;
    let mut list = Vec::new();
    for item in mapped {
        list.push(item?);
    }
    let ids: Vec<i64> = list.iter().map(|item| item.id).collect();
    let mut linked = load_linked_tasks(conn, &ids)?;
    for item in list.iter_mut() {
        if let Some(tasks) = linked.remove(&item.id) {
            item.linked_tasks = tasks;
        }
    }
    Ok(list)
}

/// 新建清单条目：自动归属当前空间与当前成员（单人模式即内置个人空间与本地成员）
pub fn create_work_item(state: &AppState, input: CreateWorkItemInput) -> AppResult<WorkItem> {
    let mut conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;

    validate_kind(input.kind)?;
    let title = normalize_title(input.kind, &input.title)?;
    let description = normalize_description(input.description)?;
    let priority = input.priority.unwrap_or(PRIORITY_MEDIUM);
    validate_priority(priority)?;
    let status = input.status.unwrap_or(0);
    validate_status(input.kind, status)?;

    let ctx = workspace_service::current_context(&conn)?;
    let now = overdue_service::now_utc_iso();
    let closed_at = if is_closed_status(input.kind, status) {
        Some(now.clone())
    } else {
        None
    };

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO work_items \
         (workspace_id, kind, title, description, status, priority, created_by, assignee_id, closed_at, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
        rusqlite::params![
            ctx.workspace_id,
            input.kind,
            title,
            description,
            status,
            priority,
            ctx.member_id,
            ctx.member_id,
            closed_at,
            now
        ],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;

    get_work_item(&conn, id)
}

/// 修改清单条目：可修改标题、描述、优先级与状态，未提供的字段保持原值。
/// 进入终态（已解决/已关闭/已完成/已搁置）时记录 closed_at；从终态重新打开时清空。
pub fn update_work_item(state: &AppState, input: UpdateWorkItemInput) -> AppResult<WorkItem> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;

    let existing = get_work_item(&conn, input.id)?;
    let title = normalize_title(existing.kind, &input.title)?;
    let description = match input.description {
        Some(d) => normalize_description(Some(d))?,
        None => existing.description.clone(),
    };
    let priority = input.priority.unwrap_or(existing.priority);
    validate_priority(priority)?;
    let status = input.status.unwrap_or(existing.status);
    validate_status(existing.kind, status)?;

    let now = overdue_service::now_utc_iso();
    let was_closed = is_closed_status(existing.kind, existing.status);
    let closed_at: Option<String> = if is_closed_status(existing.kind, status) {
        match existing.closed_at.clone() {
            Some(ts) if was_closed => Some(ts),
            _ => Some(now.clone()),
        }
    } else {
        None
    };

    conn.execute(
        "UPDATE work_items \
         SET title = ?1, description = ?2, status = ?3, priority = ?4, closed_at = ?5, updated_at = ?6 \
         WHERE id = ?7 AND workspace_id = ?8",
        rusqlite::params![
            title,
            description,
            status,
            priority,
            closed_at,
            now,
            existing.id,
            existing.workspace_id
        ],
    )?;

    get_work_item(&conn, existing.id)
}

/// 删除清单条目，返回被删除的条目（供事件广播使用）
pub fn delete_work_item(state: &AppState, id: i64) -> AppResult<WorkItem> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;

    let ctx = workspace_service::current_context(&conn)?;
    // 先取回完整条目再删除，便于调用方广播 kind
    let existing = get_work_item(&conn, id)?;
    let affected = conn.execute(
        "DELETE FROM work_items WHERE id = ?1 AND workspace_id = ?2",
        rusqlite::params![id, ctx.workspace_id],
    )?;
    if affected == 0 {
        return Err(AppError::NotFound(format!("清单条目 #{id}")));
    }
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
    use crate::services::subtask_service;

    fn test_state() -> AppState {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        migrations::run(&conn).unwrap();
        AppState {
            db: Mutex::new(conn),
            db_path: PathBuf::from(":memory:"),
        }
    }

    fn create(state: &AppState, kind: i64, title: &str) -> WorkItem {
        create_work_item(
            state,
            CreateWorkItemInput {
                kind,
                title: title.to_string(),
                description: None,
                priority: None,
                status: None,
            },
        )
        .unwrap()
    }

    fn list(state: &AppState, kind: i64) -> Vec<WorkItem> {
        let conn = state.conn().unwrap();
        list_work_items(
            &conn,
            Some(WorkItemFilter {
                kind: Some(kind),
                ..Default::default()
            }),
        )
        .unwrap()
    }

    #[test]
    fn migration_seeds_personal_workspace_and_member() {
        let state = test_state();
        let conn = state.conn().unwrap();
        let ctx = workspace_service::current_context(&conn).unwrap();
        assert_eq!(ctx.workspace_id, 1);
        assert_eq!(ctx.member_id, 1);
    }

    #[test]
    fn create_defaults_and_owner_fields() {
        let state = test_state();
        let item = create(&state, WORK_ITEM_KIND_ISSUE, "  登录按钮无响应  ");
        assert_eq!(item.title, "登录按钮无响应");
        assert_eq!(item.workspace_id, 1);
        assert_eq!(item.created_by, 1);
        assert_eq!(item.assignee_id, Some(1));
        assert_eq!(item.status, 0);
        assert_eq!(item.priority, PRIORITY_MEDIUM);
        assert!(item.closed_at.is_none());
    }

    #[test]
    fn kinds_are_listed_separately() {
        let state = test_state();
        create(&state, WORK_ITEM_KIND_ISSUE, "问题一");
        create(&state, WORK_ITEM_KIND_REQUIREMENT, "需求一");
        assert_eq!(list(&state, WORK_ITEM_KIND_ISSUE).len(), 1);
        assert_eq!(list(&state, WORK_ITEM_KIND_REQUIREMENT).len(), 1);
        assert_eq!(list(&state, WORK_ITEM_KIND_ISSUE)[0].title, "问题一");
    }

    #[test]
    fn closed_at_follows_terminal_status() {
        let state = test_state();
        let item = create(&state, WORK_ITEM_KIND_ISSUE, "崩溃");
        let resolved = update_work_item(
            &state,
            UpdateWorkItemInput {
                id: item.id,
                title: item.title.clone(),
                description: None,
                priority: None,
                status: Some(2),
            },
        )
        .unwrap();
        let first_closed = resolved.closed_at.clone().expect("解决时应记录 closed_at");

        // 已解决 → 已关闭：保留原结束时间
        let closed = update_work_item(
            &state,
            UpdateWorkItemInput {
                id: item.id,
                title: item.title.clone(),
                description: None,
                priority: None,
                status: Some(3),
            },
        )
        .unwrap();
        assert_eq!(closed.closed_at.as_deref(), Some(first_closed.as_str()));

        // 重新打开：清空结束时间
        let reopened = update_work_item(
            &state,
            UpdateWorkItemInput {
                id: item.id,
                title: item.title.clone(),
                description: None,
                priority: None,
                status: Some(1),
            },
        )
        .unwrap();
        assert!(reopened.closed_at.is_none());
    }

    #[test]
    fn requirement_statuses_validate_range_and_terminal() {
        let state = test_state();
        let item = create(&state, WORK_ITEM_KIND_REQUIREMENT, "导出 PDF");
        // 需求 0..=4 均合法
        for status in 0..=4 {
            let updated = update_work_item(
                &state,
                UpdateWorkItemInput {
                    id: item.id,
                    title: item.title.clone(),
                    description: None,
                    priority: None,
                    status: Some(status),
                },
            )
            .unwrap();
            if status >= 3 {
                assert!(updated.closed_at.is_some(), "状态 {status} 应记录结束时间");
            } else {
                assert!(updated.closed_at.is_none(), "状态 {status} 不应记录结束时间");
            }
        }
        let err = update_work_item(
            &state,
            UpdateWorkItemInput {
                id: item.id,
                title: item.title.clone(),
                description: None,
                priority: None,
                status: Some(5),
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("状态无效"));

        // 问题状态上限为 3
        let issue = create(&state, WORK_ITEM_KIND_ISSUE, "问题");
        let err = update_work_item(
            &state,
            UpdateWorkItemInput {
                id: issue.id,
                title: issue.title.clone(),
                description: None,
                priority: None,
                status: Some(4),
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("状态无效"));
    }

    #[test]
    fn validation_rejects_bad_input() {
        let state = test_state();
        let err = create_work_item(
            &state,
            CreateWorkItemInput {
                kind: 2,
                title: "x".into(),
                description: None,
                priority: None,
                status: None,
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("清单类型无效"));

        let err = create_work_item(
            &state,
            CreateWorkItemInput {
                kind: WORK_ITEM_KIND_ISSUE,
                title: "   ".into(),
                description: None,
                priority: None,
                status: None,
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("标题不能为空"));

        let err = create_work_item(
            &state,
            CreateWorkItemInput {
                kind: WORK_ITEM_KIND_ISSUE,
                title: "x".into(),
                description: None,
                priority: Some(4),
                status: None,
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("优先级无效"));
    }

    #[test]
    fn sorting_and_filtering() {
        let state = test_state();
        let low = create_work_item(
            &state,
            CreateWorkItemInput {
                kind: WORK_ITEM_KIND_ISSUE,
                title: "低优先级".into(),
                description: Some("keyword-inside".into()),
                priority: Some(PRIORITY_LOW),
                status: None,
            },
        )
        .unwrap();
        let urgent = create_work_item(
            &state,
            CreateWorkItemInput {
                kind: WORK_ITEM_KIND_ISSUE,
                title: "紧急问题".into(),
                description: None,
                priority: Some(PRIORITY_URGENT),
                status: None,
            },
        )
        .unwrap();
        let high_done = create_work_item(
            &state,
            CreateWorkItemInput {
                kind: WORK_ITEM_KIND_ISSUE,
                title: "已解决的高优问题".into(),
                description: None,
                priority: Some(PRIORITY_HIGH),
                status: Some(2),
            },
        )
        .unwrap();
        let high_open = create_work_item(
            &state,
            CreateWorkItemInput {
                kind: WORK_ITEM_KIND_ISSUE,
                title: "高优先级".into(),
                description: None,
                priority: Some(PRIORITY_HIGH),
                status: None,
            },
        )
        .unwrap();

        // 未结束在前，按优先级降序；已结束排在最后
        let items = list(&state, WORK_ITEM_KIND_ISSUE);
        let ids: Vec<i64> = items.iter().map(|i| i.id).collect();
        assert_eq!(ids, vec![urgent.id, high_open.id, low.id, high_done.id]);

        let conn = state.conn().unwrap();
        // 状态筛选
        let resolved = list_work_items(
            &conn,
            Some(WorkItemFilter {
                kind: Some(WORK_ITEM_KIND_ISSUE),
                status: Some(2),
                ..Default::default()
            }),
        )
        .unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].id, high_done.id);

        // 优先级筛选
        let high = list_work_items(
            &conn,
            Some(WorkItemFilter {
                kind: Some(WORK_ITEM_KIND_ISSUE),
                priority: Some(PRIORITY_HIGH),
                ..Default::default()
            }),
        )
        .unwrap();
        assert_eq!(high.len(), 2);

        // 关键词搜索（标题或描述）
        let by_title = list_work_items(
            &conn,
            Some(WorkItemFilter {
                kind: Some(WORK_ITEM_KIND_ISSUE),
                search: Some("紧急".into()),
                ..Default::default()
            }),
        )
        .unwrap();
        assert_eq!(by_title.len(), 1);
        assert_eq!(by_title[0].id, urgent.id);

        let by_desc = list_work_items(
            &conn,
            Some(WorkItemFilter {
                kind: Some(WORK_ITEM_KIND_ISSUE),
                search: Some("KEYWORD-INSIDE".into()),
                ..Default::default()
            }),
        )
        .unwrap();
        assert_eq!(by_desc.len(), 1);
        assert_eq!(by_desc[0].id, low.id);
    }

    #[test]
    fn update_partial_fields_and_delete() {
        let state = test_state();
        let item = create_work_item(
            &state,
            CreateWorkItemInput {
                kind: WORK_ITEM_KIND_REQUIREMENT,
                title: "深色主题".into(),
                description: Some("原始描述".into()),
                priority: Some(PRIORITY_LOW),
                status: None,
            },
        )
        .unwrap();

        let updated = update_work_item(
            &state,
            UpdateWorkItemInput {
                id: item.id,
                title: "深色主题优化".into(),
                description: None, // 保持原描述
                priority: Some(PRIORITY_HIGH),
                status: None, // 保持原状态
            },
        )
        .unwrap();
        assert_eq!(updated.title, "深色主题优化");
        assert_eq!(updated.description, "原始描述");
        assert_eq!(updated.priority, PRIORITY_HIGH);
        assert_eq!(updated.status, 0);

        let deleted = delete_work_item(&state, item.id).unwrap();
        assert_eq!(deleted.id, item.id);
        assert_eq!(deleted.kind, WORK_ITEM_KIND_REQUIREMENT);
        assert!(get_work_item(&state.conn().unwrap(), item.id).is_err());
        assert!(delete_work_item(&state, item.id).is_err());
    }

    #[test]
    fn locked_state_rejects_writes() {
        let state = test_state();
        let item = create(&state, WORK_ITEM_KIND_ISSUE, "锁定前创建");
        {
            let conn = state.conn().unwrap();
            settings_service::set_raw(&conn, "locked", "true").unwrap();
        }
        let err = create_work_item(
            &state,
            CreateWorkItemInput {
                kind: WORK_ITEM_KIND_ISSUE,
                title: "锁定后创建".into(),
                description: None,
                priority: None,
                status: None,
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("已锁定"));

        let err = delete_work_item(&state, item.id).unwrap_err();
        assert!(err.to_string().contains("已锁定"));

        // 读取不受锁定影响
        assert_eq!(list(&state, WORK_ITEM_KIND_ISSUE).len(), 1);
    }

    fn convert_input(work_item_id: i64) -> ConvertWorkItemInput {
        ConvertWorkItemInput {
            work_item_id,
            title: None,
            description: None,
            plan_date: None,
            plan_time: None,
            due_date: None,
            due_time: None,
            reminder: None,
            subtasks: None,
        }
    }

    #[test]
    fn extract_subtask_titles_rules() {
        let desc = "合并原 1、2(数据权限)：\n- 第一条\n* 第二条\n  • 第三条  \n-   \n普通段落不带标记\n- 第四条";
        assert_eq!(
            extract_subtask_titles(desc),
            vec!["第一条", "第二条", "第三条", "第四条"]
        );
        // 纯文字与说明行解析不出子项
        assert!(extract_subtask_titles("bmj-web开向量查询接口，支持两种类型：\n一种是jd岗位，做匹配。").is_empty());
        // 单行超过 200 字截断
        let long = format!("- {}", "长".repeat(250));
        let parsed = extract_subtask_titles(&long);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].chars().count(), MAX_SUBTASK_TITLE_CHARS);
        // 最多 50 条
        let many = (0..60)
            .map(|i| format!("- 子项 {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let parsed = extract_subtask_titles(&many);
        assert_eq!(parsed.len(), MAX_SUBTASKS);
        assert_eq!(parsed[49], "子项 49");
    }

    #[test]
    fn convert_work_item_to_task_defaults_and_overrides() {
        let state = test_state();
        let item = create_work_item(
            &state,
            CreateWorkItemInput {
                kind: WORK_ITEM_KIND_REQUIREMENT,
                title: "内部文件权限".into(),
                description: Some("合并原 12：\n- 内部文件可新增\n- 仅 admin 可修改\n备注行".into()),
                priority: None,
                status: Some(1),
            },
        )
        .unwrap();

        // 预填草稿：标题描述沿用，子项来自列表行
        let draft = get_work_item_task_draft(&state.conn().unwrap(), item.id).unwrap();
        assert_eq!(draft.work_item_id, item.id);
        assert_eq!(draft.title, "内部文件权限");
        assert_eq!(draft.description, item.description);
        assert_eq!(draft.subtasks, vec!["内部文件可新增", "仅 admin 可修改"]);

        // 全部走默认值：无日期待办 + 解析子项 + 关联来源；条目状态不变
        let task = convert_work_item_to_task(&state, convert_input(item.id)).unwrap();
        assert_eq!(task.title, "内部文件权限");
        assert_eq!(task.description, item.description);
        assert_eq!(task.task_type, 0);
        assert!(task.start_date.is_none(), "默认应转为无日期待办");
        assert_eq!(task.source_work_item_id, Some(item.id));
        let subtasks = subtask_service::list_subtasks(&state.conn().unwrap(), task.id).unwrap();
        let titles: Vec<&str> = subtasks.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, vec!["内部文件可新增", "仅 admin 可修改"]);
        assert_eq!(
            get_work_item(&state.conn().unwrap(), item.id).unwrap().status,
            1,
            "转待办不改变条目状态"
        );

        // 显式传入覆盖：标题 / 描述 / 空子项（传空数组则不再解析）/ 计划日期
        let second = convert_work_item_to_task(
            &state,
            ConvertWorkItemInput {
                work_item_id: item.id,
                title: Some("内部文件权限上线".into()),
                description: Some("自定义描述".into()),
                plan_date: Some("2026-12-30".into()),
                plan_time: None,
                due_date: None,
                due_time: None,
                reminder: None,
                subtasks: Some(vec!["验收".into()]),
            },
        )
        .unwrap();
        assert_eq!(second.title, "内部文件权限上线");
        assert_eq!(second.description, "自定义描述");
        assert_eq!(second.start_date.as_deref(), Some("2026-12-30"));
        assert_eq!(second.source_work_item_id, Some(item.id));
        let subtasks = subtask_service::list_subtasks(&state.conn().unwrap(), second.id).unwrap();
        assert_eq!(subtasks.len(), 1);
        assert_eq!(subtasks[0].title, "验收");

        // 一条条目可转多条待办，卡片按待办 id 升序展示，状态取自执行记录
        let linked = get_work_item(&state.conn().unwrap(), item.id).unwrap().linked_tasks;
        assert_eq!(linked.len(), 2);
        assert_eq!(linked[0].id, task.id);
        assert_eq!(linked[0].title, "内部文件权限");
        assert_eq!(linked[0].status, 0);
        assert!(linked[0].plan_date.is_none());
        assert_eq!(linked[1].id, second.id);
        assert_eq!(linked[1].plan_date.as_deref(), Some("2026-12-30"));

        let occ_id: i64 = state
            .conn()
            .unwrap()
            .query_row(
                "SELECT id FROM task_occurrences WHERE task_id = ?1",
                [task.id],
                |row| row.get(0),
            )
            .unwrap();
        task_service::complete_occurrence(&state, occ_id).unwrap();
        let listed = list(&state, WORK_ITEM_KIND_REQUIREMENT);
        assert_eq!(listed[0].linked_tasks[0].status, 1);
        assert_eq!(listed[0].linked_tasks[1].status, 0);
    }

    #[test]
    fn convert_work_item_validates_and_links_cascade() {
        let state = test_state();
        let item = create(&state, WORK_ITEM_KIND_REQUIREMENT, "导出 PDF");
        let task = convert_work_item_to_task(&state, convert_input(item.id)).unwrap();

        // 未找到清单条目
        let err = convert_work_item_to_task(&state, convert_input(999_999)).unwrap_err();
        assert!(err.to_string().contains("未找到"));

        // 删除清单条目：待办保留，来源关联置空
        delete_work_item(&state, item.id).unwrap();
        {
            let conn = state.conn().unwrap();
            let remaining = task_service::get_task_by_id(&conn, task.id).unwrap();
            assert!(remaining.source_work_item_id.is_none());
        }

        // 删除待办：条目上的关联自动消失
        let item2 = create(&state, WORK_ITEM_KIND_REQUIREMENT, "再次导出");
        let task2 = convert_work_item_to_task(&state, convert_input(item2.id)).unwrap();
        {
            let conn = state.conn().unwrap();
            assert_eq!(
                get_work_item(&conn, item2.id).unwrap().linked_tasks.len(),
                1
            );
        }
        task_service::delete_task(&state, task2.id).unwrap();
        {
            let conn = state.conn().unwrap();
            assert!(get_work_item(&conn, item2.id).unwrap().linked_tasks.is_empty());
            // 锁定状态拒绝转换
            settings_service::set_raw(&conn, "locked", "true").unwrap();
        }
        let err = convert_work_item_to_task(&state, convert_input(item2.id)).unwrap_err();
        assert!(err.to_string().contains("已锁定"));
    }
}
