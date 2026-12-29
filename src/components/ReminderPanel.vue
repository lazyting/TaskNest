<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { api } from '@/api'
import type { PendingBatch, PendingReminder } from '@/types/reminder'
import { useSettingsStore } from '@/stores/settingsStore'
import { toastError } from '@/utils/toast'
import AppIcon from '@/components/AppIcon.vue'

const SNOOZE_OPTIONS = [5, 10, 30]

const settings = useSettingsStore()
const items = ref<PendingReminder[]>([])
const lastSeq = ref(0)
const busyKey = ref<string | null>(null)
const busyAll = ref(false)
const snoozeMinutes = ref<Record<string, number>>({})
const unlisteners: UnlistenFn[] = []

function keyOf(item: PendingReminder): string {
  return `${item.taskId}:${item.planDate}`
}

function ensureSnoozeDefaults(list: PendingReminder[]) {
  for (const item of list) {
    const key = keyOf(item)
    if (snoozeMinutes.value[key] === undefined) snoozeMinutes.value[key] = 10
  }
}

function replaceItems(list: PendingReminder[]) {
  items.value = list
  ensureSnoozeDefaults(list)
}

function mergeItems(incoming: PendingReminder[]) {
  const seen = new Set(items.value.map(keyOf))
  const merged = [...items.value]
  for (const item of incoming) {
    const key = keyOf(item)
    if (!seen.has(key)) {
      seen.add(key)
      merged.push(item)
    }
  }
  replaceItems(merged)
}

function triggerShake() {
  void api.shakeWidgetWindow().catch(() => {})
}

function applySnapshot(batch: PendingBatch) {
  lastSeq.value = Math.max(lastSeq.value, batch.seq)
  replaceItems(batch.items)
}

function applyIncomingBatch(batch: PendingBatch) {
  if (batch.seq <= lastSeq.value) return
  lastSeq.value = batch.seq
  mergeItems(batch.items)
  triggerShake()
}

async function completeItem(item: PendingReminder) {
  if (busyKey.value !== null || busyAll.value || settings.locked) return
  busyKey.value = keyOf(item)
  try {
    const batch = await api.completeReminder(item.taskId, item.planDate)
    applySnapshot(batch)
  } catch (e) {
    toastError(e, item.isTest ? '完成示例提醒失败' : '完成任务失败')
  } finally {
    busyKey.value = null
  }
}

async function snoozeItem(item: PendingReminder) {
  if (busyKey.value !== null || busyAll.value) return
  const key = keyOf(item)
  const minutes = snoozeMinutes.value[key] ?? 10
  busyKey.value = key
  try {
    const batch = await api.snoozeReminder(item.taskId, item.planDate, minutes)
    applySnapshot(batch)
  } catch (e) {
    toastError(e, '设置稍后提醒失败')
  } finally {
    busyKey.value = null
  }
}

function onSnoozeChange(item: PendingReminder, event: Event) {
  snoozeMinutes.value[keyOf(item)] = Number((event.target as HTMLSelectElement).value) || 10
}

async function dismissItem(item: PendingReminder) {
  if (busyKey.value !== null || busyAll.value) return
  busyKey.value = keyOf(item)
  try {
    const batch = await api.dismissReminder(item.taskId, item.planDate)
    applySnapshot(batch)
  } catch (e) {
    toastError(e, '忽略提醒失败')
  } finally {
    busyKey.value = null
  }
}

async function dismissAll() {
  if (busyAll.value || busyKey.value !== null || items.value.length === 0) return
  busyAll.value = true
  try {
    const batch = await api.dismissAllReminders()
    applySnapshot(batch)
  } catch (e) {
    toastError(e, '忽略全部提醒失败')
  } finally {
    busyAll.value = false
  }
}

onMounted(async () => {
  if (isTauri()) {
    try {
      unlisteners.push(
        await listen<PendingBatch>('reminder:batch', (event) => applyIncomingBatch(event.payload)),
      )
    } catch (e) {
      console.error('注册提醒事件失败', e)
    }
  }
  try {
    const snapshot = await api.getPendingReminders()
    applySnapshot(snapshot)
    if (items.value.length > 0) triggerShake()
  } catch (e) {
    console.error('加载待处理提醒失败', e)
  }
})

onUnmounted(() => {
  unlisteners.forEach((u) => u())
})
</script>

<template>
  <section v-if="items.length > 0" class="reminder-panel" aria-label="待办提醒">
    <header class="reminder-head">
      <div class="reminder-head-title">
        <span class="reminder-head-icon"><AppIcon name="clock" :size="14" /></span>
        <span class="reminder-title">待办提醒</span>
        <span v-if="items.length > 1" class="reminder-count">· {{ items.length }} 条</span>
      </div>
      <button
        class="icon-btn"
        type="button"
        title="忽略全部"
        aria-label="忽略全部"
        :disabled="busyAll || busyKey !== null || items.length === 0"
        @click="dismissAll"
      >
        <AppIcon name="x" :size="15" />
      </button>
    </header>

    <div class="reminder-list">
      <article v-for="item in items" :key="keyOf(item)" class="reminder-item">
        <div class="reminder-item-main">
          <div class="reminder-item-title-row">
            <span class="reminder-item-title" :title="item.title">{{ item.title }}</span>
            <span v-if="item.isTest" class="tag tone-muted reminder-test-tag">示例</span>
          </div>
          <div class="reminder-item-detail">{{ item.detail }}</div>
        </div>
        <div class="reminder-item-actions">
          <button
            class="btn btn-primary btn-sm"
            type="button"
            :disabled="settings.locked || busyKey !== null || busyAll"
            @click="completeItem(item)"
          >
            <AppIcon name="check" :size="13" />完成
          </button>
          <div class="reminder-snooze">
            <select
              class="input reminder-snooze-select"
              :value="snoozeMinutes[keyOf(item)] ?? 10"
              :disabled="busyKey !== null || busyAll"
              :aria-label="`稍后提醒时长：${item.title}`"
              @change="onSnoozeChange(item, $event)"
            >
              <option v-for="m in SNOOZE_OPTIONS" :key="m" :value="m">{{ m }} 分钟</option>
            </select>
            <button
              class="btn btn-ghost btn-sm"
              type="button"
              :disabled="busyKey !== null || busyAll"
              @click="snoozeItem(item)"
            >
              稍后提醒
            </button>
          </div>
          <button
            class="btn btn-ghost btn-sm"
            type="button"
            :disabled="busyKey !== null || busyAll"
            @click="dismissItem(item)"
          >
            忽略
          </button>
        </div>
      </article>
    </div>
  </section>
</template>

<style scoped>
.reminder-panel {
  /* 位于锁定遮罩（z-index 150）之上：锁定时仍可稍后提醒 / 忽略，完成由 settings.locked 禁用 */
  position: relative;
  z-index: 160;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border-radius: var(--radius-md);
  border: 1px solid color-mix(in srgb, var(--accent) 50%, var(--border));
  background: color-mix(in srgb, var(--bg-card) var(--card-opacity-pct), transparent);
  color: var(--text);
  box-shadow: var(--shadow-card);
}

.reminder-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 8px 8px 10px;
  border-bottom: 1px solid color-mix(in srgb, var(--border) var(--window-opacity-pct), transparent);
  background: color-mix(in srgb, var(--accent-soft) var(--card-opacity-pct), transparent);
}
.reminder-head-title {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.reminder-head-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border-radius: var(--radius-sm);
  background: var(--accent-soft);
  color: var(--accent);
  flex-shrink: 0;
}
.reminder-title {
  font-size: 13.5px;
  font-weight: 700;
  color: var(--text);
  white-space: nowrap;
}
.reminder-count {
  font-size: 12px;
  font-weight: 600;
  color: var(--text-secondary);
  white-space: nowrap;
}

.reminder-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 8px;
}

.reminder-item {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  border: 1px solid color-mix(in srgb, var(--border) var(--window-opacity-pct), transparent);
  background: color-mix(in srgb, var(--bg-subtle) var(--card-opacity-pct), transparent);
}
.reminder-item-main {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}
.reminder-item-title-row {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.reminder-item-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}
.reminder-test-tag {
  height: 18px;
  padding: 0 6px;
  font-size: 10.5px;
}
.reminder-item-detail {
  font-size: 12px;
  color: var(--text-secondary);
  line-height: 1.45;
  word-break: break-word;
}
.reminder-item-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
}
.reminder-snooze {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.reminder-snooze-select {
  width: auto;
  height: 30px;
  padding: 0 6px;
  font-size: 12px;
}
</style>
