import type { ReminderRule } from '@/types/task'

/** 清单类型：0 问题跟进（内部沿用 issue），1 想法清单（内部沿用 requirement） */
export const WORK_ITEM_KIND_ISSUE = 0
export const WORK_ITEM_KIND_REQUIREMENT = 1

export type WorkItemKind = 0 | 1

/** 优先级：0 低，1 中，2 高，3 紧急 */
export const PRIORITY_LOW = 0
export const PRIORITY_MEDIUM = 1
export const PRIORITY_HIGH = 2
export const PRIORITY_URGENT = 3

/**
 * 清单条目（问题跟进与想法清单共用）
 * - 状态取值随 kind 不同：
 *   问题跟进：0 待处理、1 处理中、2 已解决、3 已关闭
 *   想法清单：0 考虑中、1 计划做、2 进行中、3 完成了、4 先放着
 * - workspaceId / createdBy / assigneeId 为团队协作预留字段：
 *   单人模式下 workspaceId 固定为内置个人空间，createdBy / assigneeId 为本地成员，
 *   后续接入团队后可用于空间隔离、负责人分配与筛选
 */
export interface WorkItem {
  id: number
  workspaceId: number
  kind: number
  title: string
  description: string
  status: number
  priority: number
  createdBy: number
  assigneeId: number | null
  /** 进入终态（已解决/已关闭/完成了/先放着）的时间（UTC ISO 8601）；重新打开时清空 */
  closedAt: string | null
  createdAt: string
  updatedAt: string
  /** 由本条目转出的待办（按待办 id 升序；一条条目可转多条待办） */
  linkedTasks: LinkedTaskSummary[]
}

/** 清单条目关联的待办摘要 */
export interface LinkedTaskSummary {
  id: number
  title: string
  /** 执行记录状态：0 待办，1 已完成，2 已取消 */
  status: number
  /** 计划日期 YYYY-MM-DD；null 表示无日期待办 / 未安排 */
  planDate: string | null
}

/** 清单条目转待办的预填草稿：标题 / 描述沿用条目，子项由描述中的列表行解析 */
export interface WorkItemTaskDraft {
  workItemId: number
  title: string
  description: string
  subtasks: string[]
}

/**
 * 清单条目转待办：未提供的字段使用默认值
 * - title / description 省略时沿用条目原值
 * - subtasks 省略时解析描述中以 `- `、`* `、`• ` 开头的行；传入数组（可为空）则完全以传入为准
 */
export interface ConvertWorkItemInput {
  workItemId: number
  title?: string | null
  description?: string | null
  planDate?: string | null
  planTime?: string | null
  dueDate?: string | null
  dueTime?: string | null
  reminder?: ReminderRule | null
  subtasks?: string[] | null
}

export interface WorkItemFilter {
  kind?: number | null
  status?: number | null
  priority?: number | null
  search?: string | null
}

export interface CreateWorkItemInput {
  kind: number
  title: string
  description?: string | null
  priority?: number | null
  status?: number | null
}

export interface UpdateWorkItemInput {
  id: number
  title: string
  description?: string | null
  priority?: number | null
  status?: number | null
}
