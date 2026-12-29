/** 待展示的提醒条目（与后端 PendingReminder 一一对应） */
export interface PendingReminder {
  taskId: number
  planDate: string
  title: string
  /** 中文一行说明，例如「12 月 30 日 15:00 截止」 */
  detail: string
  /** 提醒时间（UTC ISO） */
  remindAt: string
  /** 测试提醒不落库 */
  isTest: boolean
}

/** 提醒队列批次（seq 用于前端忽略过期批次） */
export interface PendingBatch {
  seq: number
  items: PendingReminder[]
}
