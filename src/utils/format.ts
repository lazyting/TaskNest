const WEEKDAYS = ['周日', '周一', '周二', '周三', '周四', '周五', '周六']

export function pad2(n: number): string {
  return n < 10 ? `0${n}` : String(n)
}

/** Date 对象 → 本地日期字符串 YYYY-MM-DD */
export function toDateStr(d: Date): string {
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`
}

export function todayStr(): string {
  return toDateStr(new Date())
}

/** 本地日期字符串 YYYY-MM-DD → 本地零点 Date */
export function parseDateStr(s: string): Date {
  const [y, m, d] = s.split('-').map(Number)
  return new Date(y || 1970, (m || 1) - 1, d || 1)
}

export function addDaysStr(s: string, delta: number): string {
  const d = parseDateStr(s)
  d.setDate(d.getDate() + delta)
  return toDateStr(d)
}

/** 2026-12-16 → 2026年12月16日 周三 */
export function formatDateCN(s: string, withWeekday = true): string {
  const d = parseDateStr(s)
  const base = `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日`
  return withWeekday ? `${base} ${WEEKDAYS[d.getDay()]}` : base
}

/** 2026-12-16 → 12月16日 */
export function formatMonthDay(s: string): string {
  const d = parseDateStr(s)
  return `${d.getMonth() + 1}月${d.getDate()}日`
}

export function weekdayOf(s: string): string {
  return WEEKDAYS[parseDateStr(s).getDay()]
}

/** ISO 时间 → 本地 HH:mm */
export function formatTimeHM(iso: string | null | undefined): string {
  if (!iso) return ''
  const d = new Date(iso)
  if (isNaN(d.getTime())) return ''
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`
}

/** ISO 时间 → 本地 YYYY-MM-DD HH:mm[:ss] */
export function formatDateTime(iso: string | null | undefined, withSeconds = false): string {
  if (!iso) return ''
  const d = new Date(iso)
  if (isNaN(d.getTime())) return ''
  const base = `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}`
  return withSeconds ? `${base}:${pad2(d.getSeconds())}` : base
}

/** ISO 时间 → 本地「年/月/日 时:分[:秒]」，例如 2026年12月16日 20:00:00 */
export function formatDateTimeCN(iso: string | null | undefined, withSeconds = false): string {
  if (!iso) return ''
  const d = new Date(iso)
  if (isNaN(d.getTime())) return ''
  const base = `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日 ${pad2(d.getHours())}:${pad2(d.getMinutes())}`
  return withSeconds ? `${base}:${pad2(d.getSeconds())}` : base
}

/** ISO 时间 → 本地 MM-DD HH:mm[:ss] */
export function formatShortDateTime(iso: string | null | undefined, withSeconds = false): string {
  if (!iso) return ''
  const d = new Date(iso)
  if (isNaN(d.getTime())) return ''
  const base = `${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}`
  return withSeconds ? `${base}:${pad2(d.getSeconds())}` : base
}

/** 秒数 → "1 天 2 小时" / "3 小时 5 分钟" / "12 分钟" / "8 秒" */
export function formatDuration(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(Math.abs(totalSeconds)))
  const days = Math.floor(s / 86400)
  const hours = Math.floor((s % 86400) / 3600)
  const minutes = Math.floor((s % 3600) / 60)
  const seconds = s % 60
  if (days > 0) return hours > 0 ? `${days} 天 ${hours} 小时` : `${days} 天`
  if (hours > 0) return minutes > 0 ? `${hours} 小时 ${minutes} 分钟` : `${hours} 小时`
  if (minutes > 0) return `${minutes} 分钟`
  return `${seconds} 秒`
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / 1024 / 1024).toFixed(2)} MB`
}

export function formatPercent(rate: number): string {
  const safe = Number.isFinite(rate) ? rate : 0
  return `${Math.round(safe * 100)}%`
}

/** ISO UTC 时间 → 本地日期字符串 YYYY-MM-DD（用于回填截止日期） */
export function isoToLocalDate(iso: string | null | undefined): string {
  if (!iso) return ''
  const d = new Date(iso)
  if (isNaN(d.getTime())) return ''
  return toDateStr(d)
}

/** ISO UTC 时间 → 本地 HH:mm（用于回填截止时间） */
export function isoToLocalTime(iso: string | null | undefined): string {
  if (!iso) return ''
  const d = new Date(iso)
  if (isNaN(d.getTime())) return ''
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`
}

export function repeatTypeLabel(repeatType: number): string {
  switch (repeatType) {
    case 1:
      return '每天'
    case 2:
      return '每周'
    case 3:
      return '每月'
    case 4:
      return '每年'
    default:
      return '不重复'
  }
}

export function statusLabel(status: number): string {
  switch (status) {
    case 1:
      return '已完成'
    case 2:
      return '已取消'
    default:
      return '待办'
  }
}
