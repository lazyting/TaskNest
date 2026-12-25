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
