import type { Occurrence, TaskScheduleLog } from '@/types/task'
import { formatShortDateTime, isoToLocalDate, isoToLocalTime, todayStr } from './format'

/**
 * 校验普通待办的开始时间是否满足：不早于当前时间。
 * - 填写了计划时间：按分钟比较（秒忽略），开始时间须晚于或等于当前分钟；
 * - 只选日期：按日期比较，今天及以后允许；
 * - 未选日期：不校验（返回 null）。
 * 与后端 `task_service::validate_plan_start` 口径一致。
 */
export function startTimeError(planDate: string, planTime: string): string | null {
  if (!planDate) return null
  if (planTime) {
    const [y, m, d] = planDate.split('-').map(Number)
    const [hh, mm] = planTime.split(':').map(Number)
    if (!y || !m || !d || Number.isNaN(hh) || Number.isNaN(mm)) return null
    const candidate = new Date(y, m - 1, d, hh, mm, 0, 0)
    const now = new Date()
    const nowMinute = new Date(now.getFullYear(), now.getMonth(), now.getDate(), now.getHours(), now.getMinutes(), 0, 0)
    if (candidate.getTime() < nowMinute.getTime()) return '开始时间不能早于当前时间（精确到分钟）'
    return null
  }
  if (planDate < todayStr()) return '开始日期不能早于今天'
  return null
}

/** 截止时间不得早于开始时间（用于重开改期弹窗；截止时间未填时按当天 23:59） */
export function dueAfterStartError(
  planDate: string,
  planTime: string,
  dueDate: string,
  dueTime: string,
): string | null {
  if (!planDate || !dueDate) return null
  const start = `${planDate} ${planTime || '00:00'}`
  const end = `${dueDate} ${dueTime || '23:59'}`
  if (end < start) return '截止时间不能早于开始时间'
  return null
}

/** 起止时间文本：开始日期（+ 计划时间 / 全天）~ 截止日期（+ 截止时间 / 23:59 / 无截止） */
export function scheduleRangeText(
  startDate: string | null,
  planTime: string | null,
  dueDate: string | null,
  dueTime: string | null,
  dueAt: string | null,
): string {
  const start = startDate ? (planTime ? `${startDate} ${planTime}` : `${startDate} 全天`) : '未安排'
  let end = '无截止'
  if (dueDate) {
    end = `${dueDate} ${dueTime ?? '23:59'}`
  } else if (dueAt) {
    end = `${isoToLocalDate(dueAt)} ${isoToLocalTime(dueAt)}`
  }
  return `${start} ~ ${end}`
}

/** 当前执行记录的起止时间文本（用于重开弹窗展示调整前的原起止时间） */
export function occurrenceScheduleText(occ: Occurrence): string {
  const start = occ.planDate ? (occ.planTime ? `${occ.planDate} ${occ.planTime}` : `${occ.planDate} 全天`) : '未安排'
  const end = occ.dueAt
    ? `${isoToLocalDate(occ.dueAt)} ${occ.dueIsDefault ? '23:59' : isoToLocalTime(occ.dueAt)}`
    : '无截止'
  return `${start} ~ ${end}`
}

/** 一条改期轨迹的展示文本 */
export function describeScheduleLog(log: TaskScheduleLog): string {
  const at = formatShortDateTime(log.createdAt)
  const before = scheduleRangeText(
    log.oldStartDate,
    log.oldPlanTime,
    log.oldDueDate,
    log.oldDueTime,
    log.oldDueAt,
  )
  const after = scheduleRangeText(
    log.newStartDate,
    log.newPlanTime,
    log.newDueDate,
    log.newDueTime,
    log.newDueAt,
  )
  return `${at} 重开：${before} → ${after}`
}
