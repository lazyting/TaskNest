import { defineStore } from 'pinia'
import { api } from '@/api'
import type {
  DaySummary,
  HistoryFilter,
  Occurrence,
  Progress,
  RepeatStatistics,
  TaskFilter,
  TaskSummary,
  TodayTasks,
} from '@/types/task'
import { STATUS_TODO, TASK_TYPE_REPEAT } from '@/types/task'
import { todayStr } from '@/utils/format'

let refreshTimer: number | undefined

export const useTaskStore = defineStore('task', {
  state: () => ({
    /** 每次后端数据可能变化时自增，各视图 watch 它来重新加载 */
    revision: 0,
    /** 前端时钟 tick（15s），仅用于刷新逾期时长展示与跨天检测 */
    tick: 0,
    todayDate: '',
    todayItems: [] as Occurrence[],
    overdueItems: [] as Occurrence[],
    progress: { total: 0, done: 0, cancelled: 0, rate: 0 } as Progress,
    allTasks: [] as TaskSummary[],
    repeatTasks: [] as TaskSummary[],
    repeatStats: {} as Record<number, RepeatStatistics>,
    calendarDays: [] as DaySummary[],
    selectedDate: '',
    selectedOccurrences: [] as Occurrence[],
    history: [] as Occurrence[],
  }),
  actions: {
    /** 收到后端任务事件后做短防抖刷新，避免批量操作时重复请求 */
    scheduleRefresh(delay = 60) {
      window.clearTimeout(refreshTimer)
      refreshTimer = window.setTimeout(() => this.bumpRevision(), delay)
    },
    bumpRevision() {
      this.revision += 1
    },
    tickClock() {
      this.tick += 1
      const today = todayStr()
      // 跨天：刷新"今日任务"
      if (this.todayDate && today !== this.todayDate) {
        this.bumpRevision()
        return
      }
      // 有刚超过截止时间的待办：让后端重新判定 overdue 状态
      const now = Date.now()
      const becameOverdue = this.todayItems.some(
        (o) => o.status === STATUS_TODO && o.dueAt && Date.parse(o.dueAt) <= now && o.overdueState === 'pending',
      )
      if (becameOverdue) this.bumpRevision()
    },
    async loadToday() {
      const res: TodayTasks = await api.getTodayTasks()
      this.todayDate = res.date
      this.todayItems = res.today
      this.overdueItems = res.overdue
      this.progress = res.progress
    },
    async loadAllTasks(filter?: TaskFilter) {
      this.allTasks = await api.getTasks(filter ?? null)
    },
    async loadRepeatTasks() {
      const list = await api.getTasks({ taskType: TASK_TYPE_REPEAT })
      this.repeatTasks = list
      const stats: Record<number, RepeatStatistics> = {}
      await Promise.all(
        list.map(async (item) => {
          stats[item.task.id] = await api.getRepeatStatistics(item.task.id)
        }),
      )
      this.repeatStats = stats
    },
    async loadStatistics(taskId: number) {
      const stats = await api.getRepeatStatistics(taskId)
      this.repeatStats = { ...this.repeatStats, [taskId]: stats }
      return stats
    },
    async loadCalendar(year: number, month: number) {
      this.calendarDays = await api.getCalendarSummary(year, month)
    },
    async loadDay(date: string) {
      this.selectedDate = date
      this.selectedOccurrences = await api.getOccurrencesByDate(date)
    },
    async loadHistory(filter: HistoryFilter) {
      this.history = await api.getTaskHistory(filter)
    },
    async complete(id: number) {
      await api.completeOccurrence(id)
    },
    async undo(id: number) {
      await api.undoOccurrence(id)
    },
    async cancel(id: number) {
      await api.cancelOccurrence(id)
    },
    async removeTask(id: number) {
      await api.deleteTask(id)
    },
    async pause(id: number) {
      await api.pauseRepeatTask(id)
    },
    async resume(id: number) {
      await api.resumeRepeatTask(id)
    },
  },
})
