use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use chrono::{DateTime, Datelike, Duration, Local, SecondsFormat, Utc};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::error::{AppError, AppResult};
use crate::models::occurrence::{STATUS_CANCELLED, STATUS_DONE, STATUS_TODO};
use crate::models::task::{ReminderRule, TASK_TYPE_REPEAT};
use crate::services::notifier::{self, SystemNotice};
use crate::services::{overdue_service, repeat_service, settings_service, task_service};
use crate::AppState;

const SCHEDULER_INTERVAL_SECS: u64 = 20;
const SCHEDULER_WINDOW_HOURS: i64 = 24;

/// 待展示的提醒条目（序列化给前端提醒窗口）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PendingReminder {
    pub task_id: i64,
    pub plan_date: String,
    pub title: String,
    /// 中文一行说明，例如「12 月 30 日 15:00 截止」「12 月 30 日 计划」
    pub detail: String,
    /// 提醒时间的 UTC ISO 字符串
    pub remind_at: String,
    /// 测试提醒不落库
    pub is_test: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PendingBatch {
    pub seq: u64,
    pub items: Vec<PendingReminder>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReminderCandidate {
    pub task_id: i64,
    pub plan_date: String,
    pub title: String,
    pub remind_at: String,
    pub detail: String,
}

fn candidate_to_pending(candidate: ReminderCandidate) -> PendingReminder {
    PendingReminder {
        task_id: candidate.task_id,
        plan_date: candidate.plan_date,
        title: candidate.title,
        detail: candidate.detail,
        remind_at: candidate.remind_at,
        is_test: false,
    }
}

fn format_detail(plan_date: &str, due_at: Option<&str>, due_is_default: bool) -> String {
    if let Some(due) = due_at.and_then(overdue_service::parse_utc) {
        let local = due.with_timezone(&Local);
        let date = format!("{} 月 {} 日", local.month(), local.day());
        if due_is_default {
            format!("{date} 截止")
        } else {
            format!("{date} {} 截止", local.format("%H:%M"))
        }
    } else if let Ok(date) = repeat_service::parse_date(plan_date) {
        format!("{} 月 {} 日 计划", date.month(), date.day())
    } else {
        format!("{plan_date} 计划")
    }
}

fn repeat_due_is_default(default_due_time: Option<&str>) -> bool {
    default_due_time
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
}

fn collect_pending_occurrences(
    conn: &Connection,
    window_start: DateTime<Utc>,
    now: DateTime<Utc>,
) -> AppResult<Vec<ReminderCandidate>> {
    let mut candidates: Vec<ReminderCandidate> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT o.task_id, o.plan_date, o.due_at, t.title, t.reminder, t.task_type, t.default_due_time, t.due_is_default \
             FROM task_occurrences o JOIN tasks t ON t.id = o.task_id \
             WHERE o.status = 0 AND t.reminder IS NOT NULL AND o.plan_date IS NOT NULL",
        )?;
        let mapped = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, i64>(7)?,
            ))
        })?;
        for row in mapped {
            let (
                task_id,
                plan_date,
                due_at,
                title,
                reminder_json,
                task_type,
                default_due_time,
                due_is_default_flag,
            ) = row?;
            let Ok(rule) = serde_json::from_str::<ReminderRule>(&reminder_json) else {
                continue;
            };
            let Some(remind_at) = rule.resolve(Some(&plan_date), due_at.as_deref())? else {
                continue;
            };
            let Some(remind_dt) = overdue_service::parse_utc(&remind_at) else {
                continue;
            };
            if remind_dt < window_start || remind_dt > now {
                continue;
            }
            let due_is_default = if task_type == TASK_TYPE_REPEAT {
                repeat_due_is_default(default_due_time.as_deref())
            } else {
                due_is_default_flag != 0
            };
            let detail = format_detail(&plan_date, due_at.as_deref(), due_is_default);
            candidates.push(ReminderCandidate {
                task_id,
                plan_date,
                title,
                remind_at,
                detail,
            });
        }
    }
    Ok(candidates)
}

fn collect_upcoming_repeat_occurrences(
    conn: &Connection,
    today: chrono::NaiveDate,
    window_start: DateTime<Utc>,
    now: DateTime<Utc>,
) -> AppResult<Vec<ReminderCandidate>> {
    let mut candidates = Vec::new();
    for task in task_service::list_active_repeat_tasks(conn)? {
        let Some(rule) = task.reminder.clone() else {
            continue;
        };
        let Some(repeat_rule) = task.repeat_rule.clone() else {
            continue;
        };
        let start = task
            .start_date
            .as_deref()
            .and_then(|s| repeat_service::parse_date(s).ok());
        let end = task
            .end_date
            .as_deref()
            .and_then(|s| repeat_service::parse_date(s).ok());
        let due_is_default = repeat_due_is_default(task.default_due_time.as_deref());
        let lookahead = rule.lookahead_days();
        for offset in 1..=lookahead {
            let date = today + Duration::days(offset as i64);
            if matches!(start, Some(start) if date < start) {
                continue;
            }
            if matches!(end, Some(end) if date > end) {
                continue;
            }
            if !repeat_service::rule_matches(&repeat_rule, date) {
                continue;
            }
            let date_str = repeat_service::format_date(date);
            let existing_status: Option<i64> = conn
                .query_row(
                    "SELECT status FROM task_occurrences WHERE task_id = ?1 AND plan_date = ?2",
                    rusqlite::params![task.id, date_str],
                    |row| row.get(0),
                )
                .optional()?;
            if matches!(existing_status, Some(status) if status != STATUS_TODO) {
                continue;
            }
            let due = repeat_service::occurrence_due_at(task.default_due_time.as_deref(), date)?;
            let Some(remind_at) = rule.resolve(Some(&date_str), Some(&due))? else {
                continue;
            };
            let Some(remind_dt) = overdue_service::parse_utc(&remind_at) else {
                continue;
            };
            if remind_dt < window_start || remind_dt > now {
                continue;
            }
            let detail = format_detail(&date_str, Some(&due), due_is_default);
            candidates.push(ReminderCandidate {
                task_id: task.id,
                plan_date: date_str,
                title: task.title.clone(),
                remind_at,
                detail,
            });
        }
    }
    Ok(candidates)
}

fn collect_snoozed_reminders(
    conn: &Connection,
    window_start: DateTime<Utc>,
    now: DateTime<Utc>,
) -> AppResult<Vec<ReminderCandidate>> {
    let mut candidates = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT s.task_id, s.plan_date, s.snooze_until, t.title, t.reminder, t.task_type, t.default_due_time, t.due_is_default, t.due_at, o.status, o.due_at \
             FROM task_reminder_snooze s \
             JOIN tasks t ON t.id = s.task_id \
             LEFT JOIN task_occurrences o ON o.task_id = s.task_id AND o.plan_date = s.plan_date",
        )?;
        let mapped = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, Option<i64>>(9)?,
                row.get::<_, Option<String>>(10)?,
            ))
        })?;
        let mut rows = Vec::new();
        for row in mapped {
            rows.push(row?);
        }
        drop(stmt);

        for (
            task_id,
            plan_date,
            snooze_until,
            title,
            reminder_json,
            task_type,
            default_due_time,
            due_is_default_flag,
            task_due_at,
            occurrence_status,
            occurrence_due_at,
        ) in rows
        {
            if matches!(occurrence_status, Some(status) if status != STATUS_TODO) {
                conn.execute(
                    "DELETE FROM task_reminder_snooze WHERE task_id = ?1 AND plan_date = ?2",
                    rusqlite::params![task_id, plan_date],
                )?;
                continue;
            }
            let Some(reminder_json) = reminder_json else {
                conn.execute(
                    "DELETE FROM task_reminder_snooze WHERE task_id = ?1 AND plan_date = ?2",
                    rusqlite::params![task_id, plan_date],
                )?;
                continue;
            };
            if serde_json::from_str::<ReminderRule>(&reminder_json).is_err() {
                continue;
            }
            let Some(snooze_dt) = overdue_service::parse_utc(&snooze_until) else {
                continue;
            };
            if snooze_dt < window_start || snooze_dt > now {
                continue;
            }
            let due_at = match occurrence_due_at {
                Some(due) => Some(due),
                None if task_type == TASK_TYPE_REPEAT => repeat_service::parse_date(&plan_date)
                    .ok()
                    .and_then(|date| {
                        repeat_service::occurrence_due_at(default_due_time.as_deref(), date).ok()
                    }),
                None => task_due_at,
            };
            let due_is_default = if task_type == TASK_TYPE_REPEAT {
                repeat_due_is_default(default_due_time.as_deref())
            } else {
                due_is_default_flag != 0
            };
            let detail = format_detail(&plan_date, due_at.as_deref(), due_is_default);
            candidates.push(ReminderCandidate {
                task_id,
                plan_date,
                title,
                remind_at: snooze_until,
                detail,
            });
        }
    }
    Ok(candidates)
}

pub fn collect_due_candidates(
    conn: &Connection,
    today: chrono::NaiveDate,
    now: DateTime<Utc>,
    window_hours: i64,
) -> AppResult<Vec<ReminderCandidate>> {
    let window_start = now - Duration::hours(window_hours.max(0));
    let mut candidates = collect_pending_occurrences(conn, window_start, now)?;
    candidates.extend(collect_upcoming_repeat_occurrences(
        conn,
        today,
        window_start,
        now,
    )?);
    candidates.extend(collect_snoozed_reminders(conn, window_start, now)?);

    candidates.sort_by(|a, b| {
        (a.remind_at.as_str(), a.task_id, a.plan_date.as_str()).cmp(&(
            b.remind_at.as_str(),
            b.task_id,
            b.plan_date.as_str(),
        ))
    });
    let mut seen = HashSet::new();
    candidates.retain(|c| seen.insert((c.task_id, c.plan_date.clone(), c.remind_at.clone())));
    Ok(candidates)
}

pub fn claim_candidates(
    conn: &Connection,
    candidates: &[ReminderCandidate],
    now_iso: &str,
) -> AppResult<Vec<ReminderCandidate>> {
    let mut insert = conn.prepare_cached(
        "INSERT OR IGNORE INTO task_reminder_log (task_id, plan_date, remind_at, fired_at) VALUES (?1, ?2, ?3, ?4)",
    )?;
    let mut delete_snooze = conn.prepare_cached(
        "DELETE FROM task_reminder_snooze WHERE task_id = ?1 AND plan_date = ?2 AND snooze_until = ?3",
    )?;
    let mut claimed = Vec::new();
    for candidate in candidates {
        let affected = insert.execute(rusqlite::params![
            candidate.task_id,
            candidate.plan_date,
            candidate.remind_at,
            now_iso
        ])?;
        if affected == 1 {
            delete_snooze.execute(rusqlite::params![
                candidate.task_id,
                candidate.plan_date,
                candidate.remind_at
            ])?;
            claimed.push(candidate.clone());
        }
    }
    Ok(claimed)
}

pub fn release_claims(conn: &Connection, claimed: &[ReminderCandidate]) -> AppResult<()> {
    let mut delete = conn.prepare_cached(
        "DELETE FROM task_reminder_log WHERE task_id = ?1 AND plan_date = ?2 AND remind_at = ?3",
    )?;
    for candidate in claimed {
        delete.execute(rusqlite::params![
            candidate.task_id,
            candidate.plan_date,
            candidate.remind_at
        ])?;
    }
    Ok(())
}

pub fn snooze(state: &AppState, task_id: i64, plan_date: &str, minutes: u32) -> AppResult<()> {
    if !(1..=1440).contains(&minutes) {
        return Err(AppError::Validation(
            "稍后提醒时间需在 1 到 1440 分钟之间".into(),
        ));
    }
    let date = repeat_service::parse_date(plan_date)?;
    let plan_date = repeat_service::format_date(date);
    let snooze_until = (Utc::now() + Duration::minutes(minutes as i64))
        .to_rfc3339_opts(SecondsFormat::Secs, true);
    let conn = state.conn()?;
    conn.execute(
        "INSERT INTO task_reminder_snooze (task_id, plan_date, snooze_until) VALUES (?1, ?2, ?3) \
         ON CONFLICT(task_id, plan_date) DO UPDATE SET snooze_until = excluded.snooze_until",
        rusqlite::params![task_id, plan_date, snooze_until],
    )?;
    Ok(())
}

pub fn complete_reminder(state: &AppState, task_id: i64, plan_date: &str) -> AppResult<()> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;
    let date = repeat_service::parse_date(plan_date)?;
    let plan_date = repeat_service::format_date(date);
    let now = overdue_service::now_utc_iso();

    let existing: Option<(i64, i64)> = conn
        .query_row(
            "SELECT id, status FROM task_occurrences WHERE task_id = ?1 AND plan_date = ?2 ORDER BY id ASC LIMIT 1",
            rusqlite::params![task_id, plan_date],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match existing {
        Some((occurrence_id, status)) => {
            if status == STATUS_CANCELLED {
                return Err(AppError::Validation(
                    "已取消的任务不能直接完成，请先恢复为待办".into(),
                ));
            }
            if status != STATUS_DONE {
                conn.execute(
                    "UPDATE task_occurrences SET status = ?1, completed_at = ?2 WHERE id = ?3",
                    rusqlite::params![STATUS_DONE, now, occurrence_id],
                )?;
            }
        }
        None => {
            let task = task_service::get_task_by_id(&conn, task_id)?;
            let due_at = if task.task_type == TASK_TYPE_REPEAT {
                Some(repeat_service::occurrence_due_at(
                    task.default_due_time.as_deref(),
                    date,
                )?)
            } else {
                task.due_at.clone()
            };
            conn.execute(
                "INSERT OR IGNORE INTO task_occurrences (task_id, plan_date, due_at, status, completed_at, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                rusqlite::params![task_id, plan_date, due_at, STATUS_DONE, now],
            )?;
        }
    }
    conn.execute(
        "DELETE FROM task_reminder_snooze WHERE task_id = ?1 AND plan_date = ?2",
        rusqlite::params![task_id, plan_date],
    )?;
    Ok(())
}

#[derive(Default)]
pub struct ReminderQueue {
    pub items: Mutex<Vec<PendingReminder>>,
    pub seq: AtomicU64,
}

impl ReminderQueue {
    fn lock_items(&self) -> std::sync::MutexGuard<'_, Vec<PendingReminder>> {
        self.items.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn push_batch(&self, new_items: Vec<PendingReminder>) -> PendingBatch {
        let mut items = self.lock_items();
        items.extend(new_items.iter().cloned());
        let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        PendingBatch {
            seq,
            items: new_items,
        }
    }

    pub fn snapshot(&self) -> PendingBatch {
        let items = self.lock_items().clone();
        let seq = self.seq.load(Ordering::SeqCst);
        PendingBatch { seq, items }
    }

    pub fn remove(&self, task_id: i64, plan_date: &str) -> (bool, PendingBatch) {
        let mut items = self.lock_items();
        let before = items.len();
        items.retain(|item| !(item.task_id == task_id && item.plan_date == plan_date));
        let removed = items.len() != before;
        let seq = self.seq.load(Ordering::SeqCst);
        (
            removed,
            PendingBatch {
                seq,
                items: items.clone(),
            },
        )
    }

    pub fn clear(&self) -> PendingBatch {
        let mut items = self.lock_items();
        items.clear();
        let seq = self.seq.load(Ordering::SeqCst);
        PendingBatch {
            seq,
            items: Vec::new(),
        }
    }
}

fn build_system_notice(items: &[PendingReminder]) -> SystemNotice {
    if items.len() == 1 {
        return SystemNotice {
            title: items[0].title.clone(),
            body: items[0].detail.clone(),
        };
    }
    let names: Vec<&str> = items.iter().take(3).map(|item| item.title.as_str()).collect();
    let mut body = names.join("、");
    if items.len() > 3 {
        body.push_str(&format!(" 等 {} 项", items.len()));
    }
    SystemNotice {
        title: format!("待办清单 · {} 条提醒", items.len()),
        body,
    }
}

pub fn deliver_batch(app: &AppHandle, items: Vec<PendingReminder>) -> bool {
    if items.is_empty() {
        return true;
    }
    let settings = {
        let state = app.state::<AppState>();
        let Ok(conn) = state.conn() else {
            return false;
        };
        match settings_service::load_settings(&conn) {
            Ok(settings) => settings,
            Err(_) => return false,
        }
    };
    if !settings.reminder_popup && !settings.reminder_system_notify {
        return true;
    }

    let mut delivered = false;
    if settings.reminder_popup {
        let window_existed = app.get_webview_window("widget").is_some();
        if crate::commands::window_commands::open_widget_internal_for_reminder(app).is_ok() {
            let batch = app.state::<ReminderQueue>().push_batch(items.clone());
            if window_existed {
                let _ = app.emit("reminder:batch", &batch);
            }
            if let Ok(conn) = app.state::<AppState>().conn() {
                if let Ok(latest) = settings_service::load_settings(&conn) {
                    crate::commands::settings_commands::emit_settings_events(app, &latest);
                }
            }
            delivered = true;
        }
    }
    if settings.reminder_system_notify {
        let notice = build_system_notice(&items);
        if notifier::send_system(app, &notice).is_ok() {
            delivered = true;
        }
    }
    delivered
}

pub fn send_test_reminder(app: &AppHandle) -> AppResult<PendingBatch> {
    let today = repeat_service::format_date(repeat_service::today_local());
    let now_iso = overdue_service::now_utc_iso();
    let items = vec![
        PendingReminder {
            task_id: -1,
            plan_date: today.clone(),
            title: "示例提醒：喝水休息".to_string(),
            detail: "记得起身活动一下，喝点水".to_string(),
            remind_at: now_iso.clone(),
            is_test: true,
        },
        PendingReminder {
            task_id: -2,
            plan_date: today,
            title: "示例提醒：下午三点会议".to_string(),
            detail: "15:00 开始，请提前准备会议材料".to_string(),
            remind_at: now_iso,
            is_test: true,
        },
    ];
    if !deliver_batch(app, items) {
        return Err(AppError::System(
            "发送提醒失败，请检查提醒方式设置".to_string(),
        ));
    }
    Ok(app.state::<ReminderQueue>().snapshot())
}

pub fn spawn_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            run_scheduler_tick(&app);
            tokio::time::sleep(std::time::Duration::from_secs(SCHEDULER_INTERVAL_SECS)).await;
        }
    });
}

fn run_scheduler_tick(app: &AppHandle) {
    let claimed = {
        let state = app.state::<AppState>();
        let Ok(conn) = state.conn() else {
            return;
        };
        let result: AppResult<Vec<ReminderCandidate>> = (|| {
            let today = repeat_service::today_local();
            for task in task_service::list_active_repeat_tasks(&conn)? {
                repeat_service::generate_for_task(&conn, &task, today)?;
            }
            let now = Utc::now();
            let candidates =
                collect_due_candidates(&conn, today, now, SCHEDULER_WINDOW_HOURS)?;
            if candidates.is_empty() {
                return Ok(Vec::new());
            }
            let now_iso = overdue_service::now_utc_iso();
            claim_candidates(&conn, &candidates, &now_iso)
        })();
        match result {
            Ok(claimed) => claimed,
            Err(error) => {
                eprintln!("提醒调度检查失败：{error}");
                return;
            }
        }
    };
    if claimed.is_empty() {
        return;
    }
    let pending: Vec<PendingReminder> = claimed.iter().cloned().map(candidate_to_pending).collect();
    if !deliver_batch(app, pending) {
        if let Ok(conn) = app.state::<AppState>().conn() {
            let _ = release_claims(&conn, &claimed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::migrations;
    use crate::models::task::{
        CreateRepeatTaskInput, CreateTaskInput, ReminderRule, RepeatRule, Task, UpdateTaskInput,
        MAX_REMINDER_DAYS, REPEAT_DAILY,
    };
    use chrono::{NaiveDate, NaiveTime};
    use std::path::PathBuf;
    use std::sync::Mutex as StdMutex;

    fn test_state() -> AppState {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        migrations::run(&conn).unwrap();
        AppState {
            db: StdMutex::new(conn),
            db_path: PathBuf::from(":memory:"),
        }
    }

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn local_now(date: NaiveDate, time: NaiveTime) -> DateTime<Utc> {
        overdue_service::parse_utc(&repeat_service::local_to_utc_iso(date, time)).unwrap()
    }

    fn create_normal(
        state: &AppState,
        title: &str,
        plan_date: Option<&str>,
        due_date: Option<&str>,
        due_time: Option<&str>,
        reminder: Option<ReminderRule>,
    ) -> AppResult<Task> {
        task_service::create_task(
            state,
            CreateTaskInput {
                title: title.to_string(),
                description: None,
                plan_date: plan_date.map(str::to_string),
                plan_time: None,
                due_date: due_date.map(str::to_string),
                due_time: due_time.map(str::to_string),
                reminder,
                subtasks: vec![],
            },
        )
    }

    fn insert_repeat_task(
        conn: &Connection,
        title: &str,
        rule: RepeatRule,
        start_date: &str,
        end_date: Option<&str>,
        default_due_time: Option<&str>,
        reminder: Option<ReminderRule>,
        is_active: bool,
    ) -> i64 {
        let repeat_type = rule.expected_type();
        let rule_json = serde_json::to_string(&rule).unwrap();
        let reminder_json = reminder.map(|r| serde_json::to_string(&r).unwrap());
        conn.execute(
            "INSERT INTO tasks (title, description, task_type, repeat_type, repeat_rule, start_date, end_date, default_due_time, is_active, created_at, updated_at, reminder) VALUES (?1, '', 1, ?2, ?3, ?4, ?5, ?6, ?7, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', ?8)",
            rusqlite::params![
                title,
                repeat_type,
                rule_json,
                start_date,
                end_date,
                default_due_time,
                if is_active { 1 } else { 0 },
                reminder_json,
            ],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn generate_for_repeat(conn: &Connection, task_id: i64, today: NaiveDate) {
        let task = task_service::get_task_by_id(conn, task_id).unwrap();
        repeat_service::generate_for_task(conn, &task, today).unwrap();
    }

    #[test]
    fn reminder_rule_validate_normalize_resolve_and_lookahead() {
        assert!(ReminderRule::BeforeDue { minutes_before: 0 }.validate().is_ok());
        assert!(ReminderRule::BeforeDue {
            minutes_before: MAX_REMINDER_DAYS * 1440
        }
        .validate()
        .is_ok());
        assert!(ReminderRule::BeforeDue {
            minutes_before: MAX_REMINDER_DAYS * 1440 + 1
        }
        .validate()
        .unwrap_err()
        .to_string()
        .contains("365"));
        assert!(ReminderRule::AtTime {
            days_before: MAX_REMINDER_DAYS,
            time: "09:00".into()
        }
        .validate()
        .is_ok());
        assert!(ReminderRule::AtTime {
            days_before: MAX_REMINDER_DAYS + 1,
            time: "09:00".into()
        }
        .validate()
        .is_err());
        assert!(ReminderRule::AtTime {
            days_before: 0,
            time: "25:00".into()
        }
        .validate()
        .is_err());

        assert_eq!(
            ReminderRule::AtTime {
                days_before: 1,
                time: "09:05:00".into()
            }
            .normalized(),
            ReminderRule::AtTime {
                days_before: 1,
                time: "09:05".into()
            }
        );
        assert_eq!(
            ReminderRule::BeforeDue { minutes_before: 30 }.normalized(),
            ReminderRule::BeforeDue { minutes_before: 30 }
        );

        assert_eq!(
            ReminderRule::BeforeDue { minutes_before: 0 }.lookahead_days(),
            1
        );
        assert_eq!(
            ReminderRule::BeforeDue { minutes_before: 1439 }.lookahead_days(),
            1
        );
        assert_eq!(
            ReminderRule::BeforeDue { minutes_before: 1440 }.lookahead_days(),
            2
        );
        assert_eq!(
            ReminderRule::AtTime {
                days_before: 0,
                time: "09:00".into()
            }
            .lookahead_days(),
            1
        );
        assert_eq!(
            ReminderRule::AtTime {
                days_before: 3,
                time: "09:00".into()
            }
            .lookahead_days(),
            4
        );

        let due = repeat_service::local_to_utc_iso(d(2026, 12, 30), t(15, 0));
        let resolved = ReminderRule::BeforeDue { minutes_before: 30 }
            .resolve(Some("2026-12-30"), Some(&due))
            .unwrap()
            .unwrap();
        let expected = (overdue_service::parse_utc(&due).unwrap() - Duration::minutes(30))
            .to_rfc3339_opts(SecondsFormat::Secs, true);
        assert_eq!(resolved, expected);
        assert_eq!(
            ReminderRule::BeforeDue { minutes_before: 30 }
                .resolve(Some("2026-12-30"), None)
                .unwrap(),
            None
        );
        assert_eq!(
            ReminderRule::BeforeDue { minutes_before: 0 }
                .resolve(Some("2026-12-30"), Some(&due))
                .unwrap()
                .unwrap(),
            due
        );

        let plan = "2026-12-30";
        assert_eq!(
            ReminderRule::AtTime {
                days_before: 0,
                time: "09:00".into()
            }
            .resolve(Some(plan), None)
            .unwrap()
            .unwrap(),
            repeat_service::local_to_utc_iso(d(2026, 12, 30), t(9, 0))
        );
        assert_eq!(
            ReminderRule::AtTime {
                days_before: 1,
                time: "09:00".into()
            }
            .resolve(Some(plan), None)
            .unwrap()
            .unwrap(),
            repeat_service::local_to_utc_iso(d(2026, 12, 29), t(9, 0))
        );
        let due_anchor = repeat_service::local_to_utc_iso(d(2026, 12, 31), t(18, 0));
        assert_eq!(
            ReminderRule::AtTime {
                days_before: 0,
                time: "09:00".into()
            }
            .resolve(Some("2026-12-29"), Some(&due_anchor))
            .unwrap()
            .unwrap(),
            repeat_service::local_to_utc_iso(d(2026, 12, 31), t(9, 0))
        );
        assert_eq!(
            ReminderRule::AtTime {
                days_before: 0,
                time: "09:00".into()
            }
            .resolve(None, None)
            .unwrap(),
            None
        );
    }

    #[test]
    fn normal_task_reminder_validation() {
        let state = test_state();
        let before = ReminderRule::BeforeDue { minutes_before: 30 };
        let at = ReminderRule::AtTime {
            days_before: 0,
            time: "09:00".into(),
        };

        let err = create_normal(&state, "无计划", None, None, None, Some(at.clone())).unwrap_err();
        assert!(err.to_string().contains("设置提醒前请先选择计划日期"));
        let err = create_normal(&state, "无计划", None, None, None, Some(before.clone())).unwrap_err();
        assert!(err.to_string().contains("设置提醒前请先选择计划日期"));

        let err = create_normal(
            &state,
            "默认截止",
            Some("2026-12-30"),
            Some("2026-12-30"),
            None,
            Some(before.clone()),
        )
        .unwrap_err();
        assert!(err.to_string().contains("提前时长提醒需要先填写截止时间"));

        let ok = create_normal(
            &state,
            "明确截止",
            Some("2026-12-30"),
            Some("2026-12-30"),
            Some("15:00"),
            Some(before),
        )
        .unwrap();
        assert_eq!(
            ok.reminder,
            Some(ReminderRule::BeforeDue { minutes_before: 30 })
        );

        let ok_at = create_normal(&state, "指定时刻", Some("2026-12-30"), None, None, Some(at.clone()))
            .unwrap();
        assert_eq!(ok_at.reminder, Some(at));
    }

    #[test]
    fn repeat_task_reminder_validation() {
        let state = test_state();
        let before = ReminderRule::BeforeDue { minutes_before: 30 };
        let make_input = |reminder: Option<ReminderRule>, default_due_time: Option<&str>| {
            CreateRepeatTaskInput {
                title: "周期".into(),
                description: None,
                repeat_type: REPEAT_DAILY,
                repeat_rule: RepeatRule::Daily,
                start_date: "2099-01-01".into(),
                end_date: None,
                default_due_time: default_due_time.map(str::to_string),
                reminder,
            }
        };

        let err = repeat_service::create_repeat_task(&state, make_input(Some(before.clone()), None))
            .unwrap_err();
        assert!(err.to_string().contains("默认截止时间"));
        let ok = repeat_service::create_repeat_task(
            &state,
            make_input(Some(before), Some("10:00")),
        )
        .unwrap();
        assert_eq!(
            ok.reminder,
            Some(ReminderRule::BeforeDue { minutes_before: 30 })
        );
        let at = ReminderRule::AtTime {
            days_before: 2,
            time: "09:00".into(),
        };
        let ok_at =
            repeat_service::create_repeat_task(&state, make_input(Some(at.clone()), None)).unwrap();
        assert_eq!(ok_at.reminder, Some(at));
    }

    #[test]
    fn update_task_reminder_set_and_clear() {
        let state = test_state();
        let task = create_normal(
            &state,
            "任务",
            Some("2026-12-30"),
            Some("2026-12-30"),
            Some("15:00"),
            None,
        )
        .unwrap();
        let updated = task_service::update_task(
            &state,
            UpdateTaskInput {
                id: task.id,
                title: task.title.clone(),
                description: None,
                plan_date: Some("2026-12-30".into()),
                plan_time: None,
                due_date: Some("2026-12-30".into()),
                due_time: Some("15:00".into()),
                default_due_time: None,
                end_date: None,
                reminder: Some(ReminderRule::BeforeDue { minutes_before: 10 }),
                subtasks: None,
            },
        )
        .unwrap();
        assert_eq!(
            updated.reminder,
            Some(ReminderRule::BeforeDue { minutes_before: 10 })
        );

        let cleared = task_service::update_task(
            &state,
            UpdateTaskInput {
                id: task.id,
                title: task.title.clone(),
                description: None,
                plan_date: Some("2026-12-30".into()),
                plan_time: None,
                due_date: Some("2026-12-30".into()),
                due_time: Some("15:00".into()),
                default_due_time: None,
                end_date: None,
                reminder: None,
                subtasks: None,
            },
        )
        .unwrap();
        assert_eq!(cleared.reminder, None);

        let repeat = repeat_service::create_repeat_task(
            &state,
            CreateRepeatTaskInput {
                title: "周期".into(),
                description: None,
                repeat_type: REPEAT_DAILY,
                repeat_rule: RepeatRule::Daily,
                start_date: "2099-01-01".into(),
                end_date: None,
                default_due_time: Some("10:00".into()),
                reminder: None,
            },
        )
        .unwrap();
        let repeat_updated = task_service::update_task(
            &state,
            UpdateTaskInput {
                id: repeat.id,
                title: repeat.title.clone(),
                description: None,
                plan_date: None,
                plan_time: None,
                due_date: None,
                due_time: None,
                default_due_time: Some("10:00".into()),
                end_date: None,
                reminder: Some(ReminderRule::AtTime {
                    days_before: 1,
                    time: "08:30:00".into(),
                }),
                subtasks: None,
            },
        )
        .unwrap();
        assert_eq!(
            repeat_updated.reminder,
            Some(ReminderRule::AtTime {
                days_before: 1,
                time: "08:30".into()
            })
        );
        let repeat_cleared = task_service::update_task(
            &state,
            UpdateTaskInput {
                id: repeat.id,
                title: repeat.title.clone(),
                description: None,
                plan_date: None,
                plan_time: None,
                due_date: None,
                due_time: None,
                default_due_time: Some("10:00".into()),
                end_date: None,
                reminder: None,
                subtasks: None,
            },
        )
        .unwrap();
        assert_eq!(repeat_cleared.reminder, None);
    }

    #[test]
    fn collect_existing_pending_occurrences_only() {
        let state = test_state();
        let today = d(2026, 12, 30);
        let now = local_now(today, t(14, 31));

        let explicit = create_normal(
            &state,
            "明确截止",
            Some("2026-12-30"),
            Some("2026-12-30"),
            Some("15:00"),
            Some(ReminderRule::BeforeDue { minutes_before: 30 }),
        )
        .unwrap();
        let default_due = create_normal(
            &state,
            "默认截止",
            Some("2026-12-30"),
            Some("2026-12-30"),
            None,
            Some(ReminderRule::AtTime {
                days_before: 0,
                time: "09:00".into(),
            }),
        )
        .unwrap();
        let no_due = create_normal(
            &state,
            "无截止",
            Some("2026-12-30"),
            None,
            None,
            Some(ReminderRule::AtTime {
                days_before: 0,
                time: "09:00".into(),
            }),
        )
        .unwrap();
        let done = create_normal(
            &state,
            "已完成",
            Some("2026-12-30"),
            Some("2026-12-30"),
            Some("15:00"),
            Some(ReminderRule::BeforeDue { minutes_before: 30 }),
        )
        .unwrap();
        let cancelled = create_normal(
            &state,
            "已取消",
            Some("2026-12-30"),
            Some("2026-12-30"),
            Some("15:00"),
            Some(ReminderRule::BeforeDue { minutes_before: 30 }),
        )
        .unwrap();
        let old = create_normal(
            &state,
            "超过窗口",
            Some("2026-12-30"),
            None,
            None,
            Some(ReminderRule::AtTime {
                days_before: 0,
                time: "09:00".into(),
            }),
        )
        .unwrap();
        // 创建后回写为更早的计划日期，模拟历史任务（新建时开始时间不能早于当前时间）
        {
            let conn = state.conn().unwrap();
            conn.execute("UPDATE tasks SET start_date = '2026-12-29' WHERE id = ?1", [old.id])
                .unwrap();
            conn.execute(
                "UPDATE task_occurrences SET plan_date = '2026-12-29' WHERE task_id = ?1",
                [old.id],
            )
            .unwrap();
        }
        let no_reminder = create_normal(
            &state,
            "无提醒",
            Some("2026-12-30"),
            Some("2026-12-30"),
            Some("15:00"),
            None,
        )
        .unwrap();

        let done_occ = {
            let conn = state.conn().unwrap();
            conn.query_row(
                "SELECT id FROM task_occurrences WHERE task_id = ?1",
                [done.id],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
        };
        task_service::complete_occurrence(&state, done_occ).unwrap();
        let cancelled_occ = {
            let conn = state.conn().unwrap();
            conn.query_row(
                "SELECT id FROM task_occurrences WHERE task_id = ?1",
                [cancelled.id],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
        };
        task_service::cancel_occurrence(&state, cancelled_occ).unwrap();

        let conn = state.conn().unwrap();
        let candidates = collect_due_candidates(&conn, today, now, 24).unwrap();
        assert_eq!(candidates.len(), 3);
        assert!(candidates.iter().all(|c| c.task_id != done.id));
        assert!(candidates.iter().all(|c| c.task_id != cancelled.id));
        assert!(candidates.iter().all(|c| c.task_id != old.id));
        assert!(candidates.iter().all(|c| c.task_id != no_reminder.id));

        let explicit_c = candidates.iter().find(|c| c.task_id == explicit.id).unwrap();
        assert_eq!(explicit_c.detail, "12 月 30 日 15:00 截止");
        assert_eq!(
            explicit_c.remind_at,
            repeat_service::local_to_utc_iso(today, t(14, 30))
        );

        let default_c = candidates.iter().find(|c| c.task_id == default_due.id).unwrap();
        assert_eq!(default_c.detail, "12 月 30 日 截止");
        assert_eq!(
            default_c.remind_at,
            repeat_service::local_to_utc_iso(today, t(9, 0))
        );

        let no_due_c = candidates.iter().find(|c| c.task_id == no_due.id).unwrap();
        assert_eq!(no_due_c.detail, "12 月 30 日 计划");
    }

    #[test]
    fn collect_future_repeat_occurrences_and_rules() {
        let state = test_state();
        let conn = state.conn().unwrap();
        let today = d(2026, 12, 30);
        let now = local_now(today, t(9, 5));

        let task_id = insert_repeat_task(
            &conn,
            "每日打卡",
            RepeatRule::Daily,
            "2026-12-30",
            None,
            Some("15:00"),
            Some(ReminderRule::AtTime {
                days_before: 1,
                time: "09:00".into(),
            }),
            true,
        );
        generate_for_repeat(&conn, task_id, today);

        let candidates = collect_due_candidates(&conn, today, now, 24).unwrap();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].task_id, task_id);
        assert_eq!(candidates[0].plan_date, "2026-12-31");
        assert_eq!(
            candidates[0].remind_at,
            repeat_service::local_to_utc_iso(today, t(9, 0))
        );
        assert_eq!(candidates[0].detail, "12 月 31 日 15:00 截止");

        conn.execute(
            "INSERT INTO task_occurrences (task_id, plan_date, due_at, status, created_at) VALUES (?1, '2026-12-31', NULL, 1, '2026-12-30T00:00:00Z')",
            [task_id],
        )
        .unwrap();
        assert!(collect_due_candidates(&conn, today, now, 24).unwrap().is_empty());
        conn.execute(
            "UPDATE task_occurrences SET status = 2 WHERE task_id = ?1 AND plan_date = '2026-12-31'",
            [task_id],
        )
        .unwrap();
        assert!(collect_due_candidates(&conn, today, now, 24).unwrap().is_empty());

        let end_task = insert_repeat_task(
            &conn,
            "有结束日期",
            RepeatRule::Daily,
            "2026-12-30",
            Some("2026-12-30"),
            None,
            Some(ReminderRule::AtTime {
                days_before: 1,
                time: "09:00".into(),
            }),
            true,
        );
        let candidates_end = collect_due_candidates(&conn, today, now, 24).unwrap();
        assert!(candidates_end.iter().all(|c| c.task_id != end_task));

        let paused_id = insert_repeat_task(
            &conn,
            "暂停任务",
            RepeatRule::Daily,
            "2026-12-30",
            None,
            Some("10:00"),
            Some(ReminderRule::AtTime {
                days_before: 1,
                time: "09:00".into(),
            }),
            true,
        );
        generate_for_repeat(&conn, paused_id, today);
        conn.execute("UPDATE tasks SET is_active = 0 WHERE id = ?1", [paused_id])
            .unwrap();
        let candidates_paused = collect_due_candidates(&conn, today, now, 48).unwrap();
        assert!(candidates_paused
            .iter()
            .any(|c| c.task_id == paused_id && c.plan_date == "2026-12-30"));
        assert!(candidates_paused
            .iter()
            .all(|c| !(c.task_id == paused_id && c.plan_date == "2026-12-31")));
    }

    #[test]
    fn collect_snooze_and_claim_idempotent_and_release() {
        let state = test_state();
        let today = d(2026, 12, 30);
        let now = local_now(today, t(14, 5));
        let task = create_normal(
            &state,
            "稍后提醒任务",
            Some("2026-12-30"),
            Some("2026-12-30"),
            Some("18:00"),
            Some(ReminderRule::BeforeDue { minutes_before: 30 }),
        )
        .unwrap();
        let done_task = create_normal(
            &state,
            "已完成任务",
            Some("2026-12-30"),
            Some("2026-12-30"),
            Some("18:00"),
            Some(ReminderRule::BeforeDue { minutes_before: 30 }),
        )
        .unwrap();
        let done_occ = {
            let conn = state.conn().unwrap();
            conn.query_row(
                "SELECT id FROM task_occurrences WHERE task_id = ?1",
                [done_task.id],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
        };
        task_service::complete_occurrence(&state, done_occ).unwrap();

        let snooze_until = repeat_service::local_to_utc_iso(today, t(14, 0));
        {
            let conn = state.conn().unwrap();
            conn.execute(
                "INSERT INTO task_reminder_snooze (task_id, plan_date, snooze_until) VALUES (?1, '2026-12-30', ?2)",
                rusqlite::params![task.id, snooze_until],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO task_reminder_snooze (task_id, plan_date, snooze_until) VALUES (?1, '2026-12-30', ?2)",
                rusqlite::params![done_task.id, snooze_until],
            )
            .unwrap();
        }

        {
            let conn = state.conn().unwrap();
            let candidates = collect_due_candidates(&conn, today, now, 24).unwrap();
            assert_eq!(candidates.len(), 1);
            assert_eq!(candidates[0].task_id, task.id);
            assert_eq!(candidates[0].remind_at, snooze_until);
            let done_snooze_left: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM task_reminder_snooze WHERE task_id = ?1",
                    [done_task.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(done_snooze_left, 0);

            let claimed = claim_candidates(&conn, &candidates, "2026-12-30T06:05:00Z").unwrap();
            assert_eq!(claimed.len(), 1);
            let snooze_left: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM task_reminder_snooze WHERE task_id = ?1",
                    [task.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(snooze_left, 0);

            assert!(claim_candidates(&conn, &candidates, "2026-12-30T06:05:00Z")
                .unwrap()
                .is_empty());

            release_claims(&conn, &claimed).unwrap();
            let again = claim_candidates(&conn, &candidates, "2026-12-30T06:06:00Z").unwrap();
            assert_eq!(again.len(), 1);
            let fired_at: String = conn
                .query_row(
                    "SELECT fired_at FROM task_reminder_log WHERE task_id = ?1",
                    [task.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(fired_at, "2026-12-30T06:06:00Z");
        }
    }

    #[test]
    fn complete_reminder_creates_completed_future_occurrence_and_clears_snooze() {
        let state = test_state();
        let today = d(2026, 12, 30);
        let task_id = {
            let conn = state.conn().unwrap();
            let id = insert_repeat_task(
                &conn,
                "未来周期任务",
                RepeatRule::Daily,
                "2026-12-30",
                None,
                Some("15:00"),
                Some(ReminderRule::AtTime {
                    days_before: 1,
                    time: "09:00".into(),
                }),
                true,
            );
            generate_for_repeat(&conn, id, today);
            conn.execute(
                "INSERT INTO task_reminder_snooze (task_id, plan_date, snooze_until) VALUES (?1, '2026-12-31', '2026-12-30T01:05:00Z')",
                [id],
            )
            .unwrap();
            id
        };
        complete_reminder(&state, task_id, "2026-12-31").unwrap();
        {
            let conn = state.conn().unwrap();
            let (status, completed_at, due_at): (i64, Option<String>, Option<String>) = conn
                .query_row(
                    "SELECT status, completed_at, due_at FROM task_occurrences WHERE task_id = ?1 AND plan_date = '2026-12-31'",
                    [task_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .unwrap();
            assert_eq!(status, STATUS_DONE);
            assert!(completed_at.is_some());
            assert_eq!(
                due_at.as_deref(),
                Some(
                    repeat_service::local_to_utc_iso(d(2026, 12, 31), t(15, 0)).as_str()
                )
            );
            let snooze_left: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM task_reminder_snooze WHERE task_id = ?1",
                    [task_id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(snooze_left, 0);

            let task = task_service::get_task_by_id(&conn, task_id).unwrap();
            let generated = repeat_service::generate_for_task(&conn, &task, d(2026, 12, 31)).unwrap();
            assert_eq!(generated, 0);
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM task_occurrences WHERE task_id = ?1 AND plan_date = '2026-12-31'",
                    [task_id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1);
            let status_after: i64 = conn
                .query_row(
                    "SELECT status FROM task_occurrences WHERE task_id = ?1 AND plan_date = '2026-12-31'",
                    [task_id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(status_after, STATUS_DONE);
        }

        {
            let conn = state.conn().unwrap();
            settings_service::set_raw(&conn, "locked", "true").unwrap();
        }
        let err = complete_reminder(&state, task_id, "2026-12-31").unwrap_err();
        assert!(matches!(err, AppError::Locked));
        {
            let conn = state.conn().unwrap();
            settings_service::set_raw(&conn, "locked", "false").unwrap();
        }

        let cancelled_id = {
            let conn = state.conn().unwrap();
            let id = insert_repeat_task(
                &conn,
                "已取消",
                RepeatRule::Daily,
                "2026-12-30",
                None,
                Some("15:00"),
                None,
                true,
            );
            conn.execute(
                "INSERT INTO task_occurrences (task_id, plan_date, due_at, status, created_at) VALUES (?1, '2026-12-30', NULL, 2, '2026-12-30T00:00:00Z')",
                [id],
            )
            .unwrap();
            id
        };
        let err = complete_reminder(&state, cancelled_id, "2026-12-30").unwrap_err();
        assert!(err.to_string().contains("已取消"));
    }

    #[test]
    fn snooze_upsert_and_validation() {
        let state = test_state();
        let task = create_normal(&state, "稍后", Some("2026-12-30"), None, None, None).unwrap();

        {
            let conn = state.conn().unwrap();
            settings_service::set_raw(&conn, "locked", "true").unwrap();
        }
        let before = Utc::now();
        snooze(&state, task.id, "2026-12-30", 10).unwrap();
        let first: String = {
            let conn = state.conn().unwrap();
            conn.query_row(
                "SELECT snooze_until FROM task_reminder_snooze WHERE task_id = ?1 AND plan_date = '2026-12-30'",
                [task.id],
                |row| row.get(0),
            )
            .unwrap()
        };
        let first_dt = overdue_service::parse_utc(&first).unwrap();
        assert!(first_dt >= before + Duration::minutes(9));
        assert!(first_dt <= Utc::now() + Duration::minutes(11));

        snooze(&state, task.id, "2026-12-30", 30).unwrap();
        {
            let conn = state.conn().unwrap();
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM task_reminder_snooze WHERE task_id = ?1",
                    [task.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1);
            let second: String = conn
                .query_row(
                    "SELECT snooze_until FROM task_reminder_snooze WHERE task_id = ?1",
                    [task.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert!(overdue_service::parse_utc(&second).unwrap() > first_dt);
        }

        assert!(snooze(&state, task.id, "2026-12-30", 0).is_err());
        assert!(snooze(&state, task.id, "2026-12-30", 1441).is_err());
        assert!(snooze(&state, task.id, "bad-date", 10).is_err());
    }

    #[test]
    fn reminder_queue_push_snapshot_remove_and_clear() {
        let queue = ReminderQueue::default();
        assert_eq!(queue.snapshot().seq, 0);
        let item = |task_id: i64| PendingReminder {
            task_id,
            plan_date: "2026-12-30".into(),
            title: format!("任务 {task_id}"),
            detail: "12 月 30 日 计划".into(),
            remind_at: "2026-12-30T01:00:00Z".into(),
            is_test: false,
        };
        let first = queue.push_batch(vec![item(1), item(2)]);
        assert_eq!(first.seq, 1);
        assert_eq!(first.items.len(), 2);
        let second = queue.push_batch(vec![item(3)]);
        assert_eq!(second.seq, 2);
        assert_eq!(second.items.len(), 1);
        let snapshot = queue.snapshot();
        assert_eq!(snapshot.seq, 2);
        assert_eq!(snapshot.items.len(), 3);

        let (removed, batch) = queue.remove(2, "2026-12-30");
        assert!(removed);
        assert_eq!(batch.items.len(), 2);
        let (removed_again, _) = queue.remove(999, "2026-12-30");
        assert!(!removed_again);

        let cleared = queue.clear();
        assert!(cleared.items.is_empty());
        assert_eq!(cleared.seq, 2);
        assert!(queue.snapshot().items.is_empty());
    }
}
