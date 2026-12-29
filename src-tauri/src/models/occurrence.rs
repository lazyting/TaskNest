use serde::{Deserialize, Serialize};

use crate::models::subtask::Subtask;
use crate::models::task::{ReminderRule, RepeatRule};

pub const STATUS_TODO: i64 = 0;
pub const STATUS_DONE: i64 = 1;
pub const STATUS_CANCELLED: i64 = 2;

/// 延期/提前/逾期状态（由 `overdue_service` 根据截止时间、实际完成时间与当前时间计算）
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OverdueState {
    /// 未设置截止时间，不判断延期
    NoDue,
    /// 未完成且未到截止时间
    Pending,
    /// 提前完成
    Early,
    /// 按时完成
    OnTime,
    /// 延期完成
    Late,
    /// 未完成且已超过截止时间
    Overdue,
    /// 已取消
    Cancelled,
}

/// 执行记录 DTO（包含关联任务信息与后端计算的延期结果）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OccurrenceDto {
    pub id: i64,
    pub task_id: i64,
    pub title: String,
    pub description: String,
    pub task_type: i64,
    pub repeat_type: i64,
    pub repeat_rule: Option<RepeatRule>,
    /// 提醒规则（None 表示不提醒；前端任务卡片用于显示提醒标记）
    pub reminder: Option<ReminderRule>,
    /// 计划日期（None 表示无日期待办 / 未安排）
    pub plan_date: Option<String>,
    pub plan_time: Option<String>,
    pub due_at: Option<String>,
    /// 截止时间是否来自"按当天结束时间（23:59）"的默认规则
    pub due_is_default: bool,
    pub status: i64,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub overdue_state: OverdueState,
    /// 与截止时间的差值秒数：延期/逾期为正，提前完成为负
    pub delay_seconds: i64,
    /// 子项列表（一层子项，按 sort_order 排序；周期任务记录为空）
    pub subtasks: Vec<Subtask>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressDto {
    /// 今日有效任务数（不含已取消）
    pub total: i64,
    pub done: i64,
    pub cancelled: i64,
    pub rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodayTasksDto {
    pub date: String,
    pub today: Vec<OccurrenceDto>,
    pub overdue: Vec<OccurrenceDto>,
    pub progress: ProgressDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaySummary {
    pub date: String,
    pub total: i64,
    pub done: i64,
    pub pending: i64,
    pub cancelled: i64,
    /// 日历格显示的农历文本：初一显示月名（正月/闰四月），其余显示日名（初二…三十）
    pub lunar_text: String,
    /// 完整农历日期，例如「正月初一」
    pub lunar_full: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepeatStatistics {
    pub task_id: i64,
    pub total: i64,
    pub done: i64,
    pub pending: i64,
    pub cancelled: i64,
    pub early: i64,
    pub on_time: i64,
    pub late: i64,
    pub overdue: i64,
    /// 完成率 = 已完成 / (总记录数 - 已取消)
    pub completion_rate: f64,
    /// 当前连续完成次数（从最近一条非取消记录往前数）
    pub current_streak: i64,
    pub longest_streak: i64,
    /// 按时完成率 = (按时 + 提前) / 已完成
    pub on_time_rate: f64,
}

/// `get_task_history` 筛选条件
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HistoryFilter {
    pub task_id: Option<i64>,
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub status: Option<i64>,
}
