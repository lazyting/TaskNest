<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import type { BackgroundFit, ThemeName } from '@/types/settings'
import { THEME_OPTIONS } from '@/types/settings'
import { api } from '@/api'
import { useSettingsStore } from '@/stores/settingsStore'
import { formatPercent } from '@/utils/format'
import { readImageAsDataUrl } from '@/utils/image'
import { toast, toastError } from '@/utils/toast'
import AppIcon from '@/components/AppIcon.vue'
import ConfirmDialog from '@/components/ConfirmDialog.vue'
import SeqBadge from '@/components/SeqBadge.vue'

const settings = useSettingsStore()

const opacityLocal = ref(settings.opacity)
const busyWidget = ref(false)
const exitConfirm = ref(false)
let opacityTimer: number | undefined

// ---------- 自定义背景图 ----------
const bgFileInput = ref<HTMLInputElement | null>(null)
const bgBusy = ref(false)
const bgOpacityLocal = ref(settings.backgroundOpacity)
const bgDimLocal = ref(settings.backgroundDim)
let bgOpacityTimer: number | undefined
let bgDimTimer: number | undefined

// ---------- MCP 服务 ----------
const mcpBusy = ref(false)
const mcpTokenBusy = ref(false)
const mcpPortLocal = ref(String(settings.mcpPort))

const reminderBusy = ref(false)
const showTestReminder = ref(import.meta.env.DEV)
const testReminderBusy = ref(false)
let versionClicks = 0
let versionClickTimer: number | undefined

watch(
  () => settings.opacity,
  (v) => {
    opacityLocal.value = v
  },
)
watch(
  () => settings.backgroundOpacity,
  (v) => {
    bgOpacityLocal.value = v
  },
)
watch(
  () => settings.backgroundDim,
  (v) => {
    bgDimLocal.value = v
  },
)
watch(
  () => settings.mcpPort,
  (v) => {
    mcpPortLocal.value = String(v)
  },
)

const mcpEndpoint = computed(() => `http://127.0.0.1:${settings.mcpPort}/mcp`)
const mcpClaudeCodeCommand = computed(
  () =>
    `claude mcp add --transport http tasknest ${mcpEndpoint.value} --header "Authorization: Bearer ${settings.mcpToken}"`,
)
const mcpJsonSnippet = computed(() =>
  JSON.stringify(
    {
      mcpServers: {
        tasknest: {
          type: 'http',
          url: mcpEndpoint.value,
          headers: { Authorization: `Bearer ${settings.mcpToken}` },
        },
      },
    },
    null,
    2,
  ),
)

onMounted(async () => {
  opacityLocal.value = settings.opacity
  bgOpacityLocal.value = settings.backgroundOpacity
  bgDimLocal.value = settings.backgroundDim
  mcpPortLocal.value = String(settings.mcpPort)
  try {
    await settings.loadDataDir()
  } catch (e) {
    toastError(e, '加载数据位置失败')
  }
})

async function selectTheme(theme: ThemeName) {
  if (settings.locked || theme === settings.theme) return
  try {
    await settings.setTheme(theme)
  } catch (e) {
    toastError(e, '切换主题失败')
  }
}

async function toggleTop() {
  if (settings.locked) return
  try {
    await settings.setAlwaysOnTop(!settings.alwaysOnTop)
  } catch (e) {
    toastError(e, '设置窗口置顶失败')
  }
}

async function toggleWidget() {
  if (settings.locked || busyWidget.value) return
  busyWidget.value = true
  try {
    if (settings.widgetEnabled) await api.hideWidget()
    else await api.openWidget()
  } catch (e) {
    toastError(e, '切换桌面组件失败')
  } finally {
    busyWidget.value = false
  }
}

async function toggleAutostart() {
  if (settings.locked) return
  try {
    await settings.setAutostart(!settings.autostart)
    toast(settings.autostart ? '已开启开机启动' : '已关闭开机启动', 'success')
  } catch (e) {
    toastError(e, '设置开机启动失败')
  }
}

function onOpacityInput(e: Event) {
  const v = Number((e.target as HTMLInputElement).value) / 100
  opacityLocal.value = v
  settings.applyOpacityPreview(v)
  window.clearTimeout(opacityTimer)
  opacityTimer = window.setTimeout(async () => {
    try {
      await settings.setOpacity(v)
    } catch (err) {
      toastError(err, '设置透明度失败')
    }
  }, 200)
}

// ---------- 自定义背景图操作 ----------
function pickBackground() {
  if (settings.locked || bgBusy.value) return
  bgFileInput.value?.click()
}

async function onBackgroundFile(e: Event) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file || settings.locked || bgBusy.value) return
  bgBusy.value = true
  try {
    const dataUrl = await readImageAsDataUrl(file)
    await settings.saveBackgroundImage(dataUrl)
    toast('背景图已更新', 'success')
  } catch (err) {
    toastError(err, '设置背景图失败')
  } finally {
    bgBusy.value = false
  }
}

async function removeBackground() {
  if (settings.locked || bgBusy.value) return
  bgBusy.value = true
  try {
    await settings.removeBackgroundImage()
    toast('已移除背景图', 'success')
  } catch (err) {
    toastError(err, '移除背景图失败')
  } finally {
    bgBusy.value = false
  }
}

async function selectBackgroundFit(fit: BackgroundFit) {
  if (settings.locked || fit === settings.backgroundFit) return
  try {
    await settings.setBackgroundFit(fit)
  } catch (e) {
    toastError(e, '设置背景图适应方式失败')
  }
}

async function toggleBackgroundWidget() {
  if (settings.locked) return
  try {
    await settings.setBackgroundWidget(!settings.backgroundWidget)
  } catch (e) {
    toastError(e, '设置悬浮组件背景图失败')
  }
}

function onBgOpacityInput(e: Event) {
  const v = Number((e.target as HTMLInputElement).value) / 100
  bgOpacityLocal.value = v
  settings.applyBackgroundPreview({ backgroundOpacity: v })
  window.clearTimeout(bgOpacityTimer)
  bgOpacityTimer = window.setTimeout(async () => {
    try {
      await settings.setBackgroundOpacity(v)
    } catch (err) {
      toastError(err, '设置背景图不透明度失败')
    }
  }, 200)
}

function onBgDimInput(e: Event) {
  const v = Number((e.target as HTMLInputElement).value) / 100
  bgDimLocal.value = v
  settings.applyBackgroundPreview({ backgroundDim: v })
  window.clearTimeout(bgDimTimer)
  bgDimTimer = window.setTimeout(async () => {
    try {
      await settings.setBackgroundDim(v)
    } catch (err) {
      toastError(err, '设置背景遮罩浓度失败')
    }
  }, 200)
}

// ---------- 序号颜色 ----------
interface SeqRule {
  seq: number
  seqInput: string
  color: string
}

const seqRules = ref<SeqRule[]>([])
const themeAccent = computed(
  () => THEME_OPTIONS.find((t) => t.id === settings.theme)?.swatch.accent ?? '#3b82f6',
)
// 原生取色器需要具体色值：未自定义默认色时显示当前主题强调色
const defaultSeqColorValue = computed(() => settings.seqColor || themeAccent.value)

function syncSeqRules() {
  seqRules.value = Object.entries(settings.seqColors ?? {})
    .map(([key, color]) => ({ seq: Number(key), color }))
    .filter((r) => Number.isSafeInteger(r.seq) && r.seq >= 1)
    .sort((a, b) => a.seq - b.seq)
    .map((r) => ({ seq: r.seq, seqInput: String(r.seq), color: r.color }))
}
watch(() => settings.seqColors, syncSeqRules, { immediate: true })

function seqRulesToMap(rules: SeqRule[]): Record<string, string> {
  const map: Record<string, string> = {}
  for (const rule of rules) map[String(rule.seq)] = rule.color
  return map
}

async function persistSeqRules(rules: SeqRule[]) {
  try {
    await settings.setSeqColors(seqRulesToMap(rules))
  } catch (e) {
    toastError(e, '保存序号颜色失败')
    syncSeqRules()
  }
}

async function onDefaultSeqColorChange(e: Event) {
  if (settings.locked) return
  const input = e.target as HTMLInputElement
  try {
    await settings.setSeqColor(input.value.toLowerCase())
  } catch (err) {
    input.value = defaultSeqColorValue.value
    toastError(err, '保存序号颜色失败')
  }
}

async function followThemeSeqColor() {
  if (settings.locked) return
  try {
    await settings.setSeqColor('')
  } catch (e) {
    toastError(e, '恢复默认序号颜色失败')
  }
}

function addSeqRule() {
  if (settings.locked) return
  const used = new Set(seqRules.value.map((r) => r.seq))
  let seq = 1
  while (used.has(seq)) seq += 1
  const next = [
    ...seqRules.value.map((r) => ({ ...r })),
    { seq, seqInput: String(seq), color: settings.seqColor || themeAccent.value },
  ].sort((a, b) => a.seq - b.seq)
  void persistSeqRules(next)
}

function onRuleSeqChange(index: number, e: Event) {
  const input = e.target as HTMLInputElement
  const current = seqRules.value[index]
  if (!current) return
  if (settings.locked) {
    input.value = current.seqInput
    return
  }
  const raw = input.value.trim()
  const seq = Number(raw)
  if (!/^\d+$/.test(raw) || !Number.isSafeInteger(seq) || seq < 1) {
    toast('序号需为大于 0 的整数', 'error')
    input.value = current.seqInput
    return
  }
  if (seqRules.value.some((r, i) => i !== index && r.seq === seq)) {
    toast(`序号 ${seq} 已配置颜色`, 'error')
    input.value = current.seqInput
    return
  }
  if (seq === current.seq) {
    input.value = String(seq)
    return
  }
  const next = seqRules.value
    .map((r, i) => (i === index ? { ...r, seq, seqInput: String(seq) } : { ...r }))
    .sort((a, b) => a.seq - b.seq)
  void persistSeqRules(next)
}

function onRuleColorChange(index: number, e: Event) {
  if (settings.locked) {
    syncSeqRules()
    return
  }
  if (!seqRules.value[index]) return
  const color = (e.target as HTMLInputElement).value.toLowerCase()
  const next = seqRules.value.map((r, i) => (i === index ? { ...r, color } : { ...r }))
  void persistSeqRules(next)
}

function removeSeqRule(index: number) {
  if (settings.locked) return
  const next = seqRules.value.filter((_, i) => i !== index).map((r) => ({ ...r }))
  void persistSeqRules(next)
}

// ---------- MCP 服务操作 ----------
async function toggleMcp() {
  if (settings.locked || mcpBusy.value) return
  mcpBusy.value = true
  try {
    await settings.setMcpEnabled(!settings.mcpEnabled)
    toast(settings.mcpEnabled ? 'MCP 服务已开启，正在监听 127.0.0.1' : 'MCP 服务已关闭', 'success')
  } catch (e) {
    toastError(e, '切换 MCP 服务失败')
  } finally {
    mcpBusy.value = false
  }
}

async function saveMcpPort() {
  if (settings.locked) return
  const port = Number(mcpPortLocal.value)
  if (!Number.isInteger(port) || port < 1024 || port > 65535) {
    mcpPortLocal.value = String(settings.mcpPort)
    toast('端口需为 1024 到 65535 之间的整数', 'error')
    return
  }
  if (port === settings.mcpPort) return
  try {
    await settings.setMcpPort(port)
    toast(settings.mcpEnabled ? 'MCP 端口已更新并重启服务' : 'MCP 端口已保存', 'success')
  } catch (e) {
    mcpPortLocal.value = String(settings.mcpPort)
    toastError(e, '设置 MCP 端口失败')
  }
}

async function regenerateToken() {
  if (settings.locked || mcpTokenBusy.value) return
  mcpTokenBusy.value = true
  try {
    await settings.regenerateMcpToken()
    toast('已重新生成访问令牌，旧令牌立即失效', 'success')
  } catch (e) {
    toastError(e, '重新生成令牌失败')
  } finally {
    mcpTokenBusy.value = false
  }
}

async function copyText(text: string, label: string) {
  try {
    await navigator.clipboard.writeText(text)
    toast(`已复制${label}`, 'success', 1800)
    return
  } catch {
    /* 回退到 execCommand */
  }
  try {
    const ta = document.createElement('textarea')
    ta.value = text
    ta.style.position = 'fixed'
    ta.style.opacity = '0'
    document.body.appendChild(ta)
    ta.select()
    document.execCommand('copy')
    ta.remove()
    toast(`已复制${label}`, 'success', 1800)
  } catch {
    toast('复制失败，请手动选择文本复制', 'error')
  }
}

async function confirmExit() {
  try {
    await api.exitApp()
  } catch (e) {
    toastError(e, '退出程序失败')
  }
}

async function saveReminderSettings(patch: { reminderPopup?: boolean; reminderSystemNotify?: boolean }) {
  if (settings.locked || reminderBusy.value) return
  const nextPopup = patch.reminderPopup ?? settings.reminderPopup
  const nextNotify = patch.reminderSystemNotify ?? settings.reminderSystemNotify
  if (!nextPopup && !nextNotify) {
    toast('至少需要开启一种提醒方式', 'error')
    return
  }
  reminderBusy.value = true
  try {
    const updated = await api.saveAppSettings(patch)
    settings.applySettings(updated)
  } catch (e) {
    await settings.load()
    toastError(e, '保存提醒设置失败')
  } finally {
    reminderBusy.value = false
  }
}

function toggleReminderPopup() {
  if (settings.locked || reminderBusy.value) return
  void saveReminderSettings({ reminderPopup: !settings.reminderPopup })
}

function toggleReminderNotify() {
  if (settings.locked || reminderBusy.value) return
  void saveReminderSettings({ reminderSystemNotify: !settings.reminderSystemNotify })
}

async function sendTestReminder() {
  if (testReminderBusy.value) return
  testReminderBusy.value = true
  try {
    await api.sendTestReminder()
    toast('已发送测试提醒', 'success')
  } catch (e) {
    toastError(e, '发送测试提醒失败')
  } finally {
    testReminderBusy.value = false
  }
}

function onVersionClick() {
  if (showTestReminder.value) return
  versionClicks += 1
  window.clearTimeout(versionClickTimer)
  versionClickTimer = window.setTimeout(() => {
    versionClicks = 0
  }, 1500)
  if (versionClicks >= 5) {
    versionClicks = 0
    window.clearTimeout(versionClickTimer)
    showTestReminder.value = true
    toast('测试提醒入口已开启', 'success')
  }
}
</script>

<template>
  <section class="view settings-view">
    <div class="view-toolbar">
      <div class="view-subtitle">主题与背景图、桌面窗口、MCP 服务与数据位置</div>
    </div>

    <!-- 外观主题 -->
    <div class="card">
      <div class="section-title"><AppIcon name="drop" :size="15" />外观主题</div>
      <p class="section-desc">两个窗口共用同一套主题配置，切换后立即同步生效。</p>
      <div class="theme-grid">
        <button
          v-for="t in THEME_OPTIONS"
          :key="t.id"
          type="button"
          class="theme-card"
          :class="{ active: settings.theme === t.id }"
          :disabled="settings.locked"
          :aria-pressed="settings.theme === t.id"
          @click="selectTheme(t.id)"
        >
          <div class="theme-preview" :style="{ background: t.swatch.bg }">
            <div class="preview-card" :style="{ background: t.swatch.card }">
              <span class="preview-dot" :style="{ background: t.swatch.accent }"></span>
              <span class="preview-line" :style="{ background: t.swatch.bg }"></span>
            </div>
            <div class="preview-bar" :style="{ background: t.swatch.accent }"></div>
          </div>
          <div class="theme-info">
            <div class="theme-name">
              {{ t.name }}
              <span class="theme-en">{{ t.en }}</span>
            </div>
            <div class="theme-desc">{{ t.desc }}</div>
          </div>
          <span v-if="settings.theme === t.id" class="theme-check"><AppIcon name="check" :size="13" /></span>
        </button>
      </div>

      <!-- 自定义背景图 -->
      <div class="bg-editor">
        <div class="bg-preview" :class="{ empty: !settings.backgroundUrl }">
          <img v-if="settings.backgroundUrl" :src="settings.backgroundUrl" alt="自定义背景图预览" />
          <span v-else>未设置背景图</span>
        </div>
        <div class="bg-controls">
          <div class="bg-actions">
            <input
              ref="bgFileInput"
              class="file-hidden"
              type="file"
              accept="image/png,image/jpeg,image/webp,image/bmp"
              tabindex="-1"
              @change="onBackgroundFile"
            />
            <button
              class="btn btn-primary btn-sm"
              type="button"
              :disabled="settings.locked || bgBusy"
              @click="pickBackground"
            >
              <AppIcon name="drop" :size="14" />{{
                bgBusy ? '处理中…' : settings.backgroundImage ? '更换图片' : '选择图片'
              }}
            </button>
            <button
              v-if="settings.backgroundImage"
              class="btn btn-ghost btn-sm"
              type="button"
              :disabled="settings.locked || bgBusy"
              @click="removeBackground"
            >
              <AppIcon name="trash" :size="14" />移除
            </button>
          </div>
          <p class="field-hint bg-hint">
            支持 PNG / JPG / WebP / BMP（≤ 8 MB；带透明通道的 PNG / WebP 透明区域在主窗口露出主题底色，在悬浮组件透出桌面）；超大图片会自动缩放到 2560px 以内。图片保存在数据目录的 backgrounds/ 中，不写入数据库。
          </p>
          <template v-if="settings.backgroundImage">
            <div class="bg-option-row">
              <span class="bg-option-label">适应方式</span>
              <div class="segmented" role="group" aria-label="背景图适应方式">
                <button
                  type="button"
                  class="segmented-btn"
                  :class="{ active: settings.backgroundFit === 'cover' }"
                  :disabled="settings.locked"
                  @click="selectBackgroundFit('cover')"
                >
                  铺满
                </button>
                <button
                  type="button"
                  class="segmented-btn"
                  :class="{ active: settings.backgroundFit === 'contain' }"
                  :disabled="settings.locked"
                  @click="selectBackgroundFit('contain')"
                >
                  适应
                </button>
              </div>
              <span class="bg-option-gap"></span>
              <span class="bg-option-label">悬浮组件显示</span>
              <button
                class="switch"
                :class="{ on: settings.backgroundWidget }"
                type="button"
                role="switch"
                :aria-checked="settings.backgroundWidget"
                :disabled="settings.locked"
                @click="toggleBackgroundWidget"
              >
                <span class="switch-thumb"></span>
              </button>
            </div>
            <div class="bg-slider-row">
              <span class="bg-option-label">背景图不透明度</span>
              <div class="opacity-control">
                <span class="opacity-bound">0%</span>
                <input
                  class="slider"
                  type="range"
                  min="0"
                  max="100"
                  step="1"
                  :value="Math.round(bgOpacityLocal * 100)"
                  :disabled="settings.locked"
                  aria-label="背景图不透明度"
                  @input="onBgOpacityInput"
                />
                <span class="opacity-bound">100%</span>
                <span class="opacity-value">{{ formatPercent(bgOpacityLocal) }}</span>
              </div>
            </div>
            <div class="bg-slider-row">
              <span class="bg-option-label">主题色遮罩</span>
              <div class="opacity-control">
                <span class="opacity-bound">0%</span>
                <input
                  class="slider"
                  type="range"
                  min="0"
                  max="90"
                  step="1"
                  :value="Math.round(bgDimLocal * 100)"
                  :disabled="settings.locked"
                  aria-label="背景遮罩浓度"
                  @input="onBgDimInput"
                />
                <span class="opacity-bound">90%</span>
                <span class="opacity-value">{{ formatPercent(bgDimLocal) }}</span>
              </div>
            </div>
          </template>
        </div>
      </div>

      <!-- 序号颜色（紧凑内联，按序号数字全局生效） -->
      <div class="seq-color-panel">
        <div class="seq-color-row">
          <span class="seq-color-title">序号颜色</span>
          <label class="seq-default" :title="`默认序号颜色（${settings.seqColor ? '自定义' : '跟随主题强调色'}）`">
            <input
              class="seq-color-input"
              type="color"
              :value="defaultSeqColorValue"
              :disabled="settings.locked"
              aria-label="默认序号颜色"
              @change="onDefaultSeqColorChange"
            />
            <span>默认</span>
          </label>
          <button
            v-if="settings.seqColor"
            class="seq-link-btn"
            type="button"
            :disabled="settings.locked"
            @click="followThemeSeqColor"
          >
            跟随主题
          </button>
          <span class="seq-color-sep" aria-hidden="true"></span>
          <div class="seq-rules">
            <span v-for="(rule, index) in seqRules" :key="rule.seq" class="seq-rule-pill">
              <input
                class="seq-rule-seq"
                type="text"
                inputmode="numeric"
                autocomplete="off"
                :value="rule.seqInput"
                :disabled="settings.locked"
                :aria-label="`序号 ${rule.seq}`"
                :title="'序号（任意正整数）'"
                @change="onRuleSeqChange(index, $event)"
              />
              <span class="seq-rule-unit">号</span>
              <input
                class="seq-color-input small"
                type="color"
                :value="rule.color"
                :disabled="settings.locked"
                :aria-label="`序号 ${rule.seq} 的颜色`"
                @change="onRuleColorChange(index, $event)"
              />
              <span class="seq-rule-preview" aria-hidden="true"><SeqBadge :value="rule.seq" /></span>
              <button
                class="seq-rule-remove"
                type="button"
                title="删除该序号颜色"
                :disabled="settings.locked"
                @click="removeSeqRule(index)"
              >
                <AppIcon name="x" :size="11" />
              </button>
            </span>
            <button
              class="btn btn-ghost seq-add-btn"
              type="button"
              :disabled="settings.locked"
              @click="addSeqRule"
            >
              <AppIcon name="plus" :size="12" />添加序号
            </button>
          </div>
        </div>
        <p class="seq-color-hint">
          按序号数字全局生效；未单独设置的序号（含任意大序号）用默认色，已完成 / 已取消 / 终态不显示序号。
        </p>
      </div>
    </div>

    <!-- 桌面窗口 -->
    <div class="card">
      <div class="section-title"><AppIcon name="pin" :size="15" />桌面窗口</div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-name">窗口置顶</div>
          <div class="setting-desc">开启后桌面悬浮组件始终显示在普通窗口上方。</div>
        </div>
        <button
          class="switch"
          :class="{ on: settings.alwaysOnTop }"
          type="button"
          role="switch"
          :aria-checked="settings.alwaysOnTop"
          :disabled="settings.locked"
          @click="toggleTop"
        >
          <span class="switch-thumb"></span>
        </button>
      </div>

      <div class="setting-row column">
        <div class="setting-info full">
          <div class="setting-name">悬浮组件透明度</div>
          <div class="setting-desc">
            0% ～ 100% 可调。0% 时整个悬浮框的背景、边框与阴影完全透明，可直接看到屏幕下层内容，仅保留文字；文字始终保持不透明以保证可读。
          </div>
        </div>
        <div class="opacity-control">
          <span class="opacity-bound">0%</span>
          <input
            class="slider"
            type="range"
            min="0"
            max="100"
            step="1"
            :value="Math.round(opacityLocal * 100)"
            :disabled="settings.locked"
            aria-label="悬浮组件透明度"
            @input="onOpacityInput"
          />
          <span class="opacity-bound">100%</span>
          <span class="opacity-value">{{ formatPercent(opacityLocal) }}</span>
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-name">显示桌面组件</div>
          <div class="setting-desc">在桌面上显示/隐藏常驻悬浮小组件。关闭主窗口不会退出程序，组件可继续运行。</div>
        </div>
        <button
          class="switch"
          :class="{ on: settings.widgetEnabled }"
          type="button"
          role="switch"
          :aria-checked="settings.widgetEnabled"
          :disabled="settings.locked || busyWidget"
          @click="toggleWidget"
        >
          <span class="switch-thumb"></span>
        </button>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-name">锁定状态</div>
          <div class="setting-desc">锁定后显示透明遮罩：内容清晰可见但禁止新增、编辑、删除、完成/取消任务及修改业务设置，只保留解锁按钮；悬浮组件仍可拖动。</div>
        </div>
        <span class="tag" :class="settings.locked ? 'tone-warning' : 'tone-success'">
          {{ settings.locked ? '已锁定' : '未锁定' }}
        </span>
      </div>

      <p class="hint-line">
        <AppIcon name="info" :size="13" />
        悬浮组件位置与尺寸会自动保存；拖动组件顶部标题区域可移动窗口，拖动窗口边缘可调整大小。
      </p>
    </div>

    <!-- 系统 -->
    <div class="card">
      <div class="section-title"><AppIcon name="settings" :size="15" />系统</div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-name">开机启动</div>
          <div class="setting-desc">登录系统后自动启动待办清单（Windows 使用启动项，macOS 使用登录启动项）。</div>
        </div>
        <button
          class="switch"
          :class="{ on: settings.autostart }"
          type="button"
          role="switch"
          :aria-checked="settings.autostart"
          :disabled="settings.locked"
          @click="toggleAutostart"
        >
          <span class="switch-thumb"></span>
        </button>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-name">退出程序</div>
          <div class="setting-desc">完全退出应用（关闭主窗口只是隐藏到系统托盘）。</div>
        </div>
        <button class="btn btn-ghost btn-sm" type="button" :disabled="settings.locked" @click="exitConfirm = true">
          <AppIcon name="exit" :size="14" />退出程序
        </button>
      </div>
    </div>


    <!-- MCP 服务 -->
    <div class="card">
      <div class="section-title"><AppIcon name="settings" :size="15" />MCP 服务</div>
      <p class="section-desc">
        开启后，本机 AI 助手（Claude Desktop / Claude Code 等 MCP 客户端）可以读取并操作本应用的待办、周期任务、问题跟进与想法清单。服务仅绑定 127.0.0.1，且必须携带访问令牌；关闭时完全不监听端口。
      </p>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-name">开启 MCP 服务</div>
          <div class="setting-desc">
            通过 MCP（Streamable HTTP）提供与界面一致的任务（含无日期待办与一层子项）、问题跟进 / 想法清单的查询、新建、修改、完成、取消、删除及周期任务管理能力；应用处于锁定状态时会拒绝写入。
          </div>
        </div>
        <button
          class="switch"
          :class="{ on: settings.mcpEnabled }"
          type="button"
          role="switch"
          :aria-checked="settings.mcpEnabled"
          :disabled="settings.locked || mcpBusy"
          @click="toggleMcp"
        >
          <span class="switch-thumb"></span>
        </button>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-name">监听端口</div>
          <div class="setting-desc">仅监听本机回环地址 127.0.0.1；开启状态下修改端口会立即重启服务。</div>
        </div>
        <div class="mcp-port">
          <input
            v-model="mcpPortLocal"
            class="input"
            type="number"
            min="1024"
            max="65535"
            :disabled="settings.locked"
            aria-label="MCP 端口"
            @change="saveMcpPort"
            @keydown.enter.prevent="saveMcpPort"
          />
        </div>
      </div>

      <template v-if="settings.mcpEnabled">
        <div class="mcp-block">
          <div class="mcp-line">
            <span class="mcp-label">服务地址</span>
            <code class="code-block">{{ mcpEndpoint }}</code>
            <button class="btn btn-ghost btn-sm" type="button" @click="copyText(mcpEndpoint, '服务地址')">
              复制
            </button>
          </div>
          <div class="mcp-line">
            <span class="mcp-label">访问令牌</span>
            <code class="code-block token">{{ settings.mcpToken }}</code>
            <button class="btn btn-ghost btn-sm" type="button" @click="copyText(settings.mcpToken, '访问令牌')">
              复制
            </button>
            <button
              class="btn btn-ghost btn-sm"
              type="button"
              :disabled="settings.locked || mcpTokenBusy"
              @click="regenerateToken"
            >
              <AppIcon name="repeat" :size="13" />重新生成
            </button>
          </div>
          <div class="mcp-snippet">
            <div class="mcp-snippet-head">
              <span class="mcp-label">Claude Code 接入命令</span>
              <button
                class="btn btn-ghost btn-sm"
                type="button"
                @click="copyText(mcpClaudeCodeCommand, '接入命令')"
              >
                复制
              </button>
            </div>
            <code class="code-block pre">{{ mcpClaudeCodeCommand }}</code>
          </div>
          <div class="mcp-snippet">
            <div class="mcp-snippet-head">
              <span class="mcp-label">通用 JSON 配置（请求头携带 Authorization）</span>
              <button class="btn btn-ghost btn-sm" type="button" @click="copyText(mcpJsonSnippet, 'JSON 配置')">
                复制
              </button>
            </div>
            <code class="code-block pre">{{ mcpJsonSnippet }}</code>
          </div>
          <p class="field-hint">
            鉴权支持 <code>Authorization: Bearer &lt;令牌&gt;</code> 请求头或 <code>?token=&lt;令牌&gt;</code> 查询参数；服务不接受携带浏览器 Origin 的请求。关闭主窗口不影响 MCP 服务，完全退出程序后停止。
          </p>
        </div>
      </template>
    </div>

    <div class="card">
      <div class="section-title"><AppIcon name="clock" :size="15" />提醒</div>
      <p class="section-desc">
        多条同一时间到点的提醒会合并为一次提醒卡片与一条通知；提醒需要程序保持运行，可在「系统」中开启开机启动。
      </p>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-name">桌面组件提醒</div>
          <div class="setting-desc">到点后打开桌面组件并抖动，显示提醒卡片，可直接完成、稍后提醒或忽略。</div>
        </div>
        <button
          class="switch"
          :class="{ on: settings.reminderPopup }"
          type="button"
          role="switch"
          :aria-checked="settings.reminderPopup"
          :disabled="settings.locked || reminderBusy"
          @click="toggleReminderPopup"
        >
          <span class="switch-thumb"></span>
        </button>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-name">系统通知</div>
          <div class="setting-desc">通过操作系统通知中心发送提醒（当前支持 Windows）。</div>
        </div>
        <button
          class="switch"
          :class="{ on: settings.reminderSystemNotify }"
          type="button"
          role="switch"
          :aria-checked="settings.reminderSystemNotify"
          :disabled="settings.locked || reminderBusy"
          @click="toggleReminderNotify"
        >
          <span class="switch-thumb"></span>
        </button>
      </div>

      <div v-if="showTestReminder" class="setting-row">
        <div class="setting-info">
          <div class="setting-name">测试提醒</div>
          <div class="setting-desc">立即发送一条示例提醒，检查桌面组件的抖动提醒与系统通知是否正常。</div>
        </div>
        <button
          class="btn btn-ghost btn-sm"
          type="button"
          :disabled="testReminderBusy"
          @click="sendTestReminder"
        >
          <AppIcon name="clock" :size="14" />{{ testReminderBusy ? '发送中…' : '发送测试提醒' }}
        </button>
      </div>
    </div>

    <!-- 数据位置 -->
    <div class="card">
      <div class="section-title"><AppIcon name="info" :size="15" />数据位置</div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-name">数据保存在安装目录中</div>
          <div class="setting-desc">
            所有任务、执行记录、问题跟进 / 想法清单与设置都保存在本地 SQLite 文件 todo.db 中，无网络依赖。数据文件位于程序所在目录，即安装时在安装程序中选定的安装目录，安装完成后全部数据都会写入该目录。
          </div>
        </div>
      </div>
      <div class="db-path" title="数据目录">{{ settings.dataDir || '加载中…' }}</div>
    </div>

    <!-- 关于 -->
    <div class="card about-card">
      <div class="about-logo"><AppIcon name="today" :size="20" /></div>
      <div class="about-text">
        <div class="about-name">待办清单 <span class="about-version" @click="onVersionClick">v0.3.5</span></div>
        <div class="about-desc">
          轻量级、跨平台、本地运行的个人待办与周期任务管理工具 · Tauri 2 + Rust + Vue 3 + TypeScript + SQLite
        </div>
      </div>
    </div>

    <ConfirmDialog
      :open="exitConfirm"
      title="退出程序"
      message="确定退出待办清单吗？退出后桌面组件将不再显示，重新打开程序即可恢复。"
      confirm-text="退出程序"
      danger
      @cancel="exitConfirm = false"
      @confirm="confirmExit"
    />
  </section>
</template>

<style scoped>
.section-desc {
  margin: -6px 0 14px;
  font-size: 12.5px;
  color: var(--text-muted);
}
.theme-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  gap: 12px;
}
.theme-card {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 10px;
  border-radius: var(--radius-md);
  border: 2px solid var(--border);
  background: var(--bg-card);
  text-align: left;
  transition:
    border-color var(--transition),
    transform var(--transition),
    box-shadow var(--transition);
}
.theme-card:hover:not(:disabled) {
  border-color: var(--border-strong);
  transform: translateY(-1px);
}
.theme-card.active {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
}
.theme-preview {
  position: relative;
  height: 72px;
  border-radius: var(--radius-sm);
  overflow: hidden;
  border: 1px solid rgba(0, 0, 0, 0.06);
  padding: 12px 12px 0;
}
.preview-card {
  display: flex;
  flex-direction: column;
  gap: 6px;
  height: 100%;
  padding: 8px;
  border-radius: 6px 6px 0 0;
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.1);
}
.preview-dot {
  width: 18px;
  height: 6px;
  border-radius: 3px;
}
.preview-line {
  width: 70%;
  height: 5px;
  border-radius: 3px;
  opacity: 0.6;
}
.preview-bar {
  position: absolute;
  left: 12px;
  right: 12px;
  bottom: 10px;
  height: 5px;
  border-radius: 3px;
  opacity: 0.85;
}
.theme-info {
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding: 0 2px 2px;
}
.theme-name {
  font-size: 13.5px;
  font-weight: 700;
  color: var(--text);
  display: flex;
  align-items: baseline;
  gap: 6px;
}
.theme-en {
  font-size: 11px;
  font-weight: 500;
  color: var(--text-muted);
}
.theme-desc {
  font-size: 12px;
  color: var(--text-muted);
}
.theme-check {
  position: absolute;
  top: 16px;
  right: 16px;
  width: 22px;
  height: 22px;
  border-radius: 50%;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--accent);
  color: var(--accent-contrast);
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.2);
}

.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 14px 0;
  border-top: 1px solid var(--border);
}
.setting-row:first-of-type {
  border-top: none;
  padding-top: 4px;
}
.setting-row.column {
  flex-direction: column;
  align-items: stretch;
  gap: 12px;
}
.setting-info {
  min-width: 0;
}
.setting-name {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--text);
}
.setting-desc {
  margin-top: 2px;
  font-size: 12.5px;
  color: var(--text-muted);
  line-height: 1.5;
}
.opacity-control {
  display: flex;
  align-items: center;
  gap: 10px;
}
.opacity-bound {
  font-size: 11.5px;
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}
.opacity-value {
  min-width: 46px;
  text-align: right;
  font-size: 13px;
  font-weight: 700;
  color: var(--accent);
  font-variant-numeric: tabular-nums;
}
.slider {
  flex: 1;
  height: 6px;
  appearance: none;
  -webkit-appearance: none;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  outline: none;
  cursor: pointer;
}
.slider::-webkit-slider-thumb {
  appearance: none;
  -webkit-appearance: none;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--accent);
  border: 3px solid var(--bg-card);
  box-shadow: 0 1px 5px rgba(0, 0, 0, 0.28);
  cursor: pointer;
}
.slider:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
.hint-line {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin-top: 4px;
  padding: 10px 12px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  color: var(--text-muted);
  font-size: 12px;
  line-height: 1.5;
}
.db-path {
  padding: 10px 12px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--text-secondary);
  word-break: break-all;
  user-select: text;
}
.about-card {
  display: flex;
  align-items: center;
  gap: 14px;
}
.about-logo {
  width: 44px;
  height: 44px;
  border-radius: var(--radius-md);
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--accent-soft);
  color: var(--accent);
  flex-shrink: 0;
}
.about-name {
  font-size: 14.5px;
  font-weight: 700;
  color: var(--text);
}
.about-version {
  margin-left: 6px;
  font-size: 12px;
  font-weight: 500;
  color: var(--text-muted);
}
.about-desc {
  margin-top: 2px;
  font-size: 12px;
  color: var(--text-muted);
  line-height: 1.5;
}
</style>

<style scoped>
/* ---------- 自定义背景图 ---------- */
.bg-editor {
  display: flex;
  gap: 16px;
  margin-top: 18px;
  padding-top: 16px;
  border-top: 1px solid var(--border);
}
.bg-preview {
  position: relative;
  width: 180px;
  height: 108px;
  flex-shrink: 0;
  border-radius: var(--radius-sm);
  overflow: hidden;
  border: 1px solid var(--border);
  background: var(--bg-subtle);
  display: flex;
  align-items: center;
  justify-content: center;
}
.bg-preview img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.bg-preview.empty span {
  font-size: 12px;
  color: var(--text-muted);
}
.bg-controls {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.bg-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.file-hidden {
  display: none;
}
.bg-hint {
  margin: 0;
  font-size: 12px;
  line-height: 1.55;
  color: var(--text-muted);
}
.bg-option-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}
.bg-option-gap {
  width: 8px;
}
.bg-option-label {
  font-size: 12.5px;
  color: var(--text-secondary);
  font-weight: 500;
  white-space: nowrap;
}
.segmented {
  display: inline-flex;
  padding: 2px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
}
.segmented-btn {
  padding: 4px 12px;
  border-radius: 6px;
  font-size: 12.5px;
  color: var(--text-secondary);
  transition:
    background var(--transition),
    color var(--transition);
}
.segmented-btn.active {
  background: var(--accent);
  color: var(--accent-contrast);
  font-weight: 600;
}
.segmented-btn:disabled {
  cursor: not-allowed;
}
.bg-slider-row {
  display: flex;
  align-items: center;
  gap: 10px;
}
.bg-slider-row .opacity-control {
  flex: 1;
  min-width: 0;
}

/* ---------- 序号颜色（紧凑内联） ---------- */
.seq-color-panel {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-top: 14px;
  padding-top: 12px;
  border-top: 1px solid var(--border);
}
.seq-color-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px 8px;
}
.seq-color-title {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text-secondary);
  white-space: nowrap;
}
.seq-default {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 12px;
  color: var(--text-muted);
  cursor: pointer;
}
.seq-color-input {
  width: 26px;
  height: 26px;
  padding: 0;
  border: 1px solid var(--border-strong);
  border-radius: 7px;
  background: var(--bg-card);
  cursor: pointer;
  appearance: none;
  -webkit-appearance: none;
  overflow: hidden;
}
.seq-color-input::-webkit-color-swatch-wrapper {
  padding: 2px;
}
.seq-color-input::-webkit-color-swatch {
  border: none;
  border-radius: 4px;
}
.seq-color-input.small {
  width: 20px;
  height: 20px;
  border-radius: 6px;
}
.seq-color-input.small::-webkit-color-swatch-wrapper {
  padding: 1px;
}
.seq-color-input.small::-webkit-color-swatch {
  border-radius: 4px;
}
.seq-color-input:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
.seq-link-btn {
  padding: 0 4px;
  font-size: 12px;
  color: var(--accent);
  background: transparent;
  cursor: pointer;
}
.seq-link-btn:hover:not(:disabled) {
  text-decoration: underline;
}
.seq-link-btn:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
.seq-color-sep {
  width: 1px;
  height: 16px;
  background: var(--border);
}
.seq-rules {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  min-width: 0;
}
.seq-rule-pill {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 2px 4px 2px 5px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
}
.seq-rule-seq {
  width: auto;
  min-width: 26px;
  max-width: 96px;
  height: 22px;
  padding: 0 3px;
  border: 1px solid transparent;
  border-radius: 5px;
  background: transparent;
  color: var(--text);
  font-size: 12px;
  font-weight: 600;
  text-align: center;
  font-variant-numeric: tabular-nums;
  outline: none;
  field-sizing: content;
}
.seq-rule-seq:hover:not(:disabled),
.seq-rule-seq:focus {
  border-color: var(--border-strong);
  background: var(--bg-card);
}
.seq-rule-seq:focus {
  border-color: var(--accent);
}
.seq-rule-seq:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
.seq-rule-unit {
  font-size: 11.5px;
  color: var(--text-muted);
}
.seq-rule-preview {
  display: inline-flex;
  margin: 0 1px;
}
.seq-rule-remove {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  color: var(--text-muted);
  transition:
    background var(--transition),
    color var(--transition);
}
.seq-rule-remove:hover:not(:disabled) {
  background: var(--danger-soft);
  color: var(--danger);
}
.seq-rule-remove:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.seq-add-btn {
  height: 26px;
  padding: 0 8px;
  font-size: 12px;
  gap: 3px;
}
.seq-color-hint {
  margin: 0;
  font-size: 11.5px;
  line-height: 1.45;
  color: var(--text-muted);
}

/* ---------- MCP 服务 ---------- */
.mcp-port {
  width: 120px;
  flex-shrink: 0;
}
.mcp-port .input {
  height: 34px;
  text-align: center;
  font-variant-numeric: tabular-nums;
}
.mcp-block {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-top: 12px;
  border-top: 1px solid var(--border);
}
.mcp-line {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.mcp-label {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text-secondary);
  white-space: nowrap;
}
.code-block {
  flex: 1;
  min-width: 120px;
  padding: 7px 10px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--text);
  user-select: text;
  word-break: break-all;
  line-height: 1.5;
}
.code-block.token {
  color: var(--accent);
  font-weight: 600;
}
.code-block.pre {
  display: block;
  white-space: pre-wrap;
  flex: none;
}
.mcp-snippet {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.mcp-snippet-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
@media (max-width: 640px) {
  .bg-editor {
    flex-direction: column;
  }
  .bg-preview {
    width: 100%;
  }
}
</style>
