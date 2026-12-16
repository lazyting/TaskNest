import {
  REPEAT_DAILY,
  REPEAT_MONTHLY,
  REPEAT_NONE,
  REPEAT_WEEKLY,
  REPEAT_YEARLY,
  type CalendarKind,
  type RepeatRule,
  type YearlyDate,
} from '@/types/task'

/** 每月最多支持的日期条数 */
export const MAX_MONTHLY_DAYS = 5
/** 每年最多支持的日期条数 */
export const MAX_YEARLY_DATES = 5

/** 农历月份中文名（正月 … 十二月） */
export const LUNAR_MONTH_NAMES = ['正月', '二月', '三月', '四月', '五月', '六月', '七月', '八月', '九月', '十月', '十一月', '十二月']

/** 农历日期中文名（初一 … 三十） */
export const LUNAR_DAY_NAMES = [
  '初一', '初二', '初三', '初四', '初五', '初六', '初七', '初八', '初九', '初十',
  '十一', '十二', '十三', '十四', '十五', '十六', '十七', '十八', '十九', '二十',
  '廿一', '廿二', '廿三', '廿四', '廿五', '廿六', '廿七', '廿八', '廿九', '三十',
]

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
      return { type: 'monthly', days: [now.getDate()] }
    case REPEAT_YEARLY:
      return { type: 'yearly', dates: [{ month: now.getMonth() + 1, day: now.getDate(), calendar: 'solar' }] }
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
  if (rule.type === 'weekly') {
    if (rule.weekdays.length === 0) return '每周重复至少需要选择一天'
  } else if (rule.type === 'monthly') {
    if (rule.days.length === 0) return '每月重复至少需要选择一天'
    if (rule.days.length > MAX_MONTHLY_DAYS) return `每月最多支持 ${MAX_MONTHLY_DAYS} 个日期`
    if (rule.days.some((d) => d < 1 || d > 31)) return '每月重复日期必须在 1 到 31 之间'
  } else if (rule.type === 'yearly') {
    if (rule.dates.length === 0) return '每年重复至少需要选择一条日期'
    if (rule.dates.length > MAX_YEARLY_DATES) return `每年最多支持 ${MAX_YEARLY_DATES} 条日期`
    for (const item of rule.dates) {
      if (item.month < 1 || item.month > 12) return '月份必须在 1 到 12 之间'
      if (item.calendar === 'lunar') {
        if (item.day < 1 || item.day > 30) return '农历日期必须在 1 到 30 之间'
      } else if (item.day < 1 || item.day > daysInMonth(item.month, 2024)) {
        return `${item.month} 月没有 ${item.day} 日`
      }
    }
  }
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

/** 每年单条日期的中文描述 */
export function yearlyDateToText(item: YearlyDate): string {
  if (item.calendar === 'lunar') {
    return `农历${LUNAR_MONTH_NAMES[item.month - 1] ?? '?'}${LUNAR_DAY_NAMES[item.day - 1] ?? '?'}`
  }
  return `${item.month} 月 ${item.day} 日`
}

/** 重复规则 → 中文描述（与后端 rule_text 保持一致，用于表单实时预览与编辑页只读展示） */
export function ruleToText(rule: RepeatRule | null): string {
  if (!rule) return '不重复'
  switch (rule.type) {
    case 'daily':
      return '每天'
    case 'weekly':
      return rule.weekdays.length > 0 ? `每周${rule.weekdays.map((w) => weekdayLabel(w)).join('、')}` : '每周'
    case 'monthly':
      return `每月 ${rule.days.map((d) => `${d} 日`).join('、')}`
    case 'yearly':
      return `每年 ${rule.dates.map(yearlyDateToText).join('、')}`
  }
}

/** 新建每年条目时选择不重复的默认日期 */
export function nextYearlyEntry(existing: YearlyDate[]): YearlyDate {
  const now = new Date()
  const month = now.getMonth() + 1
  const calendar: CalendarKind = 'solar'
  const used = new Set(existing.map((d) => `${d.calendar}-${d.month}-${d.day}`))
  const maxDay = daysInMonth(month, 2024)
  for (let day = 1; day <= maxDay; day++) {
    if (!used.has(`${calendar}-${month}-${day}`)) return { month, day, calendar }
  }
  return { month: 1, day: 1, calendar }
}
