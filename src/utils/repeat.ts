import { REPEAT_DAILY, REPEAT_MONTHLY, REPEAT_NONE, REPEAT_WEEKLY, REPEAT_YEARLY, type RepeatRule } from '@/types/task'

/** 指定月份的天数（month 为 1..12） */
export function daysInMonth(month: number, year = 2024): number {
  // 以闰年 2024 为基准，2 月可取到 29 日
  return new Date(year, month, 0).getDate()
}

/** 根据重复类型生成默认规则 */
export function defaultRuleFor(type: number): RepeatRule | null {
  const now = new Date()
  switch (type) {
    case REPEAT_DAILY:
      return { type: 'daily' }
    case REPEAT_WEEKLY: {
      const weekday = now.getDay() === 0 ? 7 : now.getDay()
      return { type: 'weekly', weekdays: [weekday] }
    }
    case REPEAT_MONTHLY:
      return { type: 'monthly', day: now.getDate() }
    case REPEAT_YEARLY:
      return { type: 'yearly', month: now.getMonth() + 1, day: now.getDate() }
    case REPEAT_NONE:
    default:
      return null
  }
}

/** 校验重复规则，返回错误文案；合法时返回 null */
export function validateRepeatValue(repeatType: number, rule: RepeatRule | null): string | null {
  if (repeatType === REPEAT_NONE) return null
  if (!rule) return '请设置重复规则'
  if (rule.type !== ruleTypeOf(repeatType)) return '重复规则与重复类型不匹配'
  if (rule.type === 'weekly' && rule.weekdays.length === 0) return '每周重复至少需要选择一天'
  return null
}

export function ruleTypeOf(repeatType: number): RepeatRule['type'] | null {
  switch (repeatType) {
    case REPEAT_DAILY:
      return 'daily'
    case REPEAT_WEEKLY:
      return 'weekly'
    case REPEAT_MONTHLY:
      return 'monthly'
    case REPEAT_YEARLY:
      return 'yearly'
    default:
      return null
  }
}

/** 星期序号（1=周一 … 7=周日）→ 中文单字 */
export function weekdayLabel(weekday: number): string {
  return ['一', '二', '三', '四', '五', '六', '日'][weekday - 1] ?? ''
}

/** 重复规则 → 中文描述（与后端 rule_text 保持一致，用于编辑页只读展示） */
export function ruleToText(rule: RepeatRule | null): string {
  if (!rule) return '不重复'
  switch (rule.type) {
    case 'daily':
      return '每天'
    case 'weekly':
      return `每周${rule.weekdays.map((w) => weekdayLabel(w)).join('、')}`
    case 'monthly':
      return `每月 ${rule.day} 日`
    case 'yearly':
      return `每年 ${rule.month} 月 ${rule.day} 日`
  }
}
