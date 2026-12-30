use chrono::{Datelike, Local, NaiveDate, NaiveTime, SecondsFormat, Timelike, Utc};
use rusqlite::Connection;

use crate::error::{AppError, AppResult};
use crate::models::occurrence::{
    DaySummary, HistoryFilter, OccurrenceDto, OverdueState, ProgressDto, ReopenTaskInput,
    TaskScheduleLog, TodayTasksDto, STATUS_CANCELLED, STATUS_DONE, STATUS_TODO,
};
use crate::models::task::{
    task_from_row, CreateTaskInput, ReminderRule, Task, TaskFilter, TaskSummary, UpdateTaskInput,
    TASK_SELECT_COLUMNS, TASK_TYPE_NORMAL, TASK_TYPE_REPEAT,
};
use crate::services::occurrence_service::OCCURRENCE_SELECT;
use crate::services::{
    occurrence_service, overdue_service, repeat_service, settings_service, subtask_service,
};
use crate::AppState;

// ---------------------------------------------------------------------------
// 校验与规范化
// ---------------------------------------------------------------------------

pub fn normalize_title(title: &str) -> AppResult<String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("任务名称不能为空".into()));
    }
    if trimmed.chars().count() > 200 {
        return Err(AppError::Validation("任务名称不能超过 200 个字符".into()));
    }
    Ok(trimmed.to_string())
}

pub fn normalize_optional(value: Option<String>) -> Option<String> {
    value.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn normalize_time(value: Option<String>) -> AppResult<Option<String>> {
    match normalize_optional(value) {
        Some(t) => Ok(Some(repeat_service::parse_time(&t)?.format("%H:%M").to_string())),
        None => Ok(None),
    }
}

/// 由"截止日期 + 可选截止时间"计算普通待办的截止信息：
/// 返回 (due_date, due_time, due_at, due_is_default)
/// - 未选择截止日期：不判断延期（due_at = None），此时不允许单独填写截止时间
/// - 选择了截止日期但未选择时间：截止时间按当天 23:59:59 计算，并标记 due_is_default
/// - 选择了截止日期与时间：按该日期时间的本地时区换算为 UTC ISO 8601
fn compute_due(
    due_date: Option<String>,
    due_time: Option<String>,
) -> AppResult<(Option<String>, Option<String>, Option<String>, bool)> {
    let due_date = normalize_optional(due_date);
    let due_time = normalize_time(due_time)?;

    match due_date {
        None => {
            if due_time.is_some() {
                return Err(AppError::Validation(
                    "设置截止时间前请先选择截止日期".into(),
                ));
            }
            Ok((None, None, None, false))
        }
        Some(date_raw) => {
            let date = repeat_service::parse_date(&date_raw)?;
            let date_str = repeat_service::format_date(date);
            match due_time {
                Some(time_raw) => {
                    let time = repeat_service::parse_time(&time_raw)?;
                    let due_at = repeat_service::local_to_utc_iso(date, time);
                    Ok((Some(date_str), Some(time_raw), Some(due_at), false))
                }
                None => {
                    let end_of_day = NaiveTime::from_hms_opt(23, 59, 59)
                        .ok_or_else(|| AppError::System("时间构造失败".into()))?;
                    let due_at = repeat_service::local_to_utc_iso(date, end_of_day);
                    Ok((Some(date_str), None, Some(due_at), true))
                }
            }
        }
    }
}

/// 规整普通待办的计划日期：空值表示无日期待办（未安排）
fn normalize_plan_date(plan_date: Option<String>) -> AppResult<Option<String>> {
    match normalize_optional(plan_date) {
        Some(raw) => Ok(Some(repeat_service::format_date(repeat_service::parse_date(&raw)?))),
        None => Ok(None),
    }
}

/// 无日期待办不记录计划时间
fn normalize_plan_time(plan_date: Option<&str>, plan_time: Option<String>) -> AppResult<Option<String>> {
    if plan_date.is_none() {
        if normalize_optional(plan_time).is_some() {
            return Err(AppError::Validation(
                "设置计划时间前请先选择计划日期".into(),
            ));
        }
        return Ok(None);
    }
    normalize_time(plan_time)
}

/// 校验普通待办的开始时间（计划日期 + 可选计划时间）不得早于当前时间：
/// - 填写了计划时间：按分钟比较（秒数忽略），开始时间须晚于或等于当前分钟；
/// - 只填写了计划日期：按日期比较，今天及以后允许；
/// - 未安排（无计划日期）：不校验。
pub fn validate_plan_start(plan_date: Option<&str>, plan_time: Option<&str>) -> AppResult<()> {
    let Some(raw_date) = plan_date else {
        return Ok(());
    };
    let date = repeat_service::parse_date(raw_date)?;
    let now = Local::now().naive_local();
    match plan_time {
        Some(raw_time) => {
            let time = repeat_service::parse_time(raw_time)?;
            let now_minute = now
                .date()
                .and_hms_opt(now.hour(), now.minute(), 0)
                .ok_or_else(|| AppError::System("时间构造失败".into()))?;
            if date.and_time(time) < now_minute {
                return Err(AppError::Validation(
                    "开始时间不能早于当前时间（精确到分钟）".into(),
                ));
            }
        }
        None => {
            if date < now.date() {
                return Err(AppError::Validation("开始日期不能早于今天".into()));
            }
        }
    }
    Ok(())
}

/// 普通待办截止信息：设置截止日期/时间前必须先设置计划日期；无日期待办不判断延期
fn compute_due_for_plan(
    plan_date: Option<&str>,
    due_date: Option<String>,
    due_time: Option<String>,
) -> AppResult<(Option<String>, Option<String>, Option<String>, bool)> {
    if plan_date.is_none() {
        if normalize_optional(due_date).is_some() || normalize_optional(due_time).is_some() {
            return Err(AppError::Validation(
                "设置截止日期前请先选择计划日期".into(),
            ));
        }
        return Ok((None, None, None, false));
    }
    compute_due(due_date, due_time)
}

fn normalize_normal_reminder(
    reminder: Option<ReminderRule>,
    plan_date: Option<&str>,
    due_time: Option<&str>,
) -> AppResult<Option<String>> {
    let Some(rule) = reminder else {
        return Ok(None);
    };
    if plan_date.is_none() {
        return Err(AppError::Validation("设置提醒前请先选择计划日期".into()));
    }
    rule.validate()?;
    if matches!(rule, ReminderRule::BeforeDue { .. }) && due_time.is_none() {
        return Err(AppError::Validation(
            "提前时长提醒需要先填写截止时间".into(),
        ));
    }
    Ok(Some(serde_json::to_string(&rule.normalized())?))
}

pub(crate) fn normalize_repeat_reminder(
    reminder: Option<ReminderRule>,
    default_due_time: Option<&str>,
) -> AppResult<Option<String>> {
    let Some(rule) = reminder else {
        return Ok(None);
    };
    rule.validate()?;
    if matches!(rule, ReminderRule::BeforeDue { .. }) && default_due_time.is_none() {
        return Err(AppError::Validation(
            "提前时长提醒需要先填写默认截止时间".into(),
        ));
    }
    Ok(Some(serde_json::to_string(&rule.normalized())?))
}

// ---------------------------------------------------------------------------
// 任务查询辅助
// ---------------------------------------------------------------------------

pub fn get_task_by_id(conn: &Connection, id: i64) -> AppResult<Task> {
    let sql = format!("SELECT {TASK_SELECT_COLUMNS} FROM tasks WHERE id = ?1");
    let mut stmt = conn.prepare_cached(&sql)?;
    let mut rows = stmt.query([id])?;
    match rows.next()? {
        Some(row) => {
            let task = task_from_row(row)?;
            Ok(task)
        }
        None => Err(AppError::NotFound(format!("任务 #{id}"))),
    }
}

/// 所有启用中的周期任务（用于补齐执行记录）
pub fn list_active_repeat_tasks(conn: &Connection) -> AppResult<Vec<Task>> {
    let sql = format!(
        "SELECT {TASK_SELECT_COLUMNS} FROM tasks WHERE task_type = {TASK_TYPE_REPEAT} AND is_active = 1 AND repeat_type != 0 ORDER BY id ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mapped = stmt.query_map([], task_from_row)?;
    let mut list = Vec::new();
    for item in mapped {
        list.push(item?);
    }
    Ok(list)
}

/// 查询前补齐所有启用中周期任务到今天的执行记录
fn generate_for_all_active(conn: &Connection, today: NaiveDate) -> AppResult<()> {
    for task in list_active_repeat_tasks(conn)? {
        repeat_service::generate_for_task(conn, &task, today)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 待办管理
// ---------------------------------------------------------------------------

/// 创建普通待办：写入任务主表，并创建唯一一条执行记录（可选同时创建一层子项）。
/// 计划日期可选：不填表示无日期待办（未安排），此时不允许设置计划时间与截止日期/时间。
pub fn create_task(state: &AppState, input: CreateTaskInput) -> AppResult<Task> {
    let mut conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;
    create_task_on_conn(&mut conn, input, None)
}

/// 在已获取的数据库连接上创建普通待办（`source_work_item_id` 记录来源清单条目）；
/// 调用方需已完成锁定校验并持有连接锁。供 `create_task` 与清单条目转待办复用。
pub(crate) fn create_task_on_conn(
    conn: &mut Connection,
    input: CreateTaskInput,
    source_work_item_id: Option<i64>,
) -> AppResult<Task> {
    let title = normalize_title(&input.title)?;
    let description = input.description.unwrap_or_default().trim().to_string();
    let plan_date = normalize_plan_date(input.plan_date)?;
    let plan_time = normalize_plan_time(plan_date.as_deref(), input.plan_time)?;
    validate_plan_start(plan_date.as_deref(), plan_time.as_deref())?;
    let (due_date, due_time, due_at, due_is_default) =
        compute_due_for_plan(plan_date.as_deref(), input.due_date, input.due_time)?;
    let reminder = normalize_normal_reminder(input.reminder, plan_date.as_deref(), due_time.as_deref())?;
    let due_default_flag: i64 = if due_is_default { 1 } else { 0 };
    let now = overdue_service::now_utc_iso();
    let subtask_drafts = subtask_service::drafts_from_titles(&input.subtasks);

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO tasks (title, description, task_type, repeat_type, repeat_rule, start_date, plan_time, due_at, due_date, due_time, due_is_default, reminder, is_active, source_work_item_id, created_at, updated_at) VALUES (?1, ?2, 0, 0, NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, ?11, ?10, ?10)",
        rusqlite::params![title, description, plan_date, plan_time, due_at, due_date, due_time, due_default_flag, reminder, now, source_work_item_id],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO task_occurrences (task_id, plan_date, due_at, status, created_at) VALUES (?1, ?2, ?3, 0, ?4)",
        rusqlite::params![id, plan_date, due_at, now],
    )?;
    let occurrence_id = tx.last_insert_rowid();
    subtask_service::sync_subtasks_tx(&tx, occurrence_id, &subtask_drafts, &now)?;
    tx.commit()?;

    get_task_by_id(conn, id)
}

/// 修改任务：普通待办同时更新其执行记录的计划日期、截止时间与子项；
/// 周期任务更新默认截止时间/结束日期，并同步今天尚未完成记录的截止时间
pub fn update_task(state: &AppState, input: UpdateTaskInput) -> AppResult<Task> {
    let mut conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;

    let existing = get_task_by_id(&conn, input.id)?;
    let title = normalize_title(&input.title)?;
    let description = input.description.unwrap_or_default().trim().to_string();
    let now = overdue_service::now_utc_iso();

    if existing.task_type == TASK_TYPE_NORMAL {
        let plan_date = normalize_plan_date(input.plan_date)?;
        let plan_time = normalize_plan_time(plan_date.as_deref(), input.plan_time)?;
        // 开始时间校验：仅新建或改动了开始时间时校验；编辑开始时间已在过去的旧任务（如只改标题/描述）放行
        let start_changed = existing.start_date.as_deref() != plan_date.as_deref()
            || existing.plan_time.as_deref() != plan_time.as_deref();
        if start_changed {
            validate_plan_start(plan_date.as_deref(), plan_time.as_deref())?;
        }
        let (due_date, due_time, due_at, due_is_default) =
            compute_due_for_plan(plan_date.as_deref(), input.due_date, input.due_time)?;
        let reminder = normalize_normal_reminder(input.reminder, plan_date.as_deref(), due_time.as_deref())?;
        let due_default_flag: i64 = if due_is_default { 1 } else { 0 };

        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE tasks SET title = ?1, description = ?2, start_date = ?3, plan_time = ?4, due_date = ?5, due_time = ?6, due_at = ?7, due_is_default = ?8, reminder = ?9, updated_at = ?10 WHERE id = ?11",
            rusqlite::params![title, description, plan_date, plan_time, due_date, due_time, due_at, due_default_flag, reminder, now, existing.id],
        )?;
        tx.execute(
            "UPDATE task_occurrences SET plan_date = ?1, due_at = ?2 WHERE task_id = ?3",
            rusqlite::params![plan_date, due_at, existing.id],
        )?;
        if let Some(drafts) = input.subtasks.as_deref() {
            let occurrence_id: i64 = tx.query_row(
                "SELECT id FROM task_occurrences WHERE task_id = ?1 ORDER BY id ASC LIMIT 1",
                [existing.id],
                |row| row.get(0),
            )?;
            subtask_service::sync_subtasks_tx(&tx, occurrence_id, drafts, &now)?;
        }
        tx.commit()?;
    } else {
        let default_due_time = normalize_time(input.default_due_time)?;
        let reminder =
            normalize_repeat_reminder(input.reminder, default_due_time.as_deref())?;
        let start_date = existing
            .start_date
            .as_deref()
            .ok_or_else(|| AppError::System("周期任务缺少开始日期".into()))?;
        let end_date = match normalize_optional(input.end_date) {
            Some(e) => {
                let formatted = repeat_service::format_date(repeat_service::parse_date(&e)?);
                if formatted.as_str() < start_date {
                    return Err(AppError::Validation("结束日期不能早于开始日期".into()));
                }
                Some(formatted)
            }
            None => None,
        };

        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE tasks SET title = ?1, description = ?2, default_due_time = ?3, end_date = ?4, reminder = ?5, updated_at = ?6 WHERE id = ?7",
            rusqlite::params![title, description, default_due_time, end_date, reminder, now, existing.id],
        )?;
        // 今天尚未完成的执行记录同步新的截止时间（历史记录保持不变）
        let today = repeat_service::today_local();
        let today_str = repeat_service::format_date(today);
        let due = repeat_service::occurrence_due_at(default_due_time.as_deref(), today)?;
        tx.execute(
            "UPDATE task_occurrences SET due_at = ?1 WHERE task_id = ?2 AND plan_date = ?3 AND status = 0",
            rusqlite::params![due, existing.id, today_str],
        )?;
        tx.commit()?;
    }

    get_task_by_id(&conn, existing.id)
}

/// 删除任务（外键级联删除其全部执行记录）
pub fn delete_task(state: &AppState, id: i64) -> AppResult<()> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;
    let affected = conn.execute("DELETE FROM tasks WHERE id = ?1", [id])?;
    if affected == 0 {
        return Err(AppError::NotFound(format!("任务 #{id}")));
    }
    Ok(())
}

/// 完成执行记录：记录当前系统时间作为实际完成时间，延期状态由后端按规则计算
pub fn complete_occurrence(state: &AppState, id: i64) -> AppResult<OccurrenceDto> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;

    let occ = occurrence_service::get_occurrence_dto(&conn, id)?;
    if occ.status == STATUS_DONE {
        return Ok(occ);
    }
    if occ.status == STATUS_CANCELLED {
        return Err(AppError::Validation(
            "已取消的任务不能直接完成，请先恢复为待办".into(),
        ));
    }

    let now = overdue_service::now_utc_iso();
    // 完成时一并清空手动开始时间（撤销完成后回到普通待办，不自动恢复进行中）
    conn.execute(
        "UPDATE task_occurrences SET status = ?1, completed_at = ?2, started_at = NULL WHERE id = ?3",
        rusqlite::params![STATUS_DONE, now, id],
    )?;
    occurrence_service::get_occurrence_dto(&conn, id)
}

/// 取消完成 / 恢复为待办：状态恢复为 TODO 并清空 completed_at 与手动开始时间，延期情况重新计算
pub fn undo_occurrence(state: &AppState, id: i64) -> AppResult<OccurrenceDto> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;
    let _ = occurrence_service::get_occurrence_dto(&conn, id)?;

    conn.execute(
        "UPDATE task_occurrences SET status = ?1, completed_at = NULL, started_at = NULL WHERE id = ?2",
        rusqlite::params![STATUS_TODO, id],
    )?;
    occurrence_service::get_occurrence_dto(&conn, id)
}

/// 取消任务：状态置为 CANCELLED 并清空完成时间与手动开始时间
pub fn cancel_occurrence(state: &AppState, id: i64) -> AppResult<OccurrenceDto> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;
    let _ = occurrence_service::get_occurrence_dto(&conn, id)?;

    conn.execute(
        "UPDATE task_occurrences SET status = ?1, completed_at = NULL, started_at = NULL WHERE id = ?2",
        rusqlite::params![STATUS_CANCELLED, id],
    )?;
    occurrence_service::get_occurrence_dto(&conn, id)
}

// ---------------------------------------------------------------------------
// 手动「进行中」与重开改期
// ---------------------------------------------------------------------------

/// 普通待办是否处于手动「进行中」：状态为待办且已手动开始（started_at 非空）。
/// 不会因为到了计划时间或勾选部分子项而自动进入进行中。
pub fn is_in_progress(occ: &OccurrenceDto) -> bool {
    occ.task_type == TASK_TYPE_NORMAL && occ.status == STATUS_TODO && occ.started_at.is_some()
}

/// 手动开始（标记进行中）：仅普通待办的待办状态可用；重复调用保持原开始时间不变
pub fn start_occurrence(state: &AppState, id: i64) -> AppResult<OccurrenceDto> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;
    let occ = occurrence_service::get_occurrence_dto(&conn, id)?;
    if occ.task_type != TASK_TYPE_NORMAL {
        return Err(AppError::Validation(
            "只有普通待办可以标记为进行中".into(),
        ));
    }
    if occ.status != STATUS_TODO {
        return Err(AppError::Validation(
            "只有待办状态的任务可以开始".into(),
        ));
    }
    if occ.started_at.is_none() {
        let now = overdue_service::now_utc_iso();
        conn.execute(
            "UPDATE task_occurrences SET started_at = ?1 WHERE id = ?2",
            rusqlite::params![now, id],
        )?;
    }
    occurrence_service::get_occurrence_dto(&conn, id)
}

/// 暂停（退出进行中）：清空开始时间，回到普通待办（计划/截止/子项保持不变）
pub fn pause_occurrence(state: &AppState, id: i64) -> AppResult<OccurrenceDto> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;
    let occ = occurrence_service::get_occurrence_dto(&conn, id)?;
    if occ.task_type != TASK_TYPE_NORMAL {
        return Err(AppError::Validation(
            "只有普通待办可以暂停进行中".into(),
        ));
    }
    conn.execute(
        "UPDATE task_occurrences SET started_at = NULL WHERE id = ?1",
        [id],
    )?;
    occurrence_service::get_occurrence_dto(&conn, id)
}

/// 按任务 ID 找到普通待办的唯一执行记录 ID（供 MCP 以 task_id 操作执行记录）
pub fn normal_occurrence_id(conn: &Connection, task_id: i64) -> AppResult<i64> {
    let task = get_task_by_id(conn, task_id)?;
    if task.task_type != TASK_TYPE_NORMAL {
        return Err(AppError::Validation(
            "只有普通待办支持该操作（周期任务请按每日执行记录操作）".into(),
        ));
    }
    conn.query_row(
        "SELECT id FROM task_occurrences WHERE task_id = ?1 ORDER BY id ASC LIMIT 1",
        [task_id],
        |row| row.get(0),
    )
    .map_err(|_| AppError::NotFound(format!("任务 #{task_id} 的执行记录")))
}

/// 逾期进行中的普通待办「重开并另选时间」：
/// - 校验为普通待办、状态待办、已手动开始（进行中）且已逾期；
/// - 新的开始日期 + 可选开始时间须不早于当前时间（分钟粒度）；只填日期时今天及以后允许；
/// - 清空原截止时间，可设置新的截止日期/时间（不得早于新的开始时间）；
/// - 清空 started_at 回到普通待办（之后仍需手动开始）；
/// - 写入一条改期轨迹，记录调整前后的起止时间。
pub fn reopen_task(state: &AppState, input: ReopenTaskInput) -> AppResult<OccurrenceDto> {
    let mut conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;
    let occ = occurrence_service::get_occurrence_dto(&conn, input.occurrence_id)?;
    if occ.task_type != TASK_TYPE_NORMAL {
        return Err(AppError::Validation("只有普通待办可以重开".into()));
    }
    if occ.status != STATUS_TODO {
        return Err(AppError::Validation("只有待办状态的任务可以重开".into()));
    }
    if occ.started_at.is_none() {
        return Err(AppError::Validation("只有进行中的任务可以重开".into()));
    }
    if occ.overdue_state != OverdueState::Overdue {
        return Err(AppError::Validation(
            "只有已逾期的进行中任务可以重开".into(),
        ));
    }

    let existing = get_task_by_id(&conn, occ.task_id)?;
    let Some(plan_date) = normalize_plan_date(Some(input.plan_date))? else {
        return Err(AppError::Validation("请选择新的开始日期".into()));
    };
    let plan_time = normalize_plan_time(Some(&plan_date), input.plan_time)?;
    validate_plan_start(Some(&plan_date), plan_time.as_deref())?;
    let (due_date, due_time, due_at, due_is_default) =
        compute_due_for_plan(Some(&plan_date), input.due_date, input.due_time)?;
    // 新的截止时间不得早于新的开始时间（按实际截止时刻比较；未填截止时间时按当天 23:59:59）
    if let (Some(due_date_str), Some(due_at_str)) = (due_date.as_deref(), due_at.as_deref()) {
        let start_date = repeat_service::parse_date(&plan_date)?;
        let start_time = match plan_time.as_deref() {
            Some(t) => repeat_service::parse_time(t)?,
            None => NaiveTime::MIN,
        };
        let start_utc = repeat_service::local_to_utc_iso(start_date, start_time);
        if due_at_str < start_utc.as_str() {
            return Err(AppError::Validation(format!(
                "截止时间（{due_date_str}）不能早于开始时间"
            )));
        }
    }

    let now = overdue_service::now_utc_iso();
    let due_default_flag: i64 = if due_is_default { 1 } else { 0 };
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO task_schedule_logs (task_id, old_start_date, old_plan_time, old_due_date, old_due_time, old_due_at, new_start_date, new_plan_time, new_due_date, new_due_time, new_due_at, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        rusqlite::params![
            existing.id,
            existing.start_date,
            existing.plan_time,
            existing.due_date,
            existing.due_time,
            existing.due_at,
            plan_date,
            plan_time,
            due_date,
            due_time,
            due_at,
            now
        ],
    )?;
    tx.execute(
        "UPDATE tasks SET start_date = ?1, plan_time = ?2, due_date = ?3, due_time = ?4, due_at = ?5, due_is_default = ?6, updated_at = ?7 WHERE id = ?8",
        rusqlite::params![plan_date, plan_time, due_date, due_time, due_at, due_default_flag, now, existing.id],
    )?;
    tx.execute(
        "UPDATE task_occurrences SET plan_date = ?1, due_at = ?2, started_at = NULL WHERE task_id = ?3",
        rusqlite::params![plan_date, due_at, existing.id],
    )?;
    tx.commit()?;

    occurrence_service::get_occurrence_dto(&conn, input.occurrence_id)
}

/// 查询改期轨迹（按记录时间倒序，最新的在前）
pub fn get_task_schedule_logs(state: &AppState, task_id: i64) -> AppResult<Vec<TaskScheduleLog>> {
    let conn = state.conn()?;
    let mut stmt = conn.prepare(
        "SELECT id, task_id, old_start_date, old_plan_time, old_due_date, old_due_time, old_due_at, \
         new_start_date, new_plan_time, new_due_date, new_due_time, new_due_at, created_at \
         FROM task_schedule_logs WHERE task_id = ?1 ORDER BY id DESC",
    )?;
    let mapped = stmt.query_map([task_id], |row| {
        Ok(TaskScheduleLog {
            id: row.get(0)?,
            task_id: row.get(1)?,
            old_start_date: row.get(2)?,
            old_plan_time: row.get(3)?,
            old_due_date: row.get(4)?,
            old_due_time: row.get(5)?,
            old_due_at: row.get(6)?,
            new_start_date: row.get(7)?,
            new_plan_time: row.get(8)?,
            new_due_date: row.get(9)?,
            new_due_time: row.get(10)?,
            new_due_at: row.get(11)?,
            created_at: row.get(12)?,
        })
    })?;
    let mut list = Vec::new();
    for item in mapped {
        list.push(item?);
    }
    Ok(list)
}

/// 查询所有处于手动「进行中」的普通待办（不受计划日期限制，按开始时间倒序）
pub fn list_in_progress_tasks(state: &AppState) -> AppResult<Vec<OccurrenceDto>> {
    let conn = state.conn()?;
    occurrence_service::query_occurrences(
        &conn,
        "WHERE t.task_type = 0 AND o.status = 0 AND o.started_at IS NOT NULL ORDER BY o.started_at DESC, o.id DESC",
        [],
        Utc::now(),
    )
}

// ---------------------------------------------------------------------------
// 查询接口
// ---------------------------------------------------------------------------

/// 今日任务的排序：未完成在前（按截止时间升序，逾期越久越靠前），
/// 其次是已完成（按完成时间倒序），最后是已取消
fn occurrence_sort_key(o: &OccurrenceDto) -> (i64, i64, i64) {
    match o.status {
        STATUS_TODO => {
            let due = o
                .due_at
                .as_deref()
                .and_then(overdue_service::parse_utc)
                .map(|d| d.timestamp())
                .unwrap_or(i64::MAX / 2);
            (0, due, o.id)
        }
        STATUS_DONE => {
            let completed = o
                .completed_at
                .as_deref()
                .and_then(overdue_service::parse_utc)
                .map(|d| d.timestamp())
                .unwrap_or(0);
            (1, -completed, o.id)
        }
        _ => (2, 0, o.id),
    }
}

/// 查询今日任务：启动/查询时按需补齐周期记录，同时返回今日进度与逾期的历史未完成待办。
///
/// 时间范围判定（截止日期包含当天一整天）：
/// - 是否逾期以截止时间为准：未完成且当前时间已晚于 `due_at` 才算逾期；
///   未设置截止时间的待办，计划日期当天结束后视为逾期。
/// - 今日任务包含：计划日期为今天的记录；以及计划日期早于今天、但截止时间尚未过去（`due_at` 在今天及以后）的记录——
///   其中未完成的持续显示（例如 24 号创建、截止日期为 25 号的待办，25 号当天仍显示在今日任务中，
///   25 号 23:59:59 结束后才进入逾期），今天已完成的也保留显示并计入今日进度。
pub fn get_today_tasks(state: &AppState) -> AppResult<TodayTasksDto> {
    let conn = state.conn()?;
    let today = repeat_service::today_local();
    let today_str = repeat_service::format_date(today);

    generate_for_all_active(&conn, today)?;

    let now = Utc::now();
    // 与数据库中 due_at / completed_at 相同的 UTC ISO 8601 格式（秒级、Z 结尾），可直接按字符串比较
    let now_iso = now.to_rfc3339_opts(SecondsFormat::Secs, true);
    // 今天本地 00:00:00 对应的 UTC 时间
    let today_start_iso = repeat_service::local_to_utc_iso(today, NaiveTime::MIN);
    let mut today_items = occurrence_service::query_occurrences(
        &conn,
        "WHERE o.plan_date = ?1 \
         OR (o.plan_date < ?1 AND o.due_at IS NOT NULL AND o.due_at >= ?3 AND (\
           (o.status = 0 AND o.due_at >= ?2) \
           OR (o.status = 1 AND o.completed_at IS NOT NULL AND o.completed_at >= ?3)\
         ))",
        rusqlite::params![today_str, now_iso, today_start_iso],
        now,
    )?;
    today_items.sort_by(|a, b| occurrence_sort_key(a).cmp(&occurrence_sort_key(b)));

    let overdue_items = occurrence_service::query_occurrences(
        &conn,
        "WHERE o.status = 0 AND (\
           (o.due_at IS NOT NULL AND o.due_at < ?2) \
           OR (o.due_at IS NULL AND o.plan_date < ?1)\
         ) ORDER BY o.due_at IS NULL, o.due_at ASC, o.plan_date ASC, o.id ASC",
        rusqlite::params![today_str, now_iso],
        now,
    )?;

    let cancelled = today_items
        .iter()
        .filter(|o| o.status == STATUS_CANCELLED)
        .count() as i64;
    let total = today_items.len() as i64 - cancelled;
    let done = today_items
        .iter()
        .filter(|o| o.status == STATUS_DONE)
        .count() as i64;
    let rate = if total > 0 {
        done as f64 / total as f64
    } else {
        0.0
    };

    Ok(TodayTasksDto {
        date: today_str,
        today: today_items,
        overdue: overdue_items,
        progress: ProgressDto {
            total,
            done,
            cancelled,
            rate,
        },
    })
}

/// 查询任务列表（任务模板 + 执行统计），支持按状态/类型/关键词筛选
pub fn get_tasks(state: &AppState, filter: Option<TaskFilter>) -> AppResult<Vec<TaskSummary>> {
    let conn = state.conn()?;
    let filter = filter.unwrap_or_default();
    let today = repeat_service::today_local();
    let today_str = repeat_service::format_date(today);

    generate_for_all_active(&conn, today)?;

    let mut sql = format!("SELECT {TASK_SELECT_COLUMNS} FROM tasks WHERE 1 = 1");
    let mut values: Vec<rusqlite::types::Value> = Vec::new();

    if let Some(task_type) = filter.task_type {
        sql.push_str(" AND task_type = ?");
        values.push(rusqlite::types::Value::Integer(task_type));
    }
    match filter.undated {
        // 只看无日期的普通待办
        Some(true) => sql.push_str(" AND start_date IS NULL"),
        // 排除无日期待办（周期任务始终有日期）
        Some(false) => sql.push_str(" AND start_date IS NOT NULL"),
        None => {}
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
    sql.push_str(" ORDER BY id DESC");

    let tasks: Vec<Task> = {
        let mut stmt = conn.prepare(&sql)?;
        let mapped = stmt.query_map(rusqlite::params_from_iter(values.iter()), task_from_row)?;
        let mut list = Vec::new();
        for item in mapped {
            list.push(item?);
        }
        list
    };

    let now = Utc::now();
    let mut summaries = Vec::new();
    for task in tasks {
        let rule_text = task.rule_text();
        let (total, done, today_occurrence, normal_occurrence) = if task.task_type == TASK_TYPE_NORMAL
        {
            let occurrences = occurrence_service::query_occurrences(
                &conn,
                "WHERE o.task_id = ?1 ORDER BY o.id ASC LIMIT 1",
                rusqlite::params![task.id],
                now,
            )?;
            let first = occurrences.into_iter().next();
            let total = if first.is_some() { 1 } else { 0 };
            let done = if first
                .as_ref()
                .map(|o| o.status == STATUS_DONE)
                .unwrap_or(false)
            {
                1
            } else {
                0
            };
            (total, done, first.clone(), first)
        } else {
            let (total, done) = occurrence_service::task_occurrence_counts(&conn, task.id)?;
            let today_occ = occurrence_service::query_occurrences(
                &conn,
                "WHERE o.task_id = ?1 AND o.plan_date = ?2 LIMIT 1",
                rusqlite::params![task.id, today_str],
                now,
            )?;
            (total, done, today_occ.into_iter().next(), None)
        };

        if let Some(status) = filter.status {
            let matches = today_occurrence
                .as_ref()
                .map(|o| o.status == status)
                .unwrap_or(false);
            if !matches {
                continue;
            }
        }
        if let Some(in_progress) = filter.in_progress {
            let matches = today_occurrence
                .as_ref()
                .map(is_in_progress)
                .unwrap_or(false);
            if matches != in_progress {
                continue;
            }
        }

        summaries.push(TaskSummary {
            task,
            rule_text,
            total,
            done,
            today_occurrence,
            normal_occurrence,
        });
    }

    Ok(summaries)
}

/// 查询历史执行记录（按计划日期倒序，最多返回 1000 条）。
/// 无日期待办不进入历史记录（无计划日期可归档），完成后在「所有待办」中查看。
pub fn get_task_history(state: &AppState, filter: Option<HistoryFilter>) -> AppResult<Vec<OccurrenceDto>> {
    let conn = state.conn()?;
    let filter = filter.unwrap_or_default();
    let today = repeat_service::today_local();

    generate_for_all_active(&conn, today)?;

    let mut clause = String::from("WHERE o.plan_date IS NOT NULL");
    let mut values: Vec<rusqlite::types::Value> = Vec::new();

    if let Some(task_id) = filter.task_id {
        clause.push_str(" AND o.task_id = ?");
        values.push(rusqlite::types::Value::Integer(task_id));
    }
    if let Some(from) = filter
        .from_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        repeat_service::parse_date(from)?;
        clause.push_str(" AND o.plan_date >= ?");
        values.push(rusqlite::types::Value::Text(from.to_string()));
    }
    if let Some(to) = filter
        .to_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        repeat_service::parse_date(to)?;
        clause.push_str(" AND o.plan_date <= ?");
        values.push(rusqlite::types::Value::Text(to.to_string()));
    }
    if let Some(status) = filter.status {
        clause.push_str(" AND o.status = ?");
        values.push(rusqlite::types::Value::Integer(status));
    }
    clause.push_str(" ORDER BY o.plan_date DESC, o.id DESC LIMIT 1000");

    let sql = format!("{OCCURRENCE_SELECT} {clause}");
    let now = Utc::now();
    let mut stmt = conn.prepare(&sql)?;
    let mapped = stmt.query_map(rusqlite::params_from_iter(values.iter()), |row| {
        occurrence_service::occurrence_from_row(row, now)
    })?;
    let mut list = Vec::new();
    for item in mapped {
        list.push(item?);
    }
    drop(stmt);
    occurrence_service::attach_subtasks(&conn, &mut list)?;
    Ok(list)
}

/// 按月汇总每天的执行情况（用于日历视图）：返回整月每一天（含农历信息，即使没有任务）
pub fn get_calendar_summary(state: &AppState, year: i32, month: u32) -> AppResult<Vec<DaySummary>> {
    if !(1..=12).contains(&month) {
        return Err(AppError::Validation("月份必须在 1 到 12 之间".into()));
    }
    if !(1970..=9999).contains(&year) {
        return Err(AppError::Validation("年份超出有效范围".into()));
    }

    let conn = state.conn()?;
    let today = repeat_service::today_local();
    generate_for_all_active(&conn, today)?;

    let first = NaiveDate::from_ymd_opt(year, month, 1)
        .ok_or_else(|| AppError::Validation("无效的年月".into()))?;
    let last_day = repeat_service::days_in_month(year, month);
    let last = NaiveDate::from_ymd_opt(year, month, last_day)
        .ok_or_else(|| AppError::Validation("无效的年月".into()))?;
    let from = repeat_service::format_date(first);
    let to = repeat_service::format_date(last);

    // 当月每天的执行统计：(总数, 已完成, 待办, 已取消)
    let mut counts: std::collections::HashMap<String, (i64, i64, i64, i64)> =
        std::collections::HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT plan_date, COUNT(*), \
             COALESCE(SUM(CASE WHEN status = 1 THEN 1 ELSE 0 END), 0), \
             COALESCE(SUM(CASE WHEN status = 0 THEN 1 ELSE 0 END), 0), \
             COALESCE(SUM(CASE WHEN status = 2 THEN 1 ELSE 0 END), 0) \
             FROM task_occurrences WHERE plan_date BETWEEN ?1 AND ?2 GROUP BY plan_date ORDER BY plan_date ASC",
        )?;
        let mapped = stmt.query_map(rusqlite::params![from, to], |row| {
            Ok((
                row.get::<_, String>(0)?,
                (
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ),
            ))
        })?;
        for item in mapped {
            let (date, stat) = item?;
            counts.insert(date, stat);
        }
    }

    let mut result: Vec<DaySummary> = Vec::with_capacity(last_day as usize);
    let mut date = first;
    while date <= last {
        let date_str = repeat_service::format_date(date);
        let (total, done, pending, cancelled) = counts.get(&date_str).copied().unwrap_or((0, 0, 0, 0));
        let (lunar_text, lunar_full) =
            match crate::services::lunar_service::to_lunar(date.year(), date.month(), date.day()) {
                Some(lunar) => (
                    crate::services::lunar_service::day_label(&lunar),
                    crate::services::lunar_service::full_label(&lunar),
                ),
                None => (String::new(), String::new()),
            };
        result.push(DaySummary {
            date: date_str,
            total,
            done,
            pending,
            cancelled,
            lunar_text,
            lunar_full,
        });
        date = repeat_service::next_day(date);
    }
    Ok(result)
}

/// 查询某一天的全部执行记录（用于日历选中某天后的详情）
pub fn get_occurrences_by_date(state: &AppState, date: &str) -> AppResult<Vec<OccurrenceDto>> {
    let conn = state.conn()?;
    let date_str = repeat_service::format_date(repeat_service::parse_date(date)?);
    let today = repeat_service::today_local();
    generate_for_all_active(&conn, today)?;

    occurrence_service::query_occurrences(
        &conn,
        "WHERE o.plan_date = ?1 ORDER BY CASE WHEN o.status = 0 THEN 0 WHEN o.status = 1 THEN 1 ELSE 2 END, o.due_at IS NULL, o.due_at ASC, o.id ASC",
        rusqlite::params![date_str],
        Utc::now(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::migrations;
    use crate::models::task::{CreateTaskInput, Task, TaskFilter, UpdateTaskInput};
    use std::path::PathBuf;
    use std::sync::Mutex;

    fn test_state() -> AppState {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        migrations::run(&conn).unwrap();
        AppState {
            db: Mutex::new(conn),
            db_path: PathBuf::from(":memory:"),
        }
    }

    fn create_normal(
        state: &AppState,
        title: &str,
        plan_date: Option<&str>,
        due_date: Option<&str>,
    ) -> Task {
        create_task(
            state,
            CreateTaskInput {
                title: title.to_string(),
                description: None,
                plan_date: plan_date.map(str::to_string),
                plan_time: None,
                due_date: due_date.map(str::to_string),
                due_time: None,
                reminder: None,
                subtasks: vec![],
            },
        )
        .unwrap()
    }

    fn update_normal(
        state: &AppState,
        task: &Task,
        plan_date: Option<&str>,
        plan_time: Option<&str>,
        due_date: Option<&str>,
        due_time: Option<&str>,
    ) -> AppResult<Task> {
        update_task(
            state,
            UpdateTaskInput {
                id: task.id,
                title: task.title.clone(),
                description: None,
                plan_date: plan_date.map(str::to_string),
                plan_time: plan_time.map(str::to_string),
                due_date: due_date.map(str::to_string),
                due_time: due_time.map(str::to_string),
                default_due_time: None,
                end_date: None,
                reminder: None,
                subtasks: None,
            },
        )
    }

    fn normal_occurrence_of(state: &AppState, task_id: i64) -> OccurrenceDto {
        let summaries = get_tasks(
            state,
            Some(TaskFilter {
                task_type: Some(TASK_TYPE_NORMAL),
                ..Default::default()
            }),
        )
        .unwrap();
        summaries
            .into_iter()
            .find(|s| s.task.id == task_id)
            .unwrap()
            .normal_occurrence
            .unwrap()
    }

    #[test]
    fn undated_task_create_and_filter() {
        let state = test_state();
        let undated = create_normal(&state, "随手记", None, None);
        assert!(undated.start_date.is_none());
        let occ = normal_occurrence_of(&state, undated.id);
        assert!(occ.plan_date.is_none());
        assert!(occ.due_at.is_none());
        assert_eq!(occ.status, STATUS_TODO);

        let dated = create_normal(&state, "明天做", Some("2099-12-26"), None);

        let all = get_tasks(&state, None).unwrap();
        assert_eq!(all.len(), 2);

        let only_undated = get_tasks(
            &state,
            Some(TaskFilter {
                undated: Some(true),
                ..Default::default()
            }),
        )
        .unwrap();
        assert_eq!(only_undated.len(), 1);
        assert_eq!(only_undated[0].task.id, undated.id);

        let only_dated = get_tasks(
            &state,
            Some(TaskFilter {
                undated: Some(false),
                ..Default::default()
            }),
        )
        .unwrap();
        assert_eq!(only_dated.len(), 1);
        assert_eq!(only_dated[0].task.id, dated.id);

        // 无日期待办不允许设置截止日期或计划时间
        let err = create_task(
            &state,
            CreateTaskInput {
                title: "错误".into(),
                description: None,
                plan_date: None,
                plan_time: None,
                due_date: Some("2026-12-26".into()),
                due_time: None,
                reminder: None,
                subtasks: vec![],
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("选择计划日期"));
        let err = create_task(
            &state,
            CreateTaskInput {
                title: "错误".into(),
                description: None,
                plan_date: None,
                plan_time: Some("09:00".into()),
                due_date: None,
                due_time: None,
                reminder: None,
                subtasks: vec![],
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("选择计划日期"));
    }

    #[test]
    fn undated_task_excluded_from_today_overdue_calendar_and_history() {
        let state = test_state();
        let undated = create_normal(&state, "无日期", None, None);
        // 完成无日期待办
        let occ = normal_occurrence_of(&state, undated.id);
        complete_occurrence(&state, occ.id).unwrap();
        // 过去的日期任务（未设截止时间）未完成：按现有规则进入逾期
        // （新建时开始时间不能早于当前时间，这里创建后直接回写为历史日期以模拟旧数据）
        let old = create_normal(&state, "很久以前的事", Some("2099-01-01"), None);
        {
            let conn = state.conn().unwrap();
            conn.execute("UPDATE tasks SET start_date = '2020-01-01' WHERE id = ?1", [old.id])
                .unwrap();
            conn.execute(
                "UPDATE task_occurrences SET plan_date = '2020-01-01' WHERE task_id = ?1",
                [old.id],
            )
            .unwrap();
        }

        let today = get_today_tasks(&state).unwrap();
        assert!(today.today.iter().all(|o| o.task_id != undated.id));
        assert!(today.overdue.iter().all(|o| o.task_id != undated.id));
        assert!(today.overdue.iter().any(|o| o.task_id == old.id));

        // 历史记录不含无日期待办（已完成也不计入）
        let history = get_task_history(&state, None).unwrap();
        assert!(history.iter().all(|o| o.task_id != undated.id));
        assert!(history.iter().any(|o| o.task_id == old.id));

        // 日历统计只统计有日期记录
        let calendar = get_calendar_summary(&state, 2020, 1).unwrap();
        let total: i64 = calendar.iter().map(|d| d.total).sum();
        assert_eq!(total, 1);
        let by_date = get_occurrences_by_date(&state, "2020-01-01").unwrap();
        assert!(by_date.iter().all(|o| o.task_id != undated.id));
    }

    #[test]
    fn schedule_between_undated_and_dated() {
        let state = test_state();
        let task = create_normal(&state, "任务", Some("2099-12-26"), Some("2099-12-27"));
        assert_eq!(task.start_date.as_deref(), Some("2099-12-26"));
        assert!(task.due_at.is_some());

        // 转为无日期时不能再带截止日期 / 计划时间
        let err = update_normal(&state, &task, None, None, Some("2099-12-27"), None).unwrap_err();
        assert!(err.to_string().contains("选择计划日期"));
        let err = update_normal(&state, &task, None, Some("09:00"), None, None).unwrap_err();
        assert!(err.to_string().contains("选择计划日期"));

        // 转为无日期：计划时间、截止日期/时间一并清空
        let undated = update_normal(&state, &task, None, None, None, None).unwrap();
        assert!(undated.start_date.is_none());
        assert!(undated.plan_time.is_none());
        assert!(undated.due_date.is_none());
        assert!(undated.due_time.is_none());
        assert!(undated.due_at.is_none());
        let occ = normal_occurrence_of(&state, task.id);
        assert!(occ.plan_date.is_none());
        assert!(occ.due_at.is_none());

        // 再安排回有日期 + 截止时间
        let dated = update_normal(
            &state,
            &undated,
            Some("2099-12-30"),
            Some("08:00"),
            Some("2099-12-31"),
            Some("18:00"),
        )
        .unwrap();
        assert_eq!(dated.start_date.as_deref(), Some("2099-12-30"));
        assert_eq!(dated.plan_time.as_deref(), Some("08:00"));
        assert_eq!(dated.due_date.as_deref(), Some("2099-12-31"));
        assert_eq!(dated.due_time.as_deref(), Some("18:00"));
        let occ = normal_occurrence_of(&state, task.id);
        assert_eq!(occ.plan_date.as_deref(), Some("2099-12-30"));
        assert!(occ.due_at.is_some());

        // 编辑为无日期的同时清空原截止信息
        let undated_again = update_normal(&state, &dated, None, Some(""), None, None).unwrap();
        assert!(undated_again.due_at.is_none());
        let occ_after = normal_occurrence_of(&state, task.id);
        assert!(occ_after.due_at.is_none());
    }

    #[test]
    fn validate_plan_start_rejects_past_and_allows_today_or_future() {
        let state = test_state();
        // 无日期（未安排）不校验
        assert!(validate_plan_start(None, None).is_ok());
        // 过去日期拒绝；今天仅日期允许
        assert!(validate_plan_start(Some("2020-01-01"), None).is_err());
        let today = repeat_service::format_date(repeat_service::today_local());
        assert!(validate_plan_start(Some(&today), None).is_ok());
        // 填了时间：等于当前分钟允许，早于当前分钟拒绝
        let now = Local::now();
        let hhmm = format!("{:02}:{:02}", now.hour(), now.minute());
        assert!(validate_plan_start(Some(&today), Some(&hhmm)).is_ok());
        if now.hour() > 0 || now.minute() > 0 {
            let earlier = now - chrono::Duration::minutes(1);
            let past_hhmm = format!("{:02}:{:02}", earlier.hour(), earlier.minute());
            let past_date = repeat_service::format_date(earlier.date_naive());
            assert!(validate_plan_start(Some(&past_date), Some(&past_hhmm)).is_err());
        }
        // 未来日期 + 任意时间允许
        assert!(validate_plan_start(Some("2099-12-26"), Some("08:00")).is_ok());

        // 新建：过去开始时间被拒绝
        let err = create_task(
            &state,
            CreateTaskInput {
                title: "过去".into(),
                description: None,
                plan_date: Some("2020-01-01".into()),
                plan_time: None,
                due_date: None,
                due_time: None,
                reminder: None,
                subtasks: vec![],
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("开始日期不能早于今天"));

        // 编辑旧任务：开始时间未改动则放行，改为过去则拒绝
        let task = create_normal(&state, "旧任务", Some("2099-12-26"), None);
        {
            let conn = state.conn().unwrap();
            conn.execute("UPDATE tasks SET start_date = '2020-01-01' WHERE id = ?1", [task.id])
                .unwrap();
            conn.execute(
                "UPDATE task_occurrences SET plan_date = '2020-01-01' WHERE task_id = ?1",
                [task.id],
            )
            .unwrap();
        }
        let old = get_task_by_id(&state.conn().unwrap(), task.id).unwrap();
        let renamed = update_normal(&state, &old, Some("2020-01-01"), None, None, None).unwrap();
        assert_eq!(renamed.start_date.as_deref(), Some("2020-01-01"));
        let err = update_normal(&state, &old, Some("2020-01-02"), None, None, None).unwrap_err();
        assert!(err.to_string().contains("开始日期不能早于今天"));
    }

    #[test]
    fn manual_in_progress_start_pause_and_clear_on_finish() {
        let state = test_state();
        // 有子项的待办：勾选部分子项不会自动进入进行中（必须手动开始）
        let task = create_task(
            &state,
            CreateTaskInput {
                title: "开发截图软件".into(),
                description: None,
                plan_date: Some("2099-12-26".into()),
                plan_time: None,
                due_date: None,
                due_time: None,
                reminder: None,
                subtasks: vec!["需求".into(), "界面".into()],
            },
        )
        .unwrap();
        let occ = normal_occurrence_of(&state, task.id);
        assert!(occ.started_at.is_none());
        assert!(!is_in_progress(&occ));

        let first_subtask = occ.subtasks[0].id;
        subtask_service::update_subtask(
            &state,
            crate::models::subtask::UpdateSubtaskInput {
                id: first_subtask,
                title: None,
                is_done: Some(true),
            },
        )
        .unwrap();
        let partial = normal_occurrence_of(&state, task.id);
        assert!(partial.started_at.is_none());
        assert!(!is_in_progress(&partial));
        assert!(list_in_progress_tasks(&state).unwrap().is_empty());

        // 手动开始 → 进行中，记录开始时间（重复开始保持原值）
        let started = start_occurrence(&state, occ.id).unwrap();
        let started_at = started.started_at.clone().expect("开始后应有开始时间");
        assert!(is_in_progress(&started));
        let again = start_occurrence(&state, occ.id).unwrap();
        assert_eq!(again.started_at.as_deref(), Some(started_at.as_str()));
        let list = list_in_progress_tasks(&state).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, occ.id);

        // 暂停 → 回到普通待办
        let paused = pause_occurrence(&state, occ.id).unwrap();
        assert!(paused.started_at.is_none());
        assert!(!is_in_progress(&paused));
        assert!(list_in_progress_tasks(&state).unwrap().is_empty());

        // 重新开始后完成：清空开始时间，撤销完成回到普通待办
        start_occurrence(&state, occ.id).unwrap();
        let done = complete_occurrence(&state, occ.id).unwrap();
        assert!(done.started_at.is_none());
        assert!(!is_in_progress(&done));
        let undone = undo_occurrence(&state, occ.id).unwrap();
        assert_eq!(undone.status, STATUS_TODO);
        assert!(undone.started_at.is_none());
        assert!(!is_in_progress(&undone));

        // 取消同样清空开始时间
        start_occurrence(&state, occ.id).unwrap();
        let cancelled = cancel_occurrence(&state, occ.id).unwrap();
        assert!(cancelled.started_at.is_none());
        assert!(!is_in_progress(&cancelled));
        // 非待办状态不能开始
        assert!(start_occurrence(&state, occ.id).is_err());
    }

    #[test]
    fn all_subtasks_done_completes_parent_and_clears_started_at() {
        let state = test_state();
        let task = create_task(
            &state,
            CreateTaskInput {
                title: "子项任务".into(),
                description: None,
                plan_date: Some("2099-12-26".into()),
                plan_time: None,
                due_date: None,
                due_time: None,
                reminder: None,
                subtasks: vec!["甲".into(), "乙".into()],
            },
        )
        .unwrap();
        let occ = normal_occurrence_of(&state, task.id);
        start_occurrence(&state, occ.id).unwrap();
        let ids: Vec<i64> = occ.subtasks.iter().map(|s| s.id).collect();
        for id in &ids {
            subtask_service::update_subtask(
                &state,
                crate::models::subtask::UpdateSubtaskInput {
                    id: *id,
                    title: None,
                    is_done: Some(true),
                },
            )
            .unwrap();
        }
        let done = normal_occurrence_of(&state, task.id);
        assert_eq!(done.status, STATUS_DONE);
        assert!(done.started_at.is_none());
        assert!(!is_in_progress(&done));
        // 取消勾选子项重新打开父任务：回到普通待办，不自动恢复进行中
        subtask_service::update_subtask(
            &state,
            crate::models::subtask::UpdateSubtaskInput {
                id: ids[0],
                title: None,
                is_done: Some(false),
            },
        )
        .unwrap();
        let reopened = normal_occurrence_of(&state, task.id);
        assert_eq!(reopened.status, STATUS_TODO);
        assert!(reopened.started_at.is_none());
        assert!(!is_in_progress(&reopened));
    }

    #[test]
    fn overdue_in_progress_reopen_reschedules_and_logs_trajectory() {
        let state = test_state();
        let task = create_task(
            &state,
            CreateTaskInput {
                title: "开发截图软件".into(),
                description: None,
                plan_date: Some("2099-12-26".into()),
                plan_time: Some("09:00".into()),
                due_date: Some("2099-12-27".into()),
                due_time: Some("18:00".into()),
                reminder: None,
                subtasks: vec!["需求".into(), "界面".into()],
            },
        )
        .unwrap();
        let occ = normal_occurrence_of(&state, task.id);
        let original_due_at = task.due_at.clone().unwrap();
        start_occurrence(&state, occ.id).unwrap();
        // 将执行记录的截止时间回写为过去，模拟已逾期的进行中任务
        {
            let conn = state.conn().unwrap();
            conn.execute(
                "UPDATE task_occurrences SET due_at = '2020-01-01T00:00:00Z' WHERE id = ?1",
                [occ.id],
            )
            .unwrap();
        }
        let overdue = normal_occurrence_of(&state, task.id);
        assert_eq!(overdue.overdue_state, OverdueState::Overdue);
        assert!(is_in_progress(&overdue));

        // 新开始时间早于当前时间：拒绝
        let err = reopen_task(
            &state,
            ReopenTaskInput {
                occurrence_id: occ.id,
                plan_date: "2020-01-02".into(),
                plan_time: None,
                due_date: None,
                due_time: None,
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("开始"));
        // 新截止时间早于新开始时间：拒绝
        let err = reopen_task(
            &state,
            ReopenTaskInput {
                occurrence_id: occ.id,
                plan_date: "2099-12-30".into(),
                plan_time: Some("09:00".into()),
                due_date: Some("2099-12-29".into()),
                due_time: None,
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("截止时间"));

        // 合法重开：清空原截止时间，写入新的开始/截止时间，回到待办并清空开始时间
        let reopened = reopen_task(
            &state,
            ReopenTaskInput {
                occurrence_id: occ.id,
                plan_date: "2099-12-30".into(),
                plan_time: Some("09:00".into()),
                due_date: Some("2099-12-31".into()),
                due_time: Some("10:00".into()),
            },
        )
        .unwrap();
        assert_eq!(reopened.status, STATUS_TODO);
        assert!(reopened.started_at.is_none());
        assert_eq!(reopened.plan_date.as_deref(), Some("2099-12-30"));
        assert_eq!(reopened.plan_time.as_deref(), Some("09:00"));
        assert_eq!(reopened.overdue_state, OverdueState::Pending);
        assert_eq!(reopened.subtasks.len(), 2);
        let updated = get_task_by_id(&state.conn().unwrap(), task.id).unwrap();
        assert_eq!(updated.start_date.as_deref(), Some("2099-12-30"));
        assert_eq!(updated.plan_time.as_deref(), Some("09:00"));
        assert_eq!(updated.due_date.as_deref(), Some("2099-12-31"));
        assert_eq!(updated.due_time.as_deref(), Some("10:00"));
        assert_ne!(updated.due_at.as_deref(), Some(original_due_at.as_str()));

        // 改期轨迹记录了调整前后的起止时间
        let logs = get_task_schedule_logs(&state, task.id).unwrap();
        assert_eq!(logs.len(), 1);
        let log = &logs[0];
        assert_eq!(log.task_id, task.id);
        assert_eq!(log.old_start_date.as_deref(), Some("2099-12-26"));
        assert_eq!(log.old_plan_time.as_deref(), Some("09:00"));
        assert_eq!(log.old_due_date.as_deref(), Some("2099-12-27"));
        assert_eq!(log.old_due_time.as_deref(), Some("18:00"));
        assert_eq!(log.old_due_at.as_deref(), Some(original_due_at.as_str()));
        assert_eq!(log.new_start_date.as_deref(), Some("2099-12-30"));
        assert_eq!(log.new_plan_time.as_deref(), Some("09:00"));
        assert_eq!(log.new_due_date.as_deref(), Some("2099-12-31"));
        assert_eq!(log.new_due_time.as_deref(), Some("10:00"));
        assert_eq!(log.new_due_at.as_deref(), updated.due_at.as_deref());

        // 重开后不再处于进行中，不能再次重开
        let err = reopen_task(
            &state,
            ReopenTaskInput {
                occurrence_id: occ.id,
                plan_date: "2099-12-30".into(),
                plan_time: None,
                due_date: None,
                due_time: None,
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("进行中"));

        // 不选新截止时间：原截止时间清空，不再判断逾期
        start_occurrence(&state, occ.id).unwrap();
        {
            let conn = state.conn().unwrap();
            conn.execute(
                "UPDATE task_occurrences SET due_at = '2020-01-01T00:00:00Z' WHERE id = ?1",
                [occ.id],
            )
            .unwrap();
        }
        let reopened_no_due = reopen_task(
            &state,
            ReopenTaskInput {
                occurrence_id: occ.id,
                plan_date: "2099-12-30".into(),
                plan_time: None,
                due_date: None,
                due_time: None,
            },
        )
        .unwrap();
        assert!(reopened_no_due.due_at.is_none());
        assert_eq!(reopened_no_due.overdue_state, OverdueState::NoDue);
        let updated = get_task_by_id(&state.conn().unwrap(), task.id).unwrap();
        assert!(updated.due_date.is_none());
        assert!(updated.due_time.is_none());
        assert!(updated.due_at.is_none());
        assert_eq!(get_task_schedule_logs(&state, task.id).unwrap().len(), 2);
    }
}
