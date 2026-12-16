export type ThemeName = 'light' | 'dark' | 'mint' | 'warm'

export interface AppSettings {
  alwaysOnTop: boolean
  opacity: number
  windowWidth: number
  windowHeight: number
  windowX: number | null
  windowY: number | null
  theme: ThemeName
  locked: boolean
  widgetEnabled: boolean
  autostart: boolean
}

export type SettingsPatch = Partial<AppSettings>

export interface BackupInfo {
  path: string
  fileName: string
  sizeBytes: number
  createdAt: string
}

export const THEME_OPTIONS: {
  id: ThemeName
  name: string
  en: string
  desc: string
  swatch: { bg: string; card: string; accent: string }
}[] = [
  { id: 'light', name: '浅色', en: 'Light', desc: '简洁浅色', swatch: { bg: '#f3f5fa', card: '#ffffff', accent: '#3b82f6' } },
  { id: 'dark', name: '深色', en: 'Dark', desc: '专注暗色', swatch: { bg: '#0e131b', card: '#171f2b', accent: '#5b9df9' } },
  { id: 'mint', name: '薄荷绿', en: 'Mint', desc: '清爽自然', swatch: { bg: '#eaf8f2', card: '#ffffff', accent: '#0ea371' } },
  { id: 'warm', name: '暖色', en: 'Warm', desc: '温暖柔和', swatch: { bg: '#faf1e6', card: '#fffaf3', accent: '#d96f36' } },
]
