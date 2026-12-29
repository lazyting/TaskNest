import type { ReminderRule } from '@/types/task'
import { pad2, parseDateStr, toDateStr } from '@/utils/format'

/** 提醒提前量的最大天数（与后端 MAX_REMINDER_DAYS 一致） */
export const MAX_REMINDER_DAYS = 365
export const MAX_REMINDER_MINUTES = MAX_REMINDER_DAYS * 1440

/** 分钟数拆分为天 / 小时 / 分钟 */
export function splitReminderMinutes(total: number): { days: number; hours: number; minutes: number } {
  const safe = Math.max(0, Math.floor(Number.isFinite(total) ? total : 0))
  const days = Math.floor(safe / 1440)
  const hours = Math.floor((safe % 1440) / 60)
  const minutes = safe % 60
  return { days, hours, minutes }
}

function durationText(total: number): string {
  const { days, hours, minutes } = splitReminderMinutes(total)
  const parts: string[] = []
  if (days > 0) parts.push(`${days} 天`)
  if (hours > 0) parts.push(`${hours} 小时`)
  if (minutes > 0) parts.push(`${minutes} 分钟`)
  return parts.join(' ')
}

/** 提醒规则的简短中文标签，例如「截止时」「提前 15 分钟」「当天 09:00」 */
export function formatReminderLabel(rule: ReminderRule | null | undefined): string {
  if (!rule) return ''
  if (rule.type === 'before_due') {
    if (rule.minutes_before <= 0) return '截止时'
    return `提前 ${durationText(rule.minutes_before)}`
  }
  const time = rule.time || '09:00'
  return rule.days_before === 0 ? `当天 ${time}` : `提前 ${rule.days_before} 天 ${time}`
}

export interface ReminderPreviewOptions {
  isRepeat: boolean
  planDate: string
  dueDate: string
  dueTime: string
  defaultDueTime: string
}

function formatMonthDaySpaced(dateStr: string): string {
  const d = parseDateStr(dateStr)
  return `${d.getMonth() + 1} 月 ${d.getDate()} 日`
}

/**
 * 生成提醒预览文案：
 * - 普通任务：按截止日期（无则计划日期）与截止时间算出具体提醒时间
 * - 周期任务：给出静态描述（如「每次执行前 1 天 09:00 提醒」）
 * - 缺少计算所需的前置条件时返回 null
 */
export function buildReminderPreview(
  rule: ReminderRule | null,
  options: ReminderPreviewOptions,
): string | null {
  if (!rule) return null
  if (rule.type === 'at_time' && !/^\d{2}:\d{2}$/.test(rule.time)) return null
  if (rule.type === 'before_due' && rule.minutes_before < 0) return null

  if (options.isRepeat) {
    if (rule.type === 'before_due') {
      if (!options.defaultDueTime) return null
      if (rule.minutes_before <= 0) return '每次截止时提醒'
      return `每次截止前 ${durationText(rule.minutes_before)}提醒`
    }
    if (rule.days_before === 0) return `每次当天 ${rule.time} 提醒`
    return `每次执行前 ${rule.days_before} 天 ${rule.time} 提醒`
  }

  if (rule.type === 'before_due') {
    if (!options.dueDate || !options.dueTime) return null
    const [hours, minutes] = options.dueTime.split(':').map(Number)
    if (!Number.isFinite(hours) || !Number.isFinite(minutes)) return null
    const due = parseDateStr(options.dueDate)
    due.setHours(hours, minutes, 0, 0)
    const remind = new Date(due.getTime() - rule.minutes_before * 60000)
    return `将于 ${formatMonthDaySpaced(toDateStr(remind))} ${pad2(remind.getHours())}:${pad2(remind.getMinutes())} 提醒`
  }

  const baseDate = options.dueDate || options.planDate
  if (!baseDate) return null
  const base = parseDateStr(baseDate)
  base.setDate(base.getDate() - rule.days_before)
  return `将于 ${formatMonthDaySpaced(toDateStr(base))} ${rule.time} 提醒`
}
