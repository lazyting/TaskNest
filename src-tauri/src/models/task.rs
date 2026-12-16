use rusqlite::Row;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::models::occurrence::OccurrenceDto;

pub const TASK_TYPE_NORMAL: i64 = 0;
pub const TASK_TYPE_REPEAT: i64 = 1;

pub const REPEAT_NONE: i64 = 0;
pub const REPEAT_DAILY: i64 = 1;
pub const REPEAT_WEEKLY: i64 = 2;
pub const REPEAT_MONTHLY: i64 = 3;
pub const REPEAT_YEARLY: i64 = 4;

/// 读取 tasks 表时统一使用的列清单（列名与 `task_from_row` 对应）
pub const TASK_SELECT_COLUMNS: &str = "id, title, description, task_type, repeat_type, repeat_rule, start_date, end_date, plan_time, due_at, default_due_time, is_active, last_generated_date, paused_at, created_at, updated_at, due_date, due_time, due_is_default";

/// 周期规则（与设计文档 11.5 的 JSON 示例一一对应）
/// - weekly: weekdays 取 1=周一 … 7=周日
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum RepeatRule {
    Daily,
    Weekly { weekdays: Vec<u8> },
    Monthly { day: u8 },
    Yearly { month: u32, day: u32 },
}

impl RepeatRule {
    /// 校验规则取值范围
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
            RepeatRule::Monthly { day } => {
                if !(1..=31).contains(day) {
                    return Err(AppError::Validation("每月重复日期必须在 1 到 31 之间".into()));
                }
                Ok(())
            }
            RepeatRule::Yearly { month, day } => {
                if !(1..=12).contains(month) {
                    return Err(AppError::Validation("月份必须在 1 到 12 之间".into()));
                }
                let max_day = max_days_for_month(*month);
                if *day < 1 || *day > max_day {
                    return Err(AppError::Validation(format!("{month} 月没有 {day} 日")));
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

    /// 规整规则：星期去重并升序排列
    pub fn normalized(self) -> Self {
        match self {
            RepeatRule::Weekly { weekdays } => {
                let mut days = weekdays;
                days.sort_unstable();
                days.dedup();
                RepeatRule::Weekly { weekdays: days }
            }
            other => other,
        }
    }
}

///  yearly 规则中每个月允许的最大日期（2 月允许 29 日）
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
    pub start_date: String,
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
    /// 重复规则的中文描述，例如「每天」「每周一、三、五」「每月 15 日」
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
            Some(RepeatRule::Monthly { day }) => format!("每月 {day} 日"),
            Some(RepeatRule::Yearly { month, day }) => format!("每年 {month} 月 {day} 日"),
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
    pub plan_date: String,
    #[serde(default)]
    pub plan_time: Option<String>,
    /// 截止日期 YYYY-MM-DD（可选；留空则不判断延期）
    #[serde(default)]
    pub due_date: Option<String>,
    /// 截止时间 HH:MM（可选；未选择时按截止日期当天 23:59:59 计算）
    #[serde(default)]
    pub due_time: Option<String>,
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

/// 修改任务（普通待办：标题/描述/计划日期/计划时间/截止时间；周期任务：标题/描述/默认截止时间/结束日期）
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTaskInput {
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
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
