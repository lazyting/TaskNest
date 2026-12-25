use serde::{Deserialize, Serialize};

/// 子项最多数量（单个待办）
pub const MAX_SUBTASKS: usize = 50;
/// 子项标题最大字符数
pub const MAX_SUBTASK_TITLE_CHARS: usize = 200;

/// 待办子项（一层子项清单，挂在执行记录上）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subtask {
    pub id: i64,
    pub occurrence_id: i64,
    pub task_id: i64,
    pub title: String,
    pub is_done: bool,
    /// 勾选完成时间（UTC ISO 8601）；取消勾选时清空
    pub done_at: Option<String>,
    pub sort_order: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// 编辑任务时提交的子项：`id` 为空表示新增，已有 `id` 保留其完成状态并更新标题与顺序；
/// 列表中缺失的已有子项会被删除。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtaskDraft {
    #[serde(default)]
    pub id: Option<i64>,
    pub title: String,
}

/// `update_subtask` 入参：标题与完成状态至少提供一项
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSubtaskInput {
    pub id: i64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub is_done: Option<bool>,
}

/// `update_subtask` 返回：子项更新结果及父任务状态变化（用于界面提示与事件广播）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtaskUpdateResult {
    pub subtask: Subtask,
    pub task_id: i64,
    pub occurrence_id: i64,
    /// 父执行记录当前状态：0 待办，1 已完成，2 已取消
    pub parent_status: i64,
    /// 是否因"子项全部勾选"自动完成了父任务
    pub completed_parent: bool,
    /// 是否因"取消勾选子项"把已完成的父任务重新打开
    pub reopened_parent: bool,
}
