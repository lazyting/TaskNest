import { defineStore } from 'pinia'
import { api } from '@/api'
import type { AppSettings, BackupInfo, SettingsPatch, ThemeName } from '@/types/settings'

const DEFAULT_SETTINGS: AppSettings = {
  alwaysOnTop: true,
  opacity: 0.92,
  windowWidth: 320,
  windowHeight: 500,
  windowX: null,
  windowY: null,
  theme: 'light',
  locked: false,
  widgetEnabled: false,
  autostart: false,
}

export const useSettingsStore = defineStore('settings', {
  state: () => ({
    settings: { ...DEFAULT_SETTINGS } as AppSettings,
    loaded: false,
    dbPath: '',
    backups: [] as BackupInfo[],
  }),
  getters: {
    theme: (s): ThemeName => s.settings.theme,
    locked: (s): boolean => s.settings.locked,
    alwaysOnTop: (s): boolean => s.settings.alwaysOnTop,
    opacity: (s): number => s.settings.opacity,
    widgetEnabled: (s): boolean => s.settings.widgetEnabled,
    autostart: (s): boolean => s.settings.autostart,
  },
  actions: {
    async load() {
      try {
        const s = await api.getAppSettings()
        this.applySettings(s)
      } catch (e) {
        console.error('加载设置失败', e)
      }
      this.loaded = true
    },
    applySettings(s: AppSettings) {
      this.settings = { ...s }
      this.applyToDocument()
    },
    applyTheme(theme: ThemeName) {
      this.settings.theme = theme
      this.applyToDocument()
    },
    applyLock(locked: boolean) {
      this.settings.locked = locked
      this.applyToDocument()
    },
    /** 拖动透明度滑块时的本地预览（不写入数据库） */
    applyOpacityPreview(opacity: number) {
      this.settings.opacity = opacity
      this.applyToDocument()
    },
    /**
     * 主题与透明度通过 CSS 变量作用到整个文档。
     * 透明度只作用于窗口/卡片背景，文字颜色保持不透明以保证可读性。
     */
    applyToDocument() {
      if (typeof document === 'undefined') return
      const root = document.documentElement
      root.dataset.theme = this.settings.theme
      root.dataset.locked = this.settings.locked ? 'true' : 'false'
      const alpha = Math.min(1, Math.max(0.2, this.settings.opacity))
      root.style.setProperty('--window-opacity-pct', `${Math.round(alpha * 100)}%`)
      root.style.setProperty('--card-opacity-pct', `${Math.min(100, Math.round(alpha * 100) + 8)}%`)
    },
    async update(patch: SettingsPatch) {
      const s = await api.saveAppSettings(patch)
      this.applySettings(s)
      return s
    },
    async setTheme(theme: ThemeName) {
      return this.update({ theme })
    },
    async setAlwaysOnTop(v: boolean) {
      return this.update({ alwaysOnTop: v })
    },
    async setAutostart(v: boolean) {
      return this.update({ autostart: v })
    },
    async setOpacity(v: number) {
      const s = await api.setWindowOpacity(v)
      this.applySettings(s)
      return s
    },
    async setLocked(locked: boolean) {
      const s = await api.setLocked(locked)
      this.applySettings(s)
      return s
    },
    async loadBackups() {
      this.dbPath = await api.getDatabasePath()
      this.backups = await api.listBackups()
    },
    async backup() {
      const info = await api.backupDatabase()
      await this.loadBackups()
      return info
    },
    async restore(path: string) {
      const s = await api.restoreDatabase(path)
      this.applySettings(s)
      await this.loadBackups()
      return s
    },
  },
})
