import type { Occurrence, TaskSummary } from '@/types/task'
import { STATUS_TODO } from '@/types/task'
import type { WorkItem } from '@/types/workItem'
import { isClosedStatus } from './workItem'

/** 与列表条目一一对应的序号；null 表示该条目不参与编号（不显示序号） */
export type SequenceNumbers = (number | null)[]

export interface SequenceResult {
  numbers: SequenceNumbers
  /** 下一个可用序号，用于同一页面跨分组连续编号 */
  next: number
}

/**
 * 按当前显示顺序从 start 开始分配序号（从 1 开始、上不封顶）。
 * 不可计数的条目（已完成 / 已取消 / 终态）返回 null，且不占用序号。
 */
export function assignSequence<T>(
  items: T[],
  countable: (item: T) => boolean,
  start = 1,
): SequenceResult {
  let seq = start
  const numbers = items.map((item) => (countable(item) ? seq++ : null))
  return { numbers, next: seq }
}

/** 待办执行记录参与编号：仅待办状态（已完成、已取消不参与） */
export function isOccurrenceCountable(occ: Occurrence): boolean {
  return occ.status === STATUS_TODO
}

/** 周期任务卡片参与编号：今日执行记录未完成 / 未取消（今日无安排仍参与） */
export function isRepeatSummaryCountable(summary: TaskSummary): boolean {
  const occ = summary.todayOccurrence
  return !occ || occ.status === STATUS_TODO
}

/** 问题跟进 / 想法清单参与编号：未进入终态（已解决 / 已关闭 / 完成了 / 先放着不参与） */
export function isWorkItemCountable(kind: number, item: WorkItem): boolean {
  return !isClosedStatus(kind, item.status)
}
