import { defineStore } from 'pinia'
import { api } from '@/api'
import type { AppSettings, BackgroundFit, SettingsPatch, ThemeName } from '@/types/settings'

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
  backgroundImage: null,
  backgroundOpacity: 1,
  backgroundDim: 0.3,
  backgroundFit: 'cover',
  backgroundWidget: true,
  mcpEnabled: false,
  mcpPort: 17321,
  mcpToken: '',
  seqColor: '',
  seqColors: {},
  reminderPopup: true,
  reminderSystemNotify: true,
}

export const useSettingsStore = defineStore('settings', {
  state: () => ({
    settings: { ...DEFAULT_SETTINGS } as AppSettings,
    loaded: false,
    dataDir: '',
    /** 当前背景图的 data URL（未设置或加载失败时为空字符串） */
    backgroundUrl: '',
    backgroundRequestId: 0,
  }),
  getters: {
    theme: (s): ThemeName => s.settings.theme,
    locked: (s): boolean => s.settings.locked,
    alwaysOnTop: (s): boolean => s.settings.alwaysOnTop,
    opacity: (s): number => s.settings.opacity,
    widgetEnabled: (s): boolean => s.settings.widgetEnabled,
    autostart: (s): boolean => s.settings.autostart,
    backgroundImage: (s): string | null => s.settings.backgroundImage,
    backgroundOpacity: (s): number => s.settings.backgroundOpacity,
    backgroundDim: (s): number => s.settings.backgroundDim,
    backgroundFit: (s): BackgroundFit => s.settings.backgroundFit,
    backgroundWidget: (s): boolean => s.settings.backgroundWidget,
    mcpEnabled: (s): boolean => s.settings.mcpEnabled,
    mcpPort: (s): number => s.settings.mcpPort,
    mcpToken: (s): string => s.settings.mcpToken,
    seqColor: (s): string => s.settings.seqColor,
    seqColors: (s): Record<string, string> => s.settings.seqColors,
    reminderPopup: (s): boolean => s.settings.reminderPopup,
    reminderSystemNotify: (s): boolean => s.settings.reminderSystemNotify,
    /** 指定序号最终使用的颜色；null 表示跟随主题强调色（CSS 变量兜底） */
    seqColorFor:
      (s) =>
      (seq: number): string | null => {
        const rule = s.settings.seqColors?.[String(seq)]
        if (rule) return rule
        return s.settings.seqColor || null
      },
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
      if (!s.backgroundImage) this.backgroundUrl = ''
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
     * 透明度统一作用于窗口与所有卡片的背景/边框/阴影层：
     * 0% 时整个框完全透明，可直接看到屏幕下层内容，文字保持不透明以保证可读。
     */
    applyToDocument() {
      if (typeof document === 'undefined') return
      const root = document.documentElement
      root.dataset.theme = this.settings.theme
      root.dataset.locked = this.settings.locked ? 'true' : 'false'
      const alpha = Math.min(1, Math.max(0, this.settings.opacity))
      const pct = `${Math.round(alpha * 100)}%`
      root.style.setProperty('--window-opacity', String(alpha))
      root.style.setProperty('--window-opacity-pct', pct)
      root.style.setProperty('--card-opacity-pct', pct)
      const isWidget = root.dataset.window === 'widget'
      const hasBg = !!this.backgroundUrl && (!isWidget || this.settings.backgroundWidget)
      root.dataset.customBg = hasBg ? 'true' : 'false'
    },
    /** 拖动背景图不透明度/遮罩滑杆时的本地预览（不写入数据库） */
    applyBackgroundPreview(patch: Partial<AppSettings>) {
      this.settings = { ...this.settings, ...patch }
      this.applyToDocument()
    },
    async loadBackgroundImage() {
      const id = ++this.backgroundRequestId
      try {
        const url = await api.getBackgroundImage()
        if (id === this.backgroundRequestId) this.backgroundUrl = url ?? ''
      } catch (e) {
        console.error('加载背景图失败', e)
        if (id === this.backgroundRequestId) this.backgroundUrl = ''
      }
      this.applyToDocument()
    },
    async saveBackgroundImage(dataUrl: string) {
      const s = await api.saveBackgroundImage(dataUrl)
      this.applySettings(s)
      await this.loadBackgroundImage()
      return s
    },
    async removeBackgroundImage() {
      const s = await api.removeBackgroundImage()
      this.applySettings(s)
      this.backgroundUrl = ''
      this.applyToDocument()
      return s
    },
    async setBackgroundOpacity(v: number) {
      return this.update({ backgroundOpacity: v })
    },
    async setBackgroundDim(v: number) {
      return this.update({ backgroundDim: v })
    },
    async setBackgroundFit(fit: BackgroundFit) {
      return this.update({ backgroundFit: fit })
    },
    async setBackgroundWidget(v: boolean) {
      return this.update({ backgroundWidget: v })
    },
    async setMcpEnabled(v: boolean) {
      return this.update({ mcpEnabled: v })
    },
    async setMcpPort(port: number) {
      return this.update({ mcpPort: port })
    },
    async setSeqColor(color: string) {
      return this.update({ seqColor: color })
    },
    async setSeqColors(seqColors: Record<string, string>) {
      return this.update({ seqColors })
    },
    async regenerateMcpToken() {
      const s = await api.regenerateMcpToken()
      this.applySettings(s)
      return s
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
    async loadDataDir() {
      this.dataDir = await api.getDataDir()
    },
  },
})
