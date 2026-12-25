use rusqlite::Row;
use serde::{Deserialize, Serialize};

/// 清单类型：0 问题清单，1 需求清单
pub const WORK_ITEM_KIND_ISSUE: i64 = 0;
pub const WORK_ITEM_KIND_REQUIREMENT: i64 = 1;

/// 优先级：0 低，1 中，2 高，3 紧急
pub const PRIORITY_LOW: i64 = 0;
pub const PRIORITY_MEDIUM: i64 = 1;
pub const PRIORITY_HIGH: i64 = 2;
pub const PRIORITY_URGENT: i64 = 3;

/// 状态取值（含义随 kind 不同）：
/// - 问题：0 待处理、1 处理中、2 已解决、3 已关闭
/// - 需求：0 待评估、1 已排期、2 开发中、3 已完成、4 已搁置
pub const ISSUE_STATUS_RESOLVED: i64 = 2;
pub const ISSUE_STATUS_CLOSED: i64 = 3;
pub const REQUIREMENT_STATUS_DONE: i64 = 3;
pub const REQUIREMENT_STATUS_SHELVED: i64 = 4;

/// 读取 work_items 表时统一使用的列清单（列名与 `work_item_from_row` 对应）
pub const WORK_ITEM_SELECT_COLUMNS: &str = "id, workspace_id, kind, title, description, status, priority, created_by, assignee_id, closed_at, created_at, updated_at";

/// 清单条目：问题清单（kind = 0）与需求清单（kind = 1）共用一张表与一套服务。
///
/// 团队协作预留字段（单人模式下由后端自动填入内置的个人空间/本地成员）：
/// - `workspace_id`：所属空间，所有查询均按当前空间隔离；
/// - `created_by` / `assignee_id`：创建人与负责人（`workspace_members.id`），后续可做分配与筛选。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkItem {
    pub id: i64,
    pub workspace_id: i64,
    pub kind: i64,
    pub title: String,
    pub description: String,
    pub status: i64,
    pub priority: i64,
    pub created_by: i64,
    pub assignee_id: Option<i64>,
    /// 进入终态（已解决/已关闭/已完成/已搁置）的时间（UTC ISO 8601）；重新打开时清空
    pub closed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

pub fn work_item_from_row(row: &Row<'_>) -> rusqlite::Result<WorkItem> {
    Ok(WorkItem {
        id: row.get("id")?,
        workspace_id: row.get("workspace_id")?,
        kind: row.get("kind")?,
        title: row.get("title")?,
        description: row.get("description")?,
        status: row.get("status")?,
        priority: row.get("priority")?,
        created_by: row.get("created_by")?,
        assignee_id: row.get("assignee_id")?,
        closed_at: row.get("closed_at")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

/// 新建清单条目
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWorkItemInput {
    /// 0 问题，1 需求
    pub kind: i64,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    /// 优先级 0..=3；留空默认 1（中）
    #[serde(default)]
    pub priority: Option<i64>,
    /// 状态；留空默认 0（待处理 / 待评估）
    #[serde(default)]
    pub status: Option<i64>,
}

/// 修改清单条目（未提供的字段保持原值；kind 不可修改）
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateWorkItemInput {
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub priority: Option<i64>,
    #[serde(default)]
    pub status: Option<i64>,
}

/// `list_work_items` 筛选条件
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WorkItemFilter {
    /// 清单类型：0 问题，1 需求；不填返回全部
    pub kind: Option<i64>,
    pub status: Option<i64>,
    pub priority: Option<i64>,
    /// 在标题与描述中模糊搜索
    pub search: Option<String>,
}
