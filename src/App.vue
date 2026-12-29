<script setup lang="ts">
import { onMounted, onUnmounted } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import WidgetApp from '@/windows/WidgetApp.vue'
import MainApp from '@/windows/MainApp.vue'
import ToastHost from '@/components/ToastHost.vue'
import { useSettingsStore } from '@/stores/settingsStore'
import { useTaskStore } from '@/stores/taskStore'
import { useWindowStore } from '@/stores/windowStore'
import type { AppSettings, ThemeName } from '@/types/settings'

/** 同一份前端资源根据窗口 label 渲染悬浮组件或完整管理窗口 */
function resolveWindowLabel(): string {
  if (isTauri()) {
    try {
      return getCurrentWindow().label
    } catch {
      /* 忽略，回退到 main */
    }
  }
  const q = new URLSearchParams(window.location.search).get('window')
  if (q === 'widget') return 'widget'
  return 'main'
}

const label = resolveWindowLabel()
document.documentElement.dataset.window = label

const settings = useSettingsStore()
const tasks = useTaskStore()
const win = useWindowStore()
const unlisteners: UnlistenFn[] = []
let tickTimer: number | undefined

onMounted(async () => {
  await settings.load()
  await settings.loadBackgroundImage()
  await win.init(label)

  // 轻量前端时钟：只用于刷新逾期时长展示和检测跨天/到期，不轮询数据库
  tickTimer = window.setInterval(() => tasks.tickClock(), 15000)

  if (!isTauri()) return
  try {
    unlisteners.push(await listen<AppSettings>('settings:changed', (e) => settings.applySettings(e.payload)))
    // 背景图文件被替换/删除时刷新（文件名可能不变）
    unlisteners.push(await listen('background:changed', () => void settings.loadBackgroundImage()))
    unlisteners.push(await listen<ThemeName>('theme:changed', (e) => settings.applyTheme(e.payload)))
    unlisteners.push(await listen<boolean>('lock:changed', (e) => settings.applyLock(e.payload)))
    for (const evt of ['task:created', 'task:updated', 'task:completed', 'task:deleted']) {
      unlisteners.push(await listen(evt, () => tasks.scheduleRefresh()))
    }
  } catch (e) {
    console.error('注册事件监听失败', e)
  }
})

onUnmounted(() => {
  unlisteners.forEach((u) => u())
  window.clearInterval(tickTimer)
})
</script>

<template>
  <WidgetApp v-if="label === 'widget'" />
  <MainApp v-else />
  <ToastHost />
</template>
