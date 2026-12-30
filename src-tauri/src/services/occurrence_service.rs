use chrono::{DateTime, Utc};
use rusqlite::Connection;

use crate::error::{AppError, AppResult};
use crate::models::occurrence::{OccurrenceDto, STATUS_DONE};
use crate::models::task::{ReminderRule, RepeatRule, TASK_TYPE_REPEAT};
use crate::services::{overdue_service, subtask_service};

/// 查询执行记录时统一的 SELECT 片段（JOIN 任务表以带出标题、规则等信息）
pub const OCCURRENCE_SELECT: &str = "SELECT o.id, o.task_id, t.title, t.description, t.task_type, t.repeat_type, t.repeat_rule, t.reminder, o.plan_date, t.plan_time, o.due_at, t.default_due_time, t.due_is_default, o.status, o.completed_at, o.started_at, o.created_at FROM task_occurrences o JOIN tasks t ON t.id = o.task_id";

/// 将 JOIN 查询的一行转换为 `OccurrenceDto`，并在此处统一计算延期状态
pub fn occurrence_from_row(row: &rusqlite::Row<'_>, now: DateTime<Utc>) -> rusqlite::Result<OccurrenceDto> {
    let rule_json: Option<String> = row.get("repeat_rule")?;
    let repeat_rule = match rule_json {
        Some(s) if !s.trim().is_empty() => Some(serde_json::from_str::<RepeatRule>(&s).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(6, rusqlite::types::Type::Text, Box::new(e))
        })?),
        _ => None,
    };
    let reminder_json: Option<String> = row.get("reminder")?;
    let reminder = match reminder_json {
        Some(s) if !s.trim().is_empty() => Some(serde_json::from_str::<ReminderRule>(&s).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(7, rusqlite::types::Type::Text, Box::new(e))
        })?),
        _ => None,
    };
    let task_type: i64 = row.get("task_type")?;
    let default_due_time: Option<String> = row.get("default_due_time")?;
    let task_due_is_default: i64 = row.get("due_is_default")?;
    let status: i64 = row.get("status")?;
    let due_at: Option<String> = row.get("due_at")?;
    let completed_at: Option<String> = row.get("completed_at")?;

    let (overdue_state, delay_seconds) =
        overdue_service::evaluate(status, due_at.as_deref(), completed_at.as_deref(), now);

    // 默认截止标识：
    // - 周期任务：未设置默认截止时间时，以当天结束时间 23:59:59 作为默认判断基准
    // - 普通待办：选择了截止日期但未选择截止时间时，按截止日期当天 23:59:59
    let due_is_default = if task_type == TASK_TYPE_REPEAT {
        default_due_time
            .as_deref()
            .map(|s| s.trim().is_empty())
            .unwrap_or(true)
    } else {
        task_due_is_default != 0
    };

    Ok(OccurrenceDto {
        id: row.get("id")?,
        task_id: row.get("task_id")?,
        title: row.get("title")?,
        description: row.get("description")?,
        task_type,
        repeat_type: row.get("repeat_type")?,
        repeat_rule,
        reminder,
        plan_date: row.get("plan_date")?,
        plan_time: row.get("plan_time")?,
        due_at,
        due_is_default,
        status,
        completed_at,
        started_at: row.get("started_at")?,
        created_at: row.get("created_at")?,
        overdue_state,
        delay_seconds,
        subtasks: Vec::new(),
    })
}

/// 为一批执行记录批量填充子项列表（按 occurrence_id 分组，保持 sort_order 顺序）
pub fn attach_subtasks(conn: &Connection, occurrences: &mut [OccurrenceDto]) -> AppResult<()> {
    if occurrences.is_empty() {
        return Ok(());
    }
    let ids: Vec<i64> = occurrences.iter().map(|o| o.id).collect();
    let mut map = subtask_service::load_for_occurrences(conn, &ids)?;
    for occ in occurrences.iter_mut() {
        if let Some(subtasks) = map.remove(&occ.id) {
            occ.subtasks = subtasks;
        } else {
            occ.subtasks.clear();
        }
    }
    Ok(())
}

/// 按 WHERE 子句查询执行记录（where_clause 需以 `o.` 与 `t.` 别名引用表）
pub fn query_occurrences<P: rusqlite::Params>(
    conn: &Connection,
    where_clause: &str,
    params: P,
    now: DateTime<Utc>,
) -> AppResult<Vec<OccurrenceDto>> {
    let sql = format!("{OCCURRENCE_SELECT} {where_clause}");
    let mut stmt = conn.prepare(&sql)?;
    let mapped = stmt.query_map(params, |row| occurrence_from_row(row, now))?;
    let mut list = Vec::new();
    for item in mapped {
        list.push(item?);
    }
    drop(stmt);
    attach_subtasks(conn, &mut list)?;
    Ok(list)
}

/// 按执行记录 ID 查询单条 DTO
pub fn get_occurrence_dto(conn: &Connection, id: i64) -> AppResult<OccurrenceDto> {
    let mut list = query_occurrences(conn, "WHERE o.id = ?1", rusqlite::params![id], Utc::now())?;
    match list.pop() {
        Some(dto) => Ok(dto),
        None => Err(AppError::NotFound(format!("执行记录 #{id}"))),
    }
}

/// 统计某个任务的执行记录：(总记录数, 已完成数)
pub fn task_occurrence_counts(conn: &Connection, task_id: i64) -> AppResult<(i64, i64)> {
    let counts = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(CASE WHEN status = ?2 THEN 1 ELSE 0 END), 0) FROM task_occurrences WHERE task_id = ?1",
        rusqlite::params![task_id, STATUS_DONE],
        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
    )?;
    Ok(counts)
}
