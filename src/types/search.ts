/** 全局搜索类别：普通待办 / 周期任务 / 子项 / 问题跟进 / 想法清单 */
export type SearchCategory = 'task' | 'repeat' | 'subtask' | 'issue' | 'idea'

/** 高亮区间：按 Unicode 字符（码点）下标，左闭右开 */
export interface HighlightRange {
  start: number
  end: number
}

/** 全局搜索结果条目（与 Rust `search_service::SearchResultItem` 对应） */
export interface SearchResultItem {
  category: SearchCategory
  /** 条目 ID（子项为子项 ID，其余为自身 ID） */
  id: number
  /** 子项所属待办的任务 ID（仅子项） */
  taskId: number | null
  title: string
  titleHighlights: HighlightRange[]
  snippet: string
  snippetHighlights: HighlightRange[]
  score: number
  /** 状态值：待办 / 周期任务为执行记录状态（周期任务 0 启用、2 已暂停）；清单为自身状态 */
  status: number
  closed: boolean
  priority: number
  updatedAt: string
  /** 子项所属待办的标题（仅子项） */
  context: string | null
}
