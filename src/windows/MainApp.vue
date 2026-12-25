<script setup lang="ts">
import { computed, ref } from 'vue'
import { api } from '@/api'
import { useSettingsStore } from '@/stores/settingsStore'
import { toastError } from '@/utils/toast'
import AppIcon from '@/components/AppIcon.vue'
import AppBackground from '@/components/AppBackground.vue'
import LockOverlay from '@/components/LockOverlay.vue'
import TodayView from '@/views/TodayView.vue'
import AllTasksView from '@/views/AllTasksView.vue'
import RepeatTasksView from '@/views/RepeatTasksView.vue'
import WorkItemsView from '@/views/WorkItemsView.vue'
import CalendarView from '@/views/CalendarView.vue'
import HistoryView from '@/views/HistoryView.vue'
import SettingsView from '@/views/SettingsView.vue'
import { WORK_ITEM_KIND_ISSUE, WORK_ITEM_KIND_REQUIREMENT } from '@/types/workItem'

type ViewKey = 'today' | 'all' | 'repeat' | 'issues' | 'requirements' | 'calendar' | 'history' | 'settings'

const NAV: { key: ViewKey; label: string; icon: string }[] = [
  { key: 'today', label: '今日待办', icon: 'today' },
  { key: 'all', label: '所有待办', icon: 'list' },
  { key: 'repeat', label: '周期任务', icon: 'repeat' },
  { key: 'issues', label: '问题跟进', icon: 'bug' },
  { key: 'requirements', label: '想法清单', icon: 'bulb' },
  { key: 'calendar', label: '日历', icon: 'calendar' },
  { key: 'history', label: '历史记录', icon: 'clock' },
  { key: 'settings', label: '设置', icon: 'settings' },
]

const view = ref<ViewKey>('today')
const historyTaskId = ref<number | null>(null)
const settings = useSettingsStore()

const currentTitle = computed(() => NAV.find((n) => n.key === view.value)?.label ?? '')

function openHistory(taskId: number) {
  historyTaskId.value = taskId
  view.value = 'history'
}

function navigate(key: ViewKey) {
  if (key !== 'history') historyTaskId.value = null
  view.value = key
}

async function toggleWidget() {
  if (settings.locked) return
  try {
    if (settings.widgetEnabled) await api.hideWidget()
    else await api.openWidget()
  } catch (e) {
    toastError(e, '切换桌面组件失败')
  }
}

async function toggleLock() {
  try {
    await settings.setLocked(!settings.locked)
  } catch (e) {
    toastError(e, '切换锁定状态失败')
  }
}
</script>

<template>
  <div class="main-shell">
    <AppBackground variant="main" />
    <aside class="sidebar">
      <div class="brand">
        <div class="brand-logo"><AppIcon name="today" :size="18" /></div>
        <div class="brand-text">
          <span class="brand-name">待办清单</span>
          <span class="brand-sub">本地待办 · 周期打卡</span>
        </div>
      </div>

      <nav class="nav" aria-label="主导航">
        <button
          v-for="item in NAV"
          :key="item.key"
          class="nav-item"
          :class="{ active: view === item.key }"
          type="button"
          :aria-current="view === item.key ? 'page' : undefined"
          @click="navigate(item.key)"
        >
          <AppIcon :name="item.icon" :size="17" />
          <span>{{ item.label }}</span>
        </button>
      </nav>

      <div class="sidebar-foot">
        <button class="side-action" :class="{ on: settings.widgetEnabled }" type="button" @click="toggleWidget">
          <AppIcon name="pin" :size="15" />
          <span>{{ settings.widgetEnabled ? '隐藏桌面组件' : '显示桌面组件' }}</span>
          <i class="status-dot" :class="{ on: settings.widgetEnabled }"></i>
        </button>
        <button class="side-action" :class="{ on: settings.locked }" type="button" @click="toggleLock">
          <AppIcon :name="settings.locked ? 'lock' : 'unlock'" :size="15" />
          <span>{{ settings.locked ? '已锁定 · 点击解锁' : '锁定应用' }}</span>
        </button>
      </div>
    </aside>

    <div class="main-content">
      <header class="main-header">
        <h1 class="main-title">{{ currentTitle }}</h1>
      </header>
      <div class="main-body">
        <TodayView v-if="view === 'today'" @open-history="openHistory" />
        <AllTasksView v-else-if="view === 'all'" @open-history="openHistory" />
        <RepeatTasksView v-else-if="view === 'repeat'" @open-history="openHistory" />
        <WorkItemsView v-else-if="view === 'issues'" :kind="WORK_ITEM_KIND_ISSUE" />
        <WorkItemsView v-else-if="view === 'requirements'" :kind="WORK_ITEM_KIND_REQUIREMENT" />
        <CalendarView v-else-if="view === 'calendar'" />
        <HistoryView v-else-if="view === 'history'" :initial-task-id="historyTaskId" />
        <SettingsView v-else-if="view === 'settings'" />
      </div>
    </div>

    <LockOverlay />
  </div>
</template>

<style scoped>
.main-shell {
  position: relative;
  isolation: isolate;
  display: flex;
  height: 100vh;
  background: var(--bg);
  color: var(--text);
  overflow: hidden;
}

:global(html[data-custom-bg='true']) .sidebar {
  background: color-mix(in srgb, var(--bg-card) 88%, transparent);
}

.sidebar {
  width: 216px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  padding: 18px 12px 14px;
  background: var(--bg-card);
  border-right: 1px solid var(--border);
}

.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 8px 18px;
}
.brand-logo {
  width: 36px;
  height: 36px;
  border-radius: var(--radius-md);
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--accent);
  color: var(--accent-contrast);
  flex-shrink: 0;
}
.brand-text {
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.brand-name {
  font-size: 15px;
  font-weight: 700;
  line-height: 1.25;
}
.brand-sub {
  font-size: 11px;
  color: var(--text-muted);
  white-space: nowrap;
}

.nav {
  display: flex;
  flex-direction: column;
  gap: 2px;
  flex: 1;
}
.nav-item {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 40px;
  padding: 0 12px;
  border-radius: var(--radius-sm);
  color: var(--text-secondary);
  font-size: 13.5px;
  font-weight: 500;
  text-align: left;
  transition:
    background var(--transition),
    color var(--transition);
}
.nav-item:hover:not(.active) {
  background: var(--bg-subtle);
  color: var(--text);
}
.nav-item.active {
  background: var(--accent-soft);
  color: var(--accent);
  font-weight: 700;
}

.sidebar-foot {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding-top: 12px;
  border-top: 1px solid var(--border);
}
.side-action {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 36px;
  padding: 0 10px;
  border-radius: var(--radius-sm);
  color: var(--text-secondary);
  font-size: 12.5px;
  font-weight: 500;
  text-align: left;
  transition:
    background var(--transition),
    color var(--transition);
}
.side-action:hover {
  background: var(--bg-subtle);
  color: var(--text);
}
.side-action.on {
  color: var(--accent);
}
.side-action span {
  flex: 1;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.status-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--border-strong);
  flex-shrink: 0;
}
.status-dot.on {
  background: var(--success);
}

.main-content {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.main-header {
  display: flex;
  align-items: center;
  padding: 20px 28px 4px;
  flex-shrink: 0;
}
.main-title {
  font-size: 22px;
  font-weight: 700;
  letter-spacing: -0.01em;
}
.main-body {
  flex: 1;
  overflow-y: auto;
  padding: 16px 28px 0;
}
</style>
