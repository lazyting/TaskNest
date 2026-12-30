/** 任务类型：0 普通待办，1 周期任务 */
export const TASK_TYPE_NORMAL = 0
export const TASK_TYPE_REPEAT = 1

/** 重复类型：0 不重复，1 每天，2 每周，3 每月，4 每年 */
export const REPEAT_NONE = 0
export const REPEAT_DAILY = 1
export const REPEAT_WEEKLY = 2
export const REPEAT_MONTHLY = 3
export const REPEAT_YEARLY = 4

/** 执行记录状态：0 待办，1 已完成，2 已取消 */
export const STATUS_TODO = 0
export const STATUS_DONE = 1
export const STATUS_CANCELLED = 2

/** 每年条目的历法类型：公历 / 农历 */
export type CalendarKind = 'solar' | 'lunar'

/** 每年重复中的一条日期（公历：month 1..12，day 按公历月份；农历：month 1..12 正月..十二月，day 1..30） */
export interface YearlyDate {
  month: number
  day: number
  calendar: CalendarKind
}

/**
 * 周期规则（与后端 RepeatRule 枚举一一对应）
 * - weekly: weekdays 取值 1=周一 … 7=周日
 * - monthly: days 为 1..31 的日期列表（最多 5 条），当月不存在该日期时按当月最后一天执行
 * - yearly: dates 为每年日期列表（最多 5 条），每条可选公历(solar)或农历(lunar)；
 *   农历按非闰月匹配，农历三十在小月按当月最后一天执行
 */
export type RepeatRule =
  | { type: 'daily' }
  | { type: 'weekly'; weekdays: number[] }
  | { type: 'monthly'; days: number[] }
  | { type: 'yearly'; dates: YearlyDate[] }

/** 重复类型选择器的值 */
export interface RepeatValue {
  repeatType: number
  rule: RepeatRule | null
}

/**
 * 提醒规则（与后端 ReminderRule 一一对应）
 * - before_due: 截止前 minutes_before 分钟（要求任务有明确截止时间）
 * - at_time: 截止/计划日期前 days_before 天的本地时刻 HH:MM
 */
export type ReminderRule =
  | { type: 'before_due'; minutes_before: number }
  | { type: 'at_time'; days_before: number; time: string }

export interface Task {
  id: number
  title: string
  description: string
  taskType: number
  repeatType: number
  repeatRule: RepeatRule | null
  /** 提醒规则（null 表示不提醒） */
  reminder: ReminderRule | null
  /** 普通待办：计划日期（null 表示无日期 / 未安排）；周期任务：开始日期 */
  startDate: string | null
  endDate: string | null
  planTime: string | null
  /** 普通待办截止时间（UTC ISO，由截止日期+时间计算） */
  dueAt: string | null
  /** 普通待办截止日期（本地 YYYY-MM-DD，可选） */
  dueDate: string | null
  /** 普通待办截止时间（HH:MM，可选；为空表示按当天 23:59:59） */
  dueTime: string | null
  /** 截止时间是否来自"未选择时间 → 当天 23:59:59"的默认规则 */
  dueIsDefault: boolean
  defaultDueTime: string | null
  isActive: boolean
  lastGeneratedDate: string | null
  pausedAt: string | null
  /** 来源清单条目（问题跟进 / 想法清单的 id）；由清单条目转待办时写入，否则为 null */
  sourceWorkItemId: number | null
  createdAt: string
  updatedAt: string
}

/**
 * 延期/提前/逾期状态（由 Rust 后端统一计算）
 * - no_due    未设置截止时间，不判断延期
 * - pending   未完成且未到截止时间
 * - early     提前完成（delaySeconds 为负）
 * - on_time   按时完成
 * - late      延期完成（delaySeconds 为正）
 * - overdue   未完成且已超过截止时间（delaySeconds 为逾期时长）
 * - cancelled 已取消
 */
export type OverdueState = 'no_due' | 'pending' | 'early' | 'on_time' | 'late' | 'overdue' | 'cancelled'

export interface Occurrence {
  id: number
  taskId: number
  title: string
  description: string
  taskType: number
  repeatType: number
  repeatRule: RepeatRule | null
  /** 提醒规则（null 表示不提醒） */
  reminder: ReminderRule | null
  /** 计划日期（null 表示无日期待办 / 未安排） */
  planDate: string | null
  planTime: string | null
  dueAt: string | null
  /** 截止时间是否来自"按当天结束时间（23:59）"的默认规则 */
  dueIsDefault: boolean
  status: number
  completedAt: string | null
  /** 手动开始（标记进行中）的时间（UTC ISO）；null 表示未开始。进行中 = 待办状态且该字段非空 */
  startedAt: string | null
  createdAt: string
  overdueState: OverdueState
  /** 与截止时间的差值秒数：延期/逾期为正，提前完成为负 */
  delaySeconds: number
  /** 子项列表（一层子项，按 sortOrder 排序；周期任务记录为空） */
  subtasks: Subtask[]
}

/** 待办子项（一层子项清单） */
export interface Subtask {
  id: number
  occurrenceId: number
  taskId: number
  title: string
  isDone: boolean
  /** 勾选完成时间（UTC ISO）；取消勾选时清空 */
  doneAt: string | null
  sortOrder: number
  createdAt: string
  updatedAt: string
}

/** 编辑任务时提交的子项：id 为空表示新增；已有的 id 保留完成状态并更新标题与顺序 */
export interface SubtaskDraft {
  id: number | null
  title: string
}

/** 修改子项：标题与完成状态至少提供一项 */
export interface UpdateSubtaskInput {
  id: number
  title?: string | null
  isDone?: boolean | null
}

/** 修改子项的返回结果（含父任务状态变化，用于提示） */
export interface SubtaskUpdateResult {
  subtask: Subtask
  taskId: number
  occurrenceId: number
  /** 父执行记录当前状态：0 待办，1 已完成，2 已取消 */
  parentStatus: number
  /** 是否因全部子项勾选而自动完成父任务 */
  completedParent: boolean
  /** 是否因取消勾选子项而重新打开已完成任务 */
  reopenedParent: boolean
}

export interface Progress {
  total: number
  done: number
  cancelled: number
  rate: number
}

export interface TodayTasks {
  date: string
  today: Occurrence[]
  overdue: Occurrence[]
  progress: Progress
}

export interface TaskSummary {
  task: Task
  ruleText: string
  total: number
  done: number
  /** 今日执行记录：周期任务为今天生成的记录；普通待办为其唯一的执行记录 */
  todayOccurrence: Occurrence | null
  /** 普通待办的执行记录（周期任务为 null） */
  normalOccurrence: Occurrence | null
}

export interface TaskFilter {
  status?: number | null
  taskType?: number | null
  search?: string | null
  /** true 只看无日期待办（未安排）；false 排除无日期待办；null 全部 */
  undated?: boolean | null
  /** true 只看手动进行中（普通待办已开始且仍为待办）；false 排除进行中；null 全部 */
  inProgress?: boolean | null
}

/** 逾期进行中的待办重开并另选时间：清空原截止时间，改为新的开始时间与可选的新截止时间 */
export interface ReopenTaskInput {
  occurrenceId: number
  /** 新的开始日期 YYYY-MM-DD（必填，须不早于当前时间） */
  planDate: string
  /** 新的开始（计划）时间 HH:MM（可选；填了则精确到分钟比较） */
  planTime?: string | null
  /** 新的截止日期 YYYY-MM-DD（可选；不填则不判断延期） */
  dueDate?: string | null
  /** 新的截止时间 HH:MM（可选；需先填截止日期，留空按当天 23:59:59） */
  dueTime?: string | null
}

/** 改期轨迹：重开并另选时间时记录的调整前后起止时间 */
export interface TaskScheduleLog {
  id: number
  taskId: number
  oldStartDate: string | null
  oldPlanTime: string | null
  oldDueDate: string | null
  oldDueTime: string | null
  oldDueAt: string | null
  newStartDate: string | null
  newPlanTime: string | null
  newDueDate: string | null
  newDueTime: string | null
  newDueAt: string | null
  createdAt: string
}

export interface HistoryFilter {
  taskId?: number | null
  fromDate?: string | null
  toDate?: string | null
  status?: number | null
}

export interface DaySummary {
  date: string
  total: number
  done: number
  pending: number
  cancelled: number
  /** 日历格显示的农历文本：初一显示月名（正月/闰四月），其余显示日名（初二…三十） */
  lunarText: string
  /** 完整农历日期，例如「正月初一」 */
  lunarFull: string
}

export interface RepeatStatistics {
  taskId: number
  total: number
  done: number
  pending: number
  cancelled: number
  early: number
  onTime: number
  late: number
  overdue: number
  completionRate: number
  currentStreak: number
  longestStreak: number
  onTimeRate: number
}

export interface CreateTaskInput {
  title: string
  description?: string | null
  /** 计划日期 YYYY-MM-DD；留空表示无日期待办（未安排） */
  planDate?: string | null
  planTime?: string | null
  /** 截止日期 YYYY-MM-DD；留空则不判断延期；设置前需先有计划日期 */
  dueDate?: string | null
  /** 截止时间 HH:MM；未选择时按截止日期当天 23:59:59 计算（默认不显示） */
  dueTime?: string | null
  /** 提醒规则（可选；设置提醒前需先有计划日期） */
  reminder?: ReminderRule | null
  /** 子项标题列表（一层子项，可选） */
  subtasks?: string[]
}

export interface CreateRepeatTaskInput {
  title: string
  description?: string | null
  repeatType: number
  repeatRule: RepeatRule
  startDate: string
  endDate?: string | null
  defaultDueTime?: string | null
  /** 提醒规则（可选；提前时长提醒需要填写默认截止时间） */
  reminder?: ReminderRule | null
}

export interface UpdateTaskInput {
  id: number
  title: string
  description?: string | null
  /** 普通待办：计划日期；null 表示无日期待办（未安排） */
  planDate?: string | null
  planTime?: string | null
  dueDate?: string | null
  dueTime?: string | null
  defaultDueTime?: string | null
  endDate?: string | null
  /** 提醒规则全量替换；传 null 或省略表示清空提醒 */
  reminder?: ReminderRule | null
  /** 普通待办：子项全量列表；不传表示不修改子项，空数组表示清空 */
  subtasks?: SubtaskDraft[]
}

export interface UpdateRepeatRuleInput {
  id: number
  repeatType: number
  repeatRule: RepeatRule
}
