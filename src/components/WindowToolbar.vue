<script setup lang="ts">
import { computed, ref } from 'vue'
import { api } from '@/api'
import { useSettingsStore } from '@/stores/settingsStore'
import { useTaskStore } from '@/stores/taskStore'
import { formatDateCN, todayStr } from '@/utils/format'
import { toastError } from '@/utils/toast'
import AppIcon from './AppIcon.vue'

const settings = useSettingsStore()
const store = useTaskStore()
const busy = ref(false)

const dateText = computed(() => formatDateCN(store.todayDate || todayStr()))

async function toggleLock() {
  if (busy.value) return
  busy.value = true
  try {
    await settings.setLocked(!settings.locked)
  } catch (e) {
    toastError(e, '切换锁定状态失败')
  } finally {
    busy.value = false
  }
}

async function togglePin() {
  try {
    const s = await api.setWindowTop('widget', !settings.alwaysOnTop)
    settings.applySettings(s)
  } catch (e) {
    toastError(e, '设置窗口置顶失败')
  }
}

async function openMain() {
  try {
    await api.openMainWindow()
  } catch (e) {
    toastError(e, '打开主窗口失败')
  }
}

async function hideWidget() {
  try {
    await api.hideWidget()
  } catch (e) {
    toastError(e, '隐藏桌面组件失败')
  }
}
</script>

<template>
  <header class="widget-header" data-tauri-drag-region>
    <div class="widget-heading" data-tauri-drag-region>
      <span class="widget-date" data-tauri-drag-region>{{ dateText }}</span>
      <span class="widget-sub" data-tauri-drag-region>今日待办</span>
    </div>
    <div class="widget-tools">
      <button
        class="icon-btn"
        :class="{ active: settings.alwaysOnTop }"
        type="button"
        :title="settings.alwaysOnTop ? '取消置顶' : '窗口置顶'"
        @click="togglePin"
      >
        <AppIcon name="pin" :size="15" />
      </button>
      <button
        class="icon-btn"
        type="button"
        :title="settings.locked ? '解锁' : '锁定'"
        @click="toggleLock"
      >
        <AppIcon :name="settings.locked ? 'unlock' : 'lock'" :size="15" />
      </button>
      <button class="icon-btn" type="button" title="打开主窗口" @click="openMain">
        <AppIcon name="expand" :size="15" />
      </button>
      <button class="icon-btn" type="button" title="隐藏到托盘" @click="hideWidget">
        <AppIcon name="minus" :size="15" />
      </button>
    </div>
  </header>
</template>

<style scoped>
.widget-header {
  position: relative;
  /* 高于锁定遮罩(150)：锁定后仍可拖动窗口、切换置顶/解锁/打开主窗口/隐藏 */
  z-index: 160;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 12px 12px 8px 14px;
  cursor: default;
}
.widget-heading {
  display: flex;
  flex-direction: column;
  min-width: 0;
  cursor: grab;
}
.widget-date {
  font-size: 15px;
  font-weight: 700;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  line-height: 1.3;
}
.widget-sub {
  font-size: 11.5px;
  color: var(--text-muted);
  letter-spacing: 0.04em;
}
.widget-tools {
  display: flex;
  align-items: center;
  gap: 1px;
  flex-shrink: 0;
}
.widget-tools .icon-btn {
  width: 28px;
  height: 28px;
}
</style>
