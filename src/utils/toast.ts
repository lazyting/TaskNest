import { reactive } from 'vue'

export interface ToastItem {
  id: number
  message: string
  type: 'success' | 'error' | 'info'
}

export const toasts = reactive<ToastItem[]>([])

let seq = 0

export function toast(message: string, type: ToastItem['type'] = 'info', duration = 3000): void {
  const id = ++seq
  toasts.push({ id, message, type })
  window.setTimeout(() => {
    const idx = toasts.findIndex((t) => t.id === id)
    if (idx >= 0) toasts.splice(idx, 1)
  }, duration)
}

/** Tauri 命令返回的错误是字符串，这里统一提取可读文案 */
export function errorMessage(e: unknown, fallback = '操作失败'): string {
  if (typeof e === 'string' && e.trim()) return e
  if (e instanceof Error && e.message) return e.message
  return fallback
}

export function toastError(e: unknown, fallback = '操作失败'): void {
  toast(errorMessage(e, fallback), 'error', 4200)
}
