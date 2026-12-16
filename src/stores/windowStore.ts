import { defineStore } from 'pinia'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { api } from '@/api'

/**
 * 窗口状态与几何信息持久化：
 * widget 窗口被拖动或缩放结束后（防抖 400ms），把逻辑坐标/尺寸写回 app_settings。
 */
export const useWindowStore = defineStore('window', {
  state: () => ({
    label: 'main' as string,
  }),
  getters: {
    isWidget: (s) => s.label === 'widget',
  },
  actions: {
    async init(label: string) {
      this.label = label
      if (label === 'widget') {
        await this.setupWidgetTracking()
      }
    },
    async setupWidgetTracking() {
      if (!isTauri()) return
      const win = getCurrentWindow()
      let moveTimer: number | undefined
      let resizeTimer: number | undefined
      await win.onMoved(({ payload }) => {
        window.clearTimeout(moveTimer)
        moveTimer = window.setTimeout(async () => {
          try {
            const scale = await win.scaleFactor()
            await api.setWindowPosition('widget', payload.x / scale, payload.y / scale)
          } catch {
            /* 忽略瞬时的位置保存失败 */
          }
        }, 400)
      })
      await win.onResized(({ payload }) => {
        window.clearTimeout(resizeTimer)
        resizeTimer = window.setTimeout(async () => {
          try {
            const scale = await win.scaleFactor()
            await api.setWindowSize('widget', payload.width / scale, payload.height / scale)
          } catch {
            /* 忽略瞬时的尺寸保存失败 */
          }
        }, 400)
      })
    },
  },
})
