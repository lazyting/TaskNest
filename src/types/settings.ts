export type ThemeName = 'light' | 'dark' | 'mint' | 'warm'
export type BackgroundFit = 'cover' | 'contain'

export interface AppSettings {
  alwaysOnTop: boolean
  /** 悬浮组件透明度：0（背景完全透明，仅保留文字）~ 1 */
  opacity: number
  windowWidth: number
  windowHeight: number
  windowX: number | null
  windowY: number | null
  theme: ThemeName
  locked: boolean
  widgetEnabled: boolean
  autostart: boolean
  /** 自定义背景图文件名（未设置为 null） */
  backgroundImage: string | null
  /** 背景图不透明度：0 ~ 1 */
  backgroundOpacity: number
  /** 背景图主题色遮罩浓度：0 ~ 0.9 */
  backgroundDim: number
  /** 背景图适应方式 */
  backgroundFit: BackgroundFit
  /** 是否在悬浮组件中显示背景图 */
  backgroundWidget: boolean
  /** 本地 MCP 服务是否开启 */
  mcpEnabled: boolean
  /** 本地 MCP 服务端口（仅监听 127.0.0.1） */
  mcpPort: number
  /** MCP 访问令牌 */
  mcpToken: string
  /** 序号默认颜色（小写 #rrggbb）；空字符串表示跟随主题强调色 */
  seqColor: string
  /** 序号单独颜色规则：序号（正整数字符串）→ 小写 #rrggbb */
  seqColors: Record<string, string>
  /** 是否开启应用内提醒弹窗 */
  reminderPopup: boolean
  /** 是否开启系统通知 */
  reminderSystemNotify: boolean
}

export type SettingsPatch = Partial<AppSettings>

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
