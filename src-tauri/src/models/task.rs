use rusqlite::Row;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::models::occurrence::OccurrenceDto;
use crate::models::subtask::SubtaskDraft;

pub const TASK_TYPE_NORMAL: i64 = 0;
pub const TASK_TYPE_REPEAT: i64 = 1;

pub const REPEAT_NONE: i64 = 0;
pub const REPEAT_DAILY: i64 = 1;
pub const REPEAT_WEEKLY: i64 = 2;
pub const REPEAT_MONTHLY: i64 = 3;
pub const REPEAT_YEARLY: i64 = 4;

/// 读取 tasks 表时统一使用的列清单（列名与 `task_from_row` 对应）
pub const TASK_SELECT_COLUMNS: &str = "id, title, description, task_type, repeat_type, repeat_rule, start_date, end_date, plan_time, due_at, default_due_time, is_active, last_generated_date, paused_at, created_at, updated_at, due_date, due_time, due_is_default";

/// 每年重复条目的历法类型：公历或农历
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum CalendarKind {
    Solar,
    Lunar,
}

impl Default for CalendarKind {
    fn default() -> Self {
        CalendarKind::Solar
    }
}

/// 每年重复的一条日期（公历：month 1..=12 / day 按公历月份；农历：month 1..=12 正月..十二月 / day 1..=30）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct YearlyDate {
    pub month: u32,
    pub day: u32,
    /// 历法：solar 公历（默认）/ lunar 农历
    #[serde(default)]
    pub calendar: CalendarKind,
}

/// 每月最多支持的日期条数
pub const MAX_MONTHLY_DAYS: usize = 5;
/// 每年最多支持的日期条数
pub const MAX_YEARLY_DATES: usize = 5;

/// 周期规则（与前端 RepeatRule 一一对应）
/// - weekly: weekdays 取 1=周一 … 7=周日
/// - monthly: days 为 1..=31 的日期列表（最多 5 条），当月不存在该日期时按当月最后一天执行
/// - yearly: dates 为每年日期列表（最多 5 条），每条可选择公历或农历；农历按非闰月匹配，
///   农历三十在小月（29 天）按当月最后一天执行
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum RepeatRule {
    Daily,
    Weekly { weekdays: Vec<u8> },
    Monthly { days: Vec<u8> },
    Yearly { dates: Vec<YearlyDate> },
}

impl RepeatRule {
    /// 校验规则取值范围与数量限制
    pub fn validate(&self) -> AppResult<()> {
        match self {
            RepeatRule::Daily => Ok(()),
            RepeatRule::Weekly { weekdays } => {
                if weekdays.is_empty() {
                    return Err(AppError::Validation("每周重复至少需要选择一天".into()));
                }
                if weekdays.iter().any(|d| !(1..=7).contains(d)) {
                    return Err(AppError::Validation("星期取值范围为 1（周一）到 7（周日）".into()));
                }
                Ok(())
            }
            RepeatRule::Monthly { days } => {
                if days.is_empty() {
                    return Err(AppError::Validation("每月重复至少需要选择一天".into()));
                }
                if days.len() > MAX_MONTHLY_DAYS {
                    return Err(AppError::Validation(format!(
                        "每月最多支持 {MAX_MONTHLY_DAYS} 个日期"
                    )));
                }
                if days.iter().any(|d| !(1..=31).contains(d)) {
                    return Err(AppError::Validation("每月重复日期必须在 1 到 31 之间".into()));
                }
                Ok(())
            }
            RepeatRule::Yearly { dates } => {
                if dates.is_empty() {
                    return Err(AppError::Validation("每年重复至少需要选择一条日期".into()));
                }
                if dates.len() > MAX_YEARLY_DATES {
                    return Err(AppError::Validation(format!(
                        "每年最多支持 {MAX_YEARLY_DATES} 条日期"
                    )));
                }
                for date in dates {
                    if !(1..=12).contains(&date.month) {
                        return Err(AppError::Validation("月份必须在 1 到 12 之间".into()));
                    }
                    match date.calendar {
                        CalendarKind::Solar => {
                            let max_day = max_days_for_month(date.month);
                            if date.day < 1 || date.day > max_day {
                                return Err(AppError::Validation(format!(
                                    "{} 月没有 {} 日",
                                    date.month, date.day
                                )));
                            }
                        }
                        CalendarKind::Lunar => {
                            if !(1..=30).contains(&date.day) {
                                return Err(AppError::Validation("农历日期必须在 1 到 30 之间".into()));
                            }
                        }
                    }
                }
                Ok(())
            }
        }
    }

    /// 规则对应的 repeat_type 数值
    pub fn expected_type(&self) -> i64 {
        match self {
            RepeatRule::Daily => REPEAT_DAILY,
            RepeatRule::Weekly { .. } => REPEAT_WEEKLY,
            RepeatRule::Monthly { .. } => REPEAT_MONTHLY,
            RepeatRule::Yearly { .. } => REPEAT_YEARLY,
        }
    }

    /// 规整规则：星期去重并升序；每月日期去重并升序；每年日期去重（保持录入顺序）
    pub fn normalized(self) -> Self {
        match self {
            RepeatRule::Weekly { weekdays } => {
                let mut days = weekdays;
                days.sort_unstable();
                days.dedup();
                RepeatRule::Weekly { weekdays: days }
            }
            RepeatRule::Monthly { days } => {
                let mut days = days;
                days.sort_unstable();
                days.dedup();
                RepeatRule::Monthly { days }
            }
            RepeatRule::Yearly { dates } => {
                let mut unique: Vec<YearlyDate> = Vec::new();
                for date in dates {
                    if !unique.contains(&date) {
                        unique.push(date);
                    }
                }
                RepeatRule::Yearly { dates: unique }
            }
            other => other,
        }
    }
}

/// yearly 规则中每个月允许的最大日期（公历，2 月允许 29 日）
fn max_days_for_month(month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 29,
        _ => 0,
    }
}

/// 任务主表记录：普通任务与周期任务模板共用
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub task_type: i64,
    pub repeat_type: i64,
    pub repeat_rule: Option<RepeatRule>,
    /// 普通待办：计划日期（None 表示未安排的无日期待办）；周期任务：开始日期（必填）
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub plan_time: Option<String>,
    /// 普通待办截止时间（UTC ISO 8601，由截止日期+时间计算得到）
    pub due_at: Option<String>,
    /// 普通待办截止日期（本地 YYYY-MM-DD，可选）
    pub due_date: Option<String>,
    /// 普通待办截止时间（HH:MM，可选；为空表示按当天 23:59:59）
    pub due_time: Option<String>,
    /// 截止时间是否来自"未选择时间 → 当天 23:59:59"的默认规则
    pub due_is_default: bool,
    pub default_due_time: Option<String>,
    pub is_active: bool,
    pub last_generated_date: Option<String>,
    pub paused_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl Task {
    /// 重复规则的中文描述，例如「每天」「每周一、三、五」「每月 1 日、15 日」「每年 1 月 1 日、农历正月初一」
    pub fn rule_text(&self) -> String {
        match &self.repeat_rule {
            Some(RepeatRule::Daily) => "每天".to_string(),
            Some(RepeatRule::Weekly { weekdays }) => {
                let names = ["一", "二", "三", "四", "五", "六", "日"];
                let list: Vec<&str> = weekdays
                    .iter()
                    .filter_map(|d| names.get((*d as usize).wrapping_sub(1)).copied())
                    .collect();
                if list.is_empty() {
                    "每周".to_string()
                } else {
                    format!("每周{}", list.join("、"))
                }
            }
            Some(RepeatRule::Monthly { days }) => {
                let list: Vec<String> = days.iter().map(|d| format!("{d} 日")).collect();
                format!("每月 {}", list.join("、"))
            }
            Some(RepeatRule::Yearly { dates }) => {
                let list: Vec<String> = dates
                    .iter()
                    .map(|item| match item.calendar {
                        CalendarKind::Solar => format!("{} 月 {} 日", item.month, item.day),
                        CalendarKind::Lunar => format!(
                            "农历{}{}",
                            crate::services::lunar_service::lunar_month_name(item.month),
                            crate::services::lunar_service::lunar_day_name(item.day)
                        ),
                    })
                    .collect();
                format!("每年 {}", list.join("、"))
            }
            None => "不重复".to_string(),
        }
    }
}

pub fn task_from_row(row: &Row<'_>) -> rusqlite::Result<Task> {
    let rule_json: Option<String> = row.get("repeat_rule")?;
    let repeat_rule = match rule_json {
        Some(s) if !s.trim().is_empty() => Some(serde_json::from_str::<RepeatRule>(&s).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, Box::new(e))
        })?),
        _ => None,
    };
    Ok(Task {
        id: row.get("id")?,
        title: row.get("title")?,
        description: row.get("description")?,
        task_type: row.get("task_type")?,
        repeat_type: row.get("repeat_type")?,
        repeat_rule,
        start_date: row.get("start_date")?,
        end_date: row.get("end_date")?,
        plan_time: row.get("plan_time")?,
        due_at: row.get("due_at")?,
        due_date: row.get("due_date")?,
        due_time: row.get("due_time")?,
        due_is_default: row.get::<_, i64>("due_is_default")? != 0,
        default_due_time: row.get("default_due_time")?,
        is_active: row.get::<_, i64>("is_active")? != 0,
        last_generated_date: row.get("last_generated_date")?,
        paused_at: row.get("paused_at")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

// ---------------------------------------------------------------------------
// 命令入参
// ---------------------------------------------------------------------------

/// 创建普通待办
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTaskInput {
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    /// 计划日期 YYYY-MM-DD；留空表示无日期待办（未安排）
    #[serde(default)]
    pub plan_date: Option<String>,
    #[serde(default)]
    pub plan_time: Option<String>,
    /// 截止日期 YYYY-MM-DD（可选；留空则不判断延期；设置截止日期前必须设置计划日期）
    #[serde(default)]
    pub due_date: Option<String>,
    /// 截止时间 HH:MM（可选；未选择时按截止日期当天 23:59:59 计算）
    #[serde(default)]
    pub due_time: Option<String>,
    /// 子项标题列表（一层子项，可选）
    #[serde(default)]
    pub subtasks: Vec<String>,
}

/// 创建周期任务
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRepeatTaskInput {
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    pub repeat_type: i64,
    pub repeat_rule: RepeatRule,
    pub start_date: String,
    #[serde(default)]
    pub end_date: Option<String>,
    #[serde(default)]
    pub default_due_time: Option<String>,
}

/// 修改任务（普通待办：标题/描述/计划日期/计划时间/截止时间/子项；周期任务：标题/描述/默认截止时间/结束日期）
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTaskInput {
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    /// 普通待办：计划日期 YYYY-MM-DD；None 表示无日期待办（未安排）
    #[serde(default)]
    pub plan_date: Option<String>,
    #[serde(default)]
    pub plan_time: Option<String>,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub due_time: Option<String>,
    #[serde(default)]
    pub default_due_time: Option<String>,
    #[serde(default)]
    pub end_date: Option<String>,
    /// 普通待办：子项全量列表；None 表示不修改子项（MCP 未传时保持原值），Some([]) 表示清空
    #[serde(default)]
    pub subtasks: Option<Vec<SubtaskDraft>>,
}

/// 修改周期任务规则（仅作用于未来，不改变历史记录）
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRepeatRuleInput {
    pub id: i64,
    pub repeat_type: i64,
    pub repeat_rule: RepeatRule,
}

/// `get_tasks` 筛选条件
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TaskFilter {
    /// 按状态筛选：普通待办匹配其执行记录状态；周期任务匹配今日执行记录状态
    pub status: Option<i64>,
    pub task_type: Option<i64>,
    /// 在标题与描述中模糊搜索
    pub search: Option<String>,
    /// 是否按日期筛选：Some(true) 只看无日期的普通待办；Some(false) 排除无日期待办；None 全部
    pub undated: Option<bool>,
}

/// 任务列表项：任务模板 + 规则描述 + 执行统计
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskSummary {
    pub task: Task,
    pub rule_text: String,
    pub total: i64,
    pub done: i64,
    /// 今日执行记录：周期任务为今天生成的记录；普通待办为其唯一的执行记录
    pub today_occurrence: Option<OccurrenceDto>,
    /// 普通待办的执行记录（周期任务为 null）
    pub normal_occurrence: Option<OccurrenceDto>,
}
