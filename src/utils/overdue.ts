import type { Occurrence } from '@/types/task'
import { formatDuration, formatTimeHM } from './format'

export type Tone = 'success' | 'danger' | 'warning' | 'muted' | 'accent' | 'none'

export interface OverdueBadge {
  label: string
  tone: Tone
  icon: string
}

/**
 * 将后端计算的延期状态转换成界面标签。
 * liveSeconds 仅用于"逾期待办"的实时时长展示（状态本身仍由 Rust 后端判定）。
 */
export function describeOverdue(occ: Occurrence, liveSeconds?: number): OverdueBadge | null {
  switch (occ.overdueState) {
    case 'no_due':
      return null
    case 'pending':
      // 默认截止（当日 23:59）由独立的"默认截止"提示展示，避免重复
      if (occ.dueIsDefault || !occ.dueAt) return null
      return { label: `截止 ${formatTimeHM(occ.dueAt)}`, tone: 'muted', icon: 'clock' }
    case 'early':
      return { label: `提前完成 · ${formatDuration(occ.delaySeconds)}`, tone: 'success', icon: 'check' }
    case 'on_time':
      return { label: '按时完成', tone: 'success', icon: 'check' }
    case 'late':
      return { label: `延期完成 · ${formatDuration(occ.delaySeconds)}`, tone: 'danger', icon: 'alert' }
    case 'overdue': {
      const secs = liveSeconds ?? occ.delaySeconds
      return { label: `已逾期 · ${formatDuration(secs)}`, tone: 'danger', icon: 'alert' }
    }
    case 'cancelled':
      return { label: '已取消', tone: 'muted', icon: 'ban' }
    default:
      return null
  }
}

export function toneOfStatus(status: number): Tone {
  if (status === 1) return 'success'
  if (status === 2) return 'muted'
  return 'accent'
}
