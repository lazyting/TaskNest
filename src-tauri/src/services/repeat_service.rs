use chrono::{
    Datelike, Duration as ChronoDuration, Local, LocalResult, NaiveDate, NaiveTime, SecondsFormat,
    TimeZone, Utc,
};
use rusqlite::Connection;

use crate::error::{AppError, AppResult};
use crate::models::occurrence::{OverdueState, RepeatStatistics, STATUS_CANCELLED, STATUS_DONE};
use crate::models::task::{
    CalendarKind, CreateRepeatTaskInput, RepeatRule, Task, UpdateRepeatRuleInput, YearlyDate,
    REPEAT_DAILY, REPEAT_YEARLY,
};
use crate::services::{lunar_service, overdue_service, settings_service, task_service};
use crate::AppState;

// ---------------------------------------------------------------------------
// 日期与时间工具
// ---------------------------------------------------------------------------

/// 当前本地日期
pub fn today_local() -> NaiveDate {
    Local::now().date_naive()
}

pub fn parse_date(s: &str) -> AppResult<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::Validation(format!("日期格式无效：{s}，应为 YYYY-MM-DD")))
}

pub fn format_date(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

/// 解析 HH:MM（兼容 HH:MM:SS）格式的时间
pub fn parse_time(s: &str) -> AppResult<NaiveTime> {
    let trimmed = s.trim();
    NaiveTime::parse_from_str(trimmed, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(trimmed, "%H:%M:%S"))
        .map_err(|_| AppError::Validation(format!("时间格式无效：{s}，应为 HH:MM")))
}

pub fn next_day(date: NaiveDate) -> NaiveDate {
    date.succ_opt().unwrap_or(date)
}

pub fn prev_day(date: NaiveDate) -> NaiveDate {
    date.pred_opt().unwrap_or(date)
}

/// 指定年月的天数
pub fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year, next_month, 1)
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(30)
}

/// 本地日期时间 → UTC ISO 8601 字符串（如 2026-12-16T14:00:00Z），数据库统一保存 UTC 时间
pub fn local_to_utc_iso(date: NaiveDate, time: NaiveTime) -> String {
    let naive = date.and_time(time);
    let offset_datetime = match Local.from_local_datetime(&naive) {
        LocalResult::Single(dt) => dt,
        LocalResult::Ambiguous(dt, _) => dt,
        LocalResult::None => {
            // 夏令时跳过的时刻：顺延一小时，保证始终得到有效时间
            let shifted = naive + ChronoDuration::hours(1);
            match Local.from_local_datetime(&shifted) {
                LocalResult::Single(dt) => dt,
                LocalResult::Ambiguous(dt, _) => dt,
                LocalResult::None => Local.from_utc_datetime(&naive),
            }
        }
    };
    offset_datetime
        .with_timezone(&Utc)
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// 计算某次执行记录的截止时间（UTC ISO 字符串）：
/// - 设置了默认截止时间 HH:MM → 计划日期当天的该时刻
/// - 未设置 → 计划日期当天结束时间 23:59:59（界面标记为「默认截止」）
pub fn occurrence_due_at(default_due_time: Option<&str>, plan_date: NaiveDate) -> AppResult<String> {
    let time = match default_due_time.map(str::trim).filter(|s| !s.is_empty()) {
        Some(t) => parse_time(t)?,
        None => NaiveTime::from_hms_opt(23, 59, 59).ok_or_else(|| AppError::System("时间构造失败".into()))?,
    };
    Ok(local_to_utc_iso(plan_date, time))
}

// ---------------------------------------------------------------------------
// 周期规则匹配（PRD 4.2）
// ---------------------------------------------------------------------------

pub fn rule_matches(rule: &RepeatRule, date: NaiveDate) -> bool {
    match rule {
        RepeatRule::Daily => true,
        RepeatRule::Weekly { weekdays } => {
            let weekday = date.weekday().number_from_monday() as u8;
            weekdays.contains(&weekday)
        }
        RepeatRule::Monthly { days } => {
            // 当月不存在指定日期（29/30/31 日）时，按当月最后一天执行
            let max_day = days_in_month(date.year(), date.month());
            days.iter().any(|day| date.day() == (*day as u32).min(max_day))
        }
        RepeatRule::Yearly { dates } => dates.iter().any(|item| yearly_date_matches(item, date)),
    }
}

/// 判断某一天是否匹配"每年"中的一条日期（公历或农历）
fn yearly_date_matches(item: &YearlyDate, date: NaiveDate) -> bool {
    match item.calendar {
        CalendarKind::Solar => {
            if date.month() != item.month {
                return false;
            }
            // 例如 2 月 29 日在非闰年按 2 月 28 日执行
            let max_day = days_in_month(date.year(), date.month());
            date.day() == item.day.min(max_day)
        }
        CalendarKind::Lunar => {
            let Some(lunar) = lunar_service::to_lunar(date.year(), date.month(), date.day()) else {
                return false;
            };
            // 农历按非闰月匹配（闰月不重复执行，保持每年一次）
            if lunar.is_leap_month || u32::from(lunar.month) != item.month {
                return false;
            }
            // 例如农历三十在小月（29 天）时按当月最后一天执行
            let max_day = lunar_service::month_days(lunar.year, lunar.month, false).unwrap_or(30) as u32;
            u32::from(lunar.day) == item.day.min(max_day)
        }
    }
}

// ---------------------------------------------------------------------------
// 执行记录生成与漏期补齐（PRD 4.4 / 4.5）
// ---------------------------------------------------------------------------

/// 为单个周期任务补齐执行记录，直到 `today`（不超过 end_date）。
/// 依据 `last_generated_date` 增量生成，通过 `(task_id, plan_date)` 唯一约束防止重复，
/// 返回本次新插入的记录数。
pub fn generate_for_task(conn: &Connection, task: &Task, today: NaiveDate) -> AppResult<i64> {
    if task.task_type != crate::models::task::TASK_TYPE_REPEAT {
        return Ok(0);
    }
    if !task.is_active {
        // 暂停期间不生成任何记录
        return Ok(0);
    }
    let Some(rule) = task.repeat_rule.clone() else {
        return Ok(0);
    };
    if task.repeat_type == crate::models::task::REPEAT_NONE {
        return Ok(0);
    }

    let start_raw = task
        .start_date
        .as_deref()
        .ok_or_else(|| AppError::Validation("周期任务缺少开始日期".into()))?;
    let start = parse_date(start_raw)?;
    let cursor = match task
        .last_generated_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(d) => next_day(parse_date(d)?),
        None => start,
    };
    let cursor = if cursor < start { start } else { cursor };

    let mut end = today;
    if let Some(end_str) = task.end_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let task_end = parse_date(end_str)?;
        if task_end < end {
            end = task_end;
        }
    }
    if end < cursor {
        // 还没有需要生成的日期（例如尚未到开始日期，或已超过结束日期）
        return Ok(0);
    }

    let now = overdue_service::now_utc_iso();
    let mut inserted: i64 = 0;
    let mut day = cursor;
    {
        let mut stmt = conn.prepare_cached(
            "INSERT OR IGNORE INTO task_occurrences (task_id, plan_date, due_at, status, created_at) VALUES (?1, ?2, ?3, 0, ?4)",
        )?;
        while day <= end {
            if rule_matches(&rule, day) {
                let due_at = occurrence_due_at(task.default_due_time.as_deref(), day)?;
                inserted += stmt.execute(rusqlite::params![task.id, format_date(day), due_at, now])? as i64;
            }
            day = next_day(day);
        }
    }

    conn.execute(
        "UPDATE tasks SET last_generated_date = ?1 WHERE id = ?2",
        rusqlite::params![format_date(end), task.id],
    )?;
    Ok(inserted)
}

/// 公共入口：为指定任务或全部启用的周期任务补齐执行记录，返回新增记录数
pub fn generate_occurrences(state: &AppState, task_id: Option<i64>) -> AppResult<i64> {
    let conn = state.conn()?;
    let today = today_local();
    let tasks = match task_id {
        Some(id) => vec![task_service::get_task_by_id(&conn, id)?],
        None => task_service::list_active_repeat_tasks(&conn)?,
    };
    let mut total = 0;
    for task in &tasks {
        total += generate_for_task(&conn, task, today)?;
    }
    Ok(total)
}

// ---------------------------------------------------------------------------
// 周期任务管理
// ---------------------------------------------------------------------------

/// 创建周期任务模板并补齐从开始日期到今天（含今天）的执行记录
pub fn create_repeat_task(state: &AppState, input: CreateRepeatTaskInput) -> AppResult<Task> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;

    let title = task_service::normalize_title(&input.title)?;
    let description = input.description.unwrap_or_default().trim().to_string();

    if !(REPEAT_DAILY..=REPEAT_YEARLY).contains(&input.repeat_type) {
        return Err(AppError::Validation("周期任务的重复类型无效".into()));
    }
    input.repeat_rule.validate()?;
    if input.repeat_rule.expected_type() != input.repeat_type {
        return Err(AppError::Validation("重复规则与重复类型不匹配".into()));
    }
    let rule = input.repeat_rule.normalized();
    let rule_json = serde_json::to_string(&rule)?;

    let start = parse_date(&input.start_date)?;
    let start_date = format_date(start);
    let end_date = match task_service::normalize_optional(input.end_date) {
        Some(e) => {
            let parsed = parse_date(&e)?;
            if parsed < start {
                return Err(AppError::Validation("结束日期不能早于开始日期".into()));
            }
            Some(format_date(parsed))
        }
        None => None,
    };
    let default_due_time = match task_service::normalize_optional(input.default_due_time) {
        Some(t) => Some(parse_time(&t)?.format("%H:%M").to_string()),
        None => None,
    };
    let reminder =
        task_service::normalize_repeat_reminder(input.reminder, default_due_time.as_deref())?;

    let now = overdue_service::now_utc_iso();
    conn.execute(
        "INSERT INTO tasks (title, description, task_type, repeat_type, repeat_rule, start_date, end_date, default_due_time, reminder, is_active, created_at, updated_at) VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9, ?9)",
        rusqlite::params![title, description, input.repeat_type, rule_json, start_date, end_date, default_due_time, reminder, now],
    )?;
    let id = conn.last_insert_rowid();
    let created = task_service::get_task_by_id(&conn, id)?;

    // 从开始日期补齐到今天
    generate_for_task(&conn, &created, today_local())?;
    task_service::get_task_by_id(&conn, id)
}

/// 修改重复规则：不修改 last_generated_date，已生成的执行记录保持不变，
/// 新规则仅作用于未来尚未生成的日期。
pub fn update_repeat_rule(state: &AppState, input: UpdateRepeatRuleInput) -> AppResult<Task> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;

    if !(REPEAT_DAILY..=REPEAT_YEARLY).contains(&input.repeat_type) {
        return Err(AppError::Validation("重复类型无效".into()));
    }
    input.repeat_rule.validate()?;
    if input.repeat_rule.expected_type() != input.repeat_type {
        return Err(AppError::Validation("重复规则与重复类型不匹配".into()));
    }

    let existing = task_service::get_task_by_id(&conn, input.id)?;
    if existing.task_type != crate::models::task::TASK_TYPE_REPEAT {
        return Err(AppError::Validation("只有周期任务可以修改重复规则".into()));
    }

    let rule = input.repeat_rule.normalized();
    let rule_json = serde_json::to_string(&rule)?;
    let now = overdue_service::now_utc_iso();
    conn.execute(
        "UPDATE tasks SET repeat_type = ?1, repeat_rule = ?2, updated_at = ?3 WHERE id = ?4",
        rusqlite::params![input.repeat_type, rule_json, now, input.id],
    )?;

    // 若今天尚未生成记录则按新规则补齐今天；已生成的历史记录不受影响
    let updated = task_service::get_task_by_id(&conn, input.id)?;
    generate_for_task(&conn, &updated, today_local())?;
    task_service::get_task_by_id(&conn, input.id)
}

/// 暂停周期任务：先补齐今天及之前应生成的记录，再停止生成未来记录；不删除历史记录
pub fn pause_task(state: &AppState, id: i64) -> AppResult<Task> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;

    let task = task_service::get_task_by_id(&conn, id)?;
    if task.task_type != crate::models::task::TASK_TYPE_REPEAT {
        return Err(AppError::Validation("只有周期任务可以暂停".into()));
    }
    if !task.is_active {
        return Ok(task);
    }

    let today = today_local();
    // 暂停只影响未来：先把今天（含）之前符合规则的记录补齐
    generate_for_task(&conn, &task, today)?;

    let now = overdue_service::now_utc_iso();
    conn.execute(
        "UPDATE tasks SET is_active = 0, paused_at = ?1, updated_at = ?1 WHERE id = ?2",
        rusqlite::params![now, id],
    )?;
    task_service::get_task_by_id(&conn, id)
}

/// 恢复周期任务：暂停期间的日期不补生成，从恢复当天开始重新生成
pub fn resume_task(state: &AppState, id: i64) -> AppResult<Task> {
    let conn = state.conn()?;
    settings_service::ensure_unlocked(&conn)?;

    let task = task_service::get_task_by_id(&conn, id)?;
    if task.task_type != crate::models::task::TASK_TYPE_REPEAT {
        return Err(AppError::Validation("只有周期任务可以恢复".into()));
    }
    if task.is_active {
        return Ok(task);
    }

    let today = today_local();
    let yesterday = prev_day(today);
    // 让下一次补齐从"今天"开始：把游标推进到昨天（但不超过已有的最后生成日期）
    let new_last_generated = match task
        .last_generated_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| parse_date(s).ok())
    {
        Some(last) if last > yesterday => last,
        _ => yesterday,
    };

    let now = overdue_service::now_utc_iso();
    conn.execute(
        "UPDATE tasks SET is_active = 1, paused_at = NULL, last_generated_date = ?1, updated_at = ?2 WHERE id = ?3",
        rusqlite::params![format_date(new_last_generated), now, id],
    )?;

    // 立即生成恢复当天的记录（若符合规则）
    let resumed = task_service::get_task_by_id(&conn, id)?;
    generate_for_task(&conn, &resumed, today)?;
    task_service::get_task_by_id(&conn, id)
}

// ---------------------------------------------------------------------------
// 周期任务统计
// ---------------------------------------------------------------------------

pub fn get_repeat_statistics(state: &AppState, task_id: i64) -> AppResult<RepeatStatistics> {
    let conn = state.conn()?;
    let task = task_service::get_task_by_id(&conn, task_id)?;

    // 查询统计前先补齐，保证统计包含今天应有的记录
    if task.task_type == crate::models::task::TASK_TYPE_REPEAT && task.is_active {
        generate_for_task(&conn, &task, today_local())?;
    }

    let now = Utc::now();
    let mut stmt = conn.prepare(
        "SELECT status, due_at, completed_at FROM task_occurrences WHERE task_id = ?1 ORDER BY plan_date ASC, id ASC",
    )?;
    let mut rows = stmt.query([task_id])?;

    let mut stats = RepeatStatistics {
        task_id,
        total: 0,
        done: 0,
        pending: 0,
        cancelled: 0,
        early: 0,
        on_time: 0,
        late: 0,
        overdue: 0,
        completion_rate: 0.0,
        current_streak: 0,
        longest_streak: 0,
        on_time_rate: 0.0,
    };

    let mut run: i64 = 0;
    let mut effective_statuses: Vec<i64> = Vec::new();

    while let Some(row) = rows.next()? {
        let status: i64 = row.get(0)?;
        let due_at: Option<String> = row.get(1)?;
        let completed_at: Option<String> = row.get(2)?;

        stats.total += 1;
        match status {
            STATUS_DONE => stats.done += 1,
            STATUS_CANCELLED => stats.cancelled += 1,
            _ => stats.pending += 1,
        }

        let (kind, _) = overdue_service::evaluate(status, due_at.as_deref(), completed_at.as_deref(), now);
        match kind {
            OverdueState::Early => stats.early += 1,
            OverdueState::OnTime => stats.on_time += 1,
            OverdueState::Late => stats.late += 1,
            OverdueState::Overdue => stats.overdue += 1,
            _ => {}
        }

        // 连续完成统计忽略已取消的记录
        if status != STATUS_CANCELLED {
            effective_statuses.push(status);
            if status == STATUS_DONE {
                run += 1;
                if run > stats.longest_streak {
                    stats.longest_streak = run;
                }
            } else {
                run = 0;
            }
        }
    }

    for status in effective_statuses.iter().rev() {
        if *status == STATUS_DONE {
            stats.current_streak += 1;
        } else {
            break;
        }
    }

    let effective_total = stats.total - stats.cancelled;
    stats.completion_rate = if effective_total > 0 {
        stats.done as f64 / effective_total as f64
    } else {
        0.0
    };
    stats.on_time_rate = if stats.done > 0 {
        (stats.on_time + stats.early) as f64 / stats.done as f64
    } else {
        0.0
    };

    Ok(stats)
}
