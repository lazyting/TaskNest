import {
  PRIORITY_HIGH,
  PRIORITY_LOW,
  PRIORITY_MEDIUM,
  PRIORITY_URGENT,
  WORK_ITEM_KIND_ISSUE,
  WORK_ITEM_KIND_REQUIREMENT,
} from '@/types/workItem'

export type TagTone = 'muted' | 'accent' | 'success' | 'warning' | 'danger'

export interface WorkItemStatusOption {
  value: number
  label: string
  tone: TagTone
}

export interface WorkItemPriorityOption {
  value: number
  label: string
  tone: TagTone
}

/** 问题跟进状态（与后端 work_item_service::validate_status / is_closed_status 对应） */
const ISSUE_STATUSES: WorkItemStatusOption[] = [
  { value: 0, label: '待处理', tone: 'warning' },
  { value: 1, label: '处理中', tone: 'accent' },
  { value: 2, label: '已解决', tone: 'success' },
  { value: 3, label: '已关闭', tone: 'muted' },
]

/** 想法清单状态（去术语化：考虑中 / 计划做 / 进行中 / 完成了 / 先放着） */
const REQUIREMENT_STATUSES: WorkItemStatusOption[] = [
  { value: 0, label: '考虑中', tone: 'warning' },
  { value: 1, label: '计划做', tone: 'accent' },
  { value: 2, label: '进行中', tone: 'accent' },
  { value: 3, label: '完成了', tone: 'success' },
  { value: 4, label: '先放着', tone: 'muted' },
]

export const PRIORITY_OPTIONS: WorkItemPriorityOption[] = [
  { value: PRIORITY_LOW, label: '低', tone: 'muted' },
  { value: PRIORITY_MEDIUM, label: '中', tone: 'accent' },
  { value: PRIORITY_HIGH, label: '高', tone: 'warning' },
  { value: PRIORITY_URGENT, label: '紧急', tone: 'danger' },
]

export interface WorkItemKindMeta {
  /** 导航/页面名称 */
  label: string
  /** 单条记录称谓：问题 / 想法 */
  itemName: string
  icon: string
  subtitle: string
  createLabel: string
  editLabel: string
  emptyText: string
  titlePlaceholder: string
  descPlaceholder: string
}

export const WORK_ITEM_KIND_META: Record<number, WorkItemKindMeta> = {
  [WORK_ITEM_KIND_ISSUE]: {
    label: '问题跟进',
    itemName: '问题',
    icon: 'bug',
    subtitle: '记下生活和工作里需要跟进解决的问题，从待处理到解决一目了然',
    createLabel: '新建问题',
    editLabel: '编辑问题',
    emptyText: '还没有需要跟进的问题，点击右上角「新建问题」记下第一个吧',
    titlePlaceholder: '例如：水龙头漏水 / 快递破损要理赔',
    descPlaceholder: '补充具体情况、进展或要找谁处理（可选）',
  },
  [WORK_ITEM_KIND_REQUIREMENT]: {
    label: '想法清单',
    itemName: '想法',
    icon: 'bulb',
    subtitle: '先收集想做的事、想买的东西，之后再决定做不做',
    createLabel: '新建想法',
    editLabel: '编辑想法',
    emptyText: '还没有想法，点击右上角「新建想法」记下第一个念头吧',
    titlePlaceholder: '例如：想换个新键盘 / 周末想去爬山',
    descPlaceholder: '补充为什么想做、大致想怎么做（可选）',
  },
}

export function kindMeta(kind: number): WorkItemKindMeta {
  return WORK_ITEM_KIND_META[kind] ?? WORK_ITEM_KIND_META[WORK_ITEM_KIND_ISSUE]
}

export function statusOptions(kind: number): WorkItemStatusOption[] {
  return kind === WORK_ITEM_KIND_REQUIREMENT ? REQUIREMENT_STATUSES : ISSUE_STATUSES
}

export function statusLabel(kind: number, status: number): string {
  return statusOptions(kind).find((s) => s.value === status)?.label ?? '未知状态'
}

export function statusTone(kind: number, status: number): TagTone {
  return statusOptions(kind).find((s) => s.value === status)?.tone ?? 'muted'
}

export function priorityOption(priority: number): WorkItemPriorityOption {
  return PRIORITY_OPTIONS.find((p) => p.value === priority) ?? PRIORITY_OPTIONS[1]
}

export function priorityLabel(priority: number): string {
  return priorityOption(priority).label
}

export function priorityTone(priority: number): TagTone {
  return priorityOption(priority).tone
}

/** 是否处于终态：问题「已解决/已关闭」，想法「完成了/先放着」 */
export function isClosedStatus(kind: number, status: number): boolean {
  return kind === WORK_ITEM_KIND_REQUIREMENT ? status >= 3 : status >= 2
}

/** 结束时间文案前缀：解决于 / 关闭于 / 完成于 / 搁置于 */
export function closedVerb(kind: number, status: number): string {
  if (kind === WORK_ITEM_KIND_REQUIREMENT) {
    if (status === 3) return '完成于'
    if (status === 4) return '搁置于'
    return '结束于'
  }
  if (status === 2) return '解决于'
  if (status === 3) return '关闭于'
  return '结束于'
}
