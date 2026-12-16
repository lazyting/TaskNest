<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import type { ThemeName } from '@/types/settings'
import { THEME_OPTIONS } from '@/types/settings'
import { api } from '@/api'
import { useSettingsStore } from '@/stores/settingsStore'
import { formatPercent } from '@/utils/format'
import { toast, toastError } from '@/utils/toast'
import AppIcon from '@/components/AppIcon.vue'
import ConfirmDialog from '@/components/ConfirmDialog.vue'

const settings = useSettingsStore()

const opacityLocal = ref(settings.opacity)
const busyWidget = ref(false)
const exitConfirm = ref(false)
let opacityTimer: number | undefined

watch(
  () => settings.opacity,
  (v) => {
    opacityLocal.value = v
  },
)

onMounted(async () => {
  opacityLocal.value = settings.opacity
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

async function confirmExit() {
  try {
    await api.exitApp()
  } catch (e) {
    toastError(e, '退出程序失败')
  }
}
</script>

<template>
  <section class="view settings-view">
    <div class="view-toolbar">
      <div class="view-subtitle">主题、桌面窗口、开机启动与数据位置</div>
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

    <!-- 数据位置 -->
    <div class="card">
      <div class="section-title"><AppIcon name="info" :size="15" />数据位置</div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-name">数据保存在安装目录中</div>
          <div class="setting-desc">
            所有任务、执行记录与设置都保存在本地 SQLite 文件 todo.db 中，无网络依赖。数据文件位于程序所在目录，即安装时在安装程序中选定的安装目录，安装完成后全部数据都会写入该目录。
          </div>
        </div>
      </div>
      <div class="db-path" title="数据目录">{{ settings.dataDir || '加载中…' }}</div>
    </div>

    <!-- 关于 -->
    <div class="card about-card">
      <div class="about-logo"><AppIcon name="today" :size="20" /></div>
      <div class="about-text">
        <div class="about-name">待办清单 <span class="about-version">v0.1.0</span></div>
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
