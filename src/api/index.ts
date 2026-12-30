import { invoke } from '@tauri-apps/api/core'
import type {
  CreateRepeatTaskInput,
  CreateTaskInput,
  DaySummary,
  HistoryFilter,
  Occurrence,
  RepeatStatistics,
  ReopenTaskInput,
  Subtask,
  SubtaskUpdateResult,
  Task,
  TaskFilter,
  TaskScheduleLog,
  TaskSummary,
  TodayTasks,
  UpdateRepeatRuleInput,
  UpdateSubtaskInput,
  UpdateTaskInput,
} from '@/types/task'
import type { AppSettings, SettingsPatch } from '@/types/settings'
import type { PendingBatch } from '@/types/reminder'
import type { SearchResultItem } from '@/types/search'
import type {
  ConvertWorkItemInput,
  CreateWorkItemInput,
  UpdateWorkItemInput,
  WorkItem,
  WorkItemFilter,
  WorkItemTaskDraft,
} from '@/types/workItem'

/**
 * 统一的 Tauri Commands 封装。
 * 所有核心业务（周期规则、补齐执行记录、延期计算、锁定校验）都在 Rust 后端完成，
 * 前端只负责界面与交互，不重复实现业务规则。
 *
 * 参数名使用 camelCase，Tauri 会自动映射到 Rust 命令的 snake_case 参数。
 */
export const api = {
  // ---------- 待办管理 ----------
  createTask: (input: CreateTaskInput) => invoke<Task>('create_task', { input }),
  updateTask: (input: UpdateTaskInput) => invoke<Task>('update_task', { input }),
  deleteTask: (id: number) => invoke<void>('delete_task', { id }),
  getTask: (id: number) => invoke<Task>('get_task', { id }),
  getTasks: (filter?: TaskFilter | null) => invoke<TaskSummary[]>('get_tasks', { filter: filter ?? null }),
  getTodayTasks: () => invoke<TodayTasks>('get_today_tasks'),
  completeOccurrence: (id: number) => invoke<Occurrence>('complete_occurrence', { id }),
  undoOccurrence: (id: number) => invoke<Occurrence>('undo_occurrence', { id }),
  cancelOccurrence: (id: number) => invoke<Occurrence>('cancel_occurrence', { id }),
  getTaskHistory: (filter?: HistoryFilter | null) => invoke<Occurrence[]>('get_task_history', { filter: filter ?? null }),
  getCalendarSummary: (year: number, month: number) => invoke<DaySummary[]>('get_calendar_summary', { year, month }),
  getOccurrencesByDate: (date: string) => invoke<Occurrence[]>('get_occurrences_by_date', { date }),

  // ---------- 手动进行中与重开改期 ----------
  /** 手动开始（标记进行中）：仅普通待办的待办状态可用 */
  startOccurrence: (id: number) => invoke<Occurrence>('start_occurrence', { id }),
  /** 暂停（退出进行中）：清空开始时间，回到普通待办 */
  pauseOccurrence: (id: number) => invoke<Occurrence>('pause_occurrence', { id }),
  /** 逾期进行中的待办重开并另选时间（清空原截止时间，写入改期轨迹） */
  reopenTask: (input: ReopenTaskInput) => invoke<Occurrence>('reopen_task', { input }),
  /** 查询所有手动进行中的普通待办（不受计划日期限制） */
  listInProgressTasks: () => invoke<Occurrence[]>('list_in_progress_tasks'),
  /** 查询任务的改期轨迹（最新的在前） */
  getTaskScheduleLogs: (taskId: number) => invoke<TaskScheduleLog[]>('get_task_schedule_logs', { taskId }),

  // ---------- 待办子项（一层） ----------
  listSubtasks: (taskId: number) => invoke<Subtask[]>('list_subtasks', { taskId }),
  createSubtask: (taskId: number, title: string) => invoke<Subtask>('create_subtask', { taskId, title }),
  updateSubtask: (input: UpdateSubtaskInput) => invoke<SubtaskUpdateResult>('update_subtask', { input }),
  deleteSubtask: (id: number) => invoke<void>('delete_subtask', { id }),

  // ---------- 周期任务 ----------
  createRepeatTask: (input: CreateRepeatTaskInput) => invoke<Task>('create_repeat_task', { input }),
  updateRepeatRule: (input: UpdateRepeatRuleInput) => invoke<Task>('update_repeat_rule', { input }),
  pauseRepeatTask: (id: number) => invoke<Task>('pause_repeat_task', { id }),
  resumeRepeatTask: (id: number) => invoke<Task>('resume_repeat_task', { id }),
  generateOccurrences: (taskId?: number | null) => invoke<number>('generate_occurrences', { taskId: taskId ?? null }),
  getRepeatStatistics: (taskId: number) => invoke<RepeatStatistics>('get_repeat_statistics', { taskId }),

  // ---------- 问题跟进 / 想法清单 ----------
  listWorkItems: (filter?: WorkItemFilter | null) =>
    invoke<WorkItem[]>('list_work_items', { filter: filter ?? null }),
  getWorkItem: (id: number) => invoke<WorkItem>('get_work_item', { id }),
  createWorkItem: (input: CreateWorkItemInput) => invoke<WorkItem>('create_work_item', { input }),
  updateWorkItem: (input: UpdateWorkItemInput) => invoke<WorkItem>('update_work_item', { input }),
  deleteWorkItem: (id: number) => invoke<void>('delete_work_item', { id }),
  /** 读取清单条目转待办的预填草稿（标题、描述沿用条目，子项由描述中的列表行解析） */
  getWorkItemTaskDraft: (id: number) => invoke<WorkItemTaskDraft>('get_work_item_task_draft', { id }),
  /** 将清单条目转为普通待办并建立关联（不改变条目状态） */
  convertWorkItemToTask: (input: ConvertWorkItemInput) =>
    invoke<Task>('convert_work_item_to_task', { input }),

  // ---------- 全局搜索 ----------
  /** 在待办、周期任务、子项、问题跟进与想法清单中按字面匹配并排序返回 */
  searchAll: (query: string) => invoke<SearchResultItem[]>('search_all', { query }),

  // ---------- 设置与数据管理 ----------
  getAppSettings: () => invoke<AppSettings>('get_app_settings'),
  saveAppSettings: (patch: SettingsPatch) => invoke<AppSettings>('save_app_settings', { patch }),
  getDataDir: () => invoke<string>('get_data_dir'),
  exitApp: () => invoke<void>('exit_app'),

  getPendingReminders: () => invoke<PendingBatch>('get_pending_reminders'),
  completeReminder: (taskId: number, planDate: string) =>
    invoke<PendingBatch>('complete_reminder', { taskId, planDate }),
  snoozeReminder: (taskId: number, planDate: string, minutes: number) =>
    invoke<PendingBatch>('snooze_reminder', { taskId, planDate, minutes }),
  dismissReminder: (taskId: number, planDate: string) =>
    invoke<PendingBatch>('dismiss_reminder', { taskId, planDate }),
  dismissAllReminders: () => invoke<PendingBatch>('dismiss_all_reminders'),
  sendTestReminder: () => invoke<PendingBatch>('send_test_reminder'),
  shakeWidgetWindow: () => invoke<void>('shake_widget_window'),

  // ---------- 自定义背景图 ----------
  saveBackgroundImage: (dataUrl: string) => invoke<AppSettings>('save_background_image', { dataUrl }),
  getBackgroundImage: () => invoke<string | null>('get_background_image'),
  removeBackgroundImage: () => invoke<AppSettings>('remove_background_image'),

  // ---------- MCP 服务 ----------
  regenerateMcpToken: () => invoke<AppSettings>('regenerate_mcp_token'),

  // ---------- 窗口控制 ----------
  openWidget: () => invoke<void>('open_widget'),
  hideWidget: () => invoke<void>('hide_widget'),
  openMainWindow: () => invoke<void>('open_main_window'),
  startWindowDrag: (windowLabel: string) => invoke<void>('start_window_drag', { windowLabel }),
  setWindowTop: (windowLabel: string, top: boolean) => invoke<AppSettings>('set_window_top', { windowLabel, top }),
  setWindowSize: (windowLabel: string, width: number, height: number) =>
    invoke<void>('set_window_size', { windowLabel, width, height }),
  setWindowPosition: (windowLabel: string, x: number, y: number) =>
    invoke<void>('set_window_position', { windowLabel, x, y }),
  setWindowOpacity: (opacity: number) => invoke<AppSettings>('set_window_opacity', { opacity }),
  setLocked: (locked: boolean) => invoke<AppSettings>('set_locked', { locked }),
}
