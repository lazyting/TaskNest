use chrono::{DateTime, SecondsFormat, Utc};

use crate::models::occurrence::{OverdueState, STATUS_CANCELLED, STATUS_DONE};

/// 解析数据库中的 ISO 8601 时间字符串为 UTC 时间
pub fn parse_utc(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

/// 当前时间的 UTC ISO 8601 字符串（例如 2026-12-16T08:00:00Z）
pub fn now_utc_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// 判断规则（PRD 5.2）：
///   实际完成时间早于截止时间 → 提前完成 (delay < 0)
///   实际完成时间等于截止时间 → 按时完成 (delay = 0)
///   实际完成时间晚于截止时间 → 延期完成 (delay > 0)
///   未完成且当前时间晚于截止时间 → 逾期待办 (delay = 已逾期时长)
///   没有设置截止时间 → 不判断延期
///   已取消 → cancelled
pub fn evaluate(
    status: i64,
    due_at: Option<&str>,
    completed_at: Option<&str>,
    now: DateTime<Utc>,
) -> (OverdueState, i64) {
    if status == STATUS_CANCELLED {
        return (OverdueState::Cancelled, 0);
    }
    let Some(due) = due_at.and_then(parse_utc) else {
        return (OverdueState::NoDue, 0);
    };

    if status == STATUS_DONE {
        let Some(done) = completed_at.and_then(parse_utc) else {
            return (OverdueState::NoDue, 0);
        };
        let diff = (done - due).num_seconds();
        if diff < 0 {
            (OverdueState::Early, diff)
        } else if diff == 0 {
            (OverdueState::OnTime, 0)
        } else {
            (OverdueState::Late, diff)
        }
    } else {
        // 待办状态：超过截止时间即为逾期，否则仍为正常待办
        let diff = (now - due).num_seconds();
        if diff > 0 {
            (OverdueState::Overdue, diff)
        } else {
            (OverdueState::Pending, 0)
        }
    }
}
