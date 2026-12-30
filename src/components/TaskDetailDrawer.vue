<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import type { Occurrence, Subtask, TaskScheduleLog } from '@/types/task'
import { STATUS_CANCELLED, STATUS_DONE, STATUS_TODO } from '@/types/task'
import { api } from '@/api'
import { useTaskStore } from '@/stores/taskStore'
import { useSettingsStore } from '@/stores/settingsStore'
import { formatDateTimeCN } from '@/utils/format'
import { formatReminderLabel } from '@/utils/reminder'
import { describeScheduleLog, occurrenceScheduleText } from '@/utils/schedule'
import { toast, toastError } from '@/utils/toast'
import AppIcon from './AppIcon.vue'

const props = withDefaults(
  defineProps<{
    open: boolean
    occurrence: Occurrence
    /** 只读（历史记录 / 日历等只读场景） */
    readonly?: boolean
  }>(),
  { readonly: false },
)
const emit = defineEmits<{ close: [] }>()

const MAX_SUBTASKS = 50

const store = useTaskStore()
const settings = useSettingsStore()

const occ = computed(() => props.occurrence)
const subtasks = computed<Subtask[]>(() => occ.value.subtasks ?? [])
const doneCount = computed(() => subtasks.value.filter((s) => s.isDone).length)
const progressPercent = computed(() =>
  subtasks.value.length > 0 ? (doneCount.value / subtasks.value.length) * 100 : 0,
)

const isDone = computed(() => occ.value.status === STATUS_DONE)
const isCancelled = computed(() => occ.value.status === STATUS_CANCELLED)
const isTodo = computed(() => occ.value.status === STATUS_TODO)
const inProgress = computed(() => isTodo.value && occ.value.startedAt != null)
const isOverdue = computed(() => occ.value.overdueState === 'overdue')
const editable = computed(() => !props.readonly && !settings.locked)
const toggleTitle = computed(() => (isDone.value ? '取消完成' : isCancelled.value ? '恢复为待办' : '标记完成'))

const scheduleText = computed(() => occurrenceScheduleText(occ.value))
const reminderText = computed(() => formatReminderLabel(occ.value.reminder))

const logs = ref<TaskScheduleLog[]>([])
const newSubtaskTitle = ref('')
const addInput = ref<HTMLInputElement | null>(null)
const busyComplete = ref(false)
const adding = ref(false)
const busySubtaskId = ref<number | null>(null)
const deletingId = ref<number | null>(null)

async function loadLogs(taskId: number) {
  logs.value = []
  try {
    const list = await api.getTaskScheduleLogs(taskId)
    if (props.occurrence.taskId === taskId) logs.value = list
  } catch {
    /* 轨迹加载失败不影响查看子项 */
  }
}

watch(
  () => props.open,
  (open) => {
    if (!open) return
    newSubtaskTitle.value = ''
    void loadLogs(props.occurrence.taskId)
  },
  { immediate: true },
)

// 锁定应用时自动收起抽屉，避免覆盖在锁定遮罩之上
watch(
  () => settings.locked,
  (locked) => {
    if (locked) emit('close')
  },
)

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape' && props.open) {
    e.stopPropagation()
    emit('close')
  }
}
onMounted(() => window.addEventListener('keydown', onKey))
onUnmounted(() => window.removeEventListener('keydown', onKey))

async function toggleComplete() {
  if (!editable.value || busyComplete.value) return
  busyComplete.value = true
  try {
    if (isTodo.value) await store.complete(occ.value.id)
    else await store.undo(occ.value.id)
  } catch (e) {
    toastError(e, '更新任务状态失败')
  } finally {
    busyComplete.value = false
  }
}

/** 勾选 / 取消勾选子项：全部勾选自动完成父任务，取消勾选会重新打开已完成任务（后端统一处理） */
async function toggleSubtask(sub: Subtask) {
  if (!editable.value || busySubtaskId.value !== null) return
  busySubtaskId.value = sub.id
  try {
    const res = await api.updateSubtask({ id: sub.id, isDone: !sub.isDone })
    if (res.completedParent) toast('子项全部完成，任务已自动标记完成', 'success')
    else if (res.reopenedParent) toast('已重新打开任务', 'info')
  } catch (e) {
    toastError(e, '更新子项失败')
  } finally {
    busySubtaskId.value = null
  }
}

async function addSubtask() {
  if (!editable.value || adding.value || subtasks.value.length >= MAX_SUBTASKS) return
  const title = newSubtaskTitle.value.trim()
  if (!title) return
  adding.value = true
  try {
    await api.createSubtask(occ.value.taskId, title)
    newSubtaskTitle.value = ''
    await nextTick()
    addInput.value?.focus()
  } catch (e) {
    toastError(e, '添加子项失败')
  } finally {
    adding.value = false
  }
}

async function removeSubtask(sub: Subtask) {
  if (!editable.value || deletingId.value !== null) return
  deletingId.value = sub.id
  try {
    await api.deleteSubtask(sub.id)
  } catch (e) {
    toastError(e, '删除子项失败')
  } finally {
    deletingId.value = null
  }
}
</script>

<template>
  <Teleport to="body">
    <Transition name="drawer">
      <div v-if="open" class="drawer-backdrop" @click.self="emit('close')">
        <aside class="drawer-panel" role="dialog" aria-modal="true" :aria-label="`任务详情：${occ.title}`">
          <header class="drawer-head">
            <div class="drawer-title-row">
              <button
                v-if="!readonly"
                class="drawer-check"
                :class="{ checked: isDone, canceled: isCancelled }"
                type="button"
                role="checkbox"
                :aria-checked="isDone"
                :title="toggleTitle"
                :aria-label="`${toggleTitle}：${occ.title}`"
                :disabled="!editable || busyComplete"
                @click="toggleComplete"
              >
                <AppIcon v-if="isDone" name="check" :size="14" />
                <AppIcon v-else-if="isCancelled" name="ban" :size="12" />
              </button>
              <h2 class="drawer-title">{{ occ.title }}</h2>
              <button class="icon-btn drawer-close" type="button" aria-label="关闭" title="关闭 (Esc)" @click="emit('close')">
                <AppIcon name="x" :size="18" />
              </button>
            </div>
            <div class="drawer-tags">
              <span v-if="isDone" class="tag tone-success"><AppIcon name="check" :size="11" />已完成</span>
              <span v-else-if="isCancelled" class="tag tone-muted"><AppIcon name="ban" :size="11" />已取消</span>
              <template v-else>
                <span v-if="inProgress" class="tag tone-accent progress-tag">进行中</span>
                <span v-if="isOverdue" class="tag tone-danger"><AppIcon name="alert" :size="11" />已逾期</span>
              </template>
            </div>
          </header>

          <section class="drawer-info">
            <div class="info-row">
              <AppIcon name="calendar" :size="14" />
              <span>{{ scheduleText }}</span>
            </div>
            <div v-if="reminderText" class="info-row">
              <AppIcon name="clock" :size="14" />
              <span>{{ reminderText }}</span>
            </div>
            <div v-if="occ.startedAt" class="info-row">
              <AppIcon name="play" :size="13" />
              <span>开始于 {{ formatDateTimeCN(occ.startedAt) }}</span>
            </div>
            <p v-if="occ.description" class="drawer-desc">{{ occ.description }}</p>
          </section>

          <section class="drawer-subtasks">
            <div class="subtasks-head">
              <span class="subtasks-heading">
                <AppIcon name="list" :size="15" />
                子项
                <span class="subtasks-count">{{ doneCount }}/{{ subtasks.length }}</span>
              </span>
              <span
                v-if="subtasks.length > 0"
                class="subtasks-bar"
                role="progressbar"
                :aria-valuenow="doneCount"
                aria-valuemin="0"
                :aria-valuemax="subtasks.length"
              >
                <i :style="{ width: `${progressPercent}%` }"></i>
              </span>
            </div>

            <div v-if="subtasks.length > 0" class="drawer-subtask-list">
              <div
                v-for="s in subtasks"
                :key="s.id"
                class="drawer-subtask"
                :class="{ done: s.isDone }"
              >
                <button
                  class="drawer-subtask-check"
                  :class="{ checked: s.isDone }"
                  type="button"
                  role="checkbox"
                  :aria-checked="s.isDone"
                  :aria-label="`${s.isDone ? '取消勾选' : '勾选'}子项：${s.title}`"
                  :disabled="!editable || busySubtaskId === s.id"
                  @click="toggleSubtask(s)"
                >
                  <AppIcon v-if="s.isDone" name="check" :size="11" />
                </button>
                <span class="drawer-subtask-title">{{ s.title }}</span>
                <button
                  v-if="editable"
                  class="icon-btn subtask-del"
                  type="button"
                  title="删除子项"
                  :aria-label="`删除子项：${s.title}`"
                  :disabled="deletingId === s.id"
                  @click="removeSubtask(s)"
                >
                  <AppIcon name="trash" :size="13" />
                </button>
              </div>
            </div>
            <p v-else class="subtasks-empty">还没有子项{{ editable ? '，在下方添加第一条' : '' }}</p>

            <form v-if="editable && subtasks.length < MAX_SUBTASKS" class="subtask-add-row" @submit.prevent="addSubtask">
              <input
                ref="addInput"
                v-model="newSubtaskTitle"
                class="input"
                type="text"
                maxlength="200"
                placeholder="添加子项，回车保存"
                autocomplete="off"
              />
              <button class="btn btn-primary btn-sm" type="submit" :disabled="adding || !newSubtaskTitle.trim()">
                添加
              </button>
            </form>
            <p v-else-if="editable" class="field-hint subtasks-limit">最多 50 个子项</p>
          </section>

          <section v-if="logs.length > 0" class="drawer-logs">
            <div class="drawer-section-label">改期轨迹</div>
            <ul class="drawer-log-list">
              <li v-for="log in logs" :key="log.id">{{ describeScheduleLog(log) }}</li>
            </ul>
          </section>
        </aside>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.drawer-backdrop {
  position: fixed;
  inset: 0;
  z-index: 180;
  display: flex;
  justify-content: flex-end;
  background: rgba(10, 15, 25, 0.35);
  backdrop-filter: blur(2px);
}

.drawer-panel {
  width: min(420px, 92vw);
  height: 100%;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 20px 20px 28px;
  background: var(--bg-card);
  border-left: 1px solid var(--border);
  box-shadow: -12px 0 32px rgba(0, 0, 0, 0.18);
}

.drawer-enter-active,
.drawer-leave-active {
  transition: opacity 180ms ease;
}
.drawer-enter-active .drawer-panel,
.drawer-leave-active .drawer-panel {
  transition:
    transform 220ms cubic-bezier(0.22, 1, 0.36, 1),
    opacity 180ms ease;
}
.drawer-enter-from,
.drawer-leave-to {
  opacity: 0;
}
.drawer-enter-from .drawer-panel,
.drawer-leave-to .drawer-panel {
  transform: translateX(32px);
  opacity: 0;
}

.drawer-head {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-bottom: 14px;
  border-bottom: 1px solid var(--border);
}
.drawer-title-row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}
.drawer-check {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  margin-top: 2px;
  border-radius: 50%;
  border: 2px solid var(--border-strong);
  background: transparent;
  color: #ffffff;
  flex-shrink: 0;
  transition:
    background var(--transition),
    border-color var(--transition),
    transform var(--transition);
}
.drawer-check:hover:not(:disabled) {
  border-color: var(--accent);
  background: var(--accent-soft);
}
.drawer-check.checked {
  border-color: var(--success);
  background: var(--success);
}
.drawer-check.canceled {
  border-style: dashed;
  border-color: var(--text-muted);
  color: var(--text-muted);
  background: var(--bg-subtle);
}
.drawer-title {
  flex: 1;
  min-width: 0;
  margin: 0;
  font-size: 17px;
  font-weight: 700;
  line-height: 1.4;
  color: var(--text);
  word-break: break-word;
}
.drawer-close {
  flex-shrink: 0;
  margin: -2px -4px 0 0;
}
.drawer-tags {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  padding-left: 32px;
}
.drawer-tags:empty {
  display: none;
}
.progress-tag::before {
  content: '';
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
  flex-shrink: 0;
}

.drawer-info {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.info-row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--text-secondary);
  word-break: break-word;
}
.info-row .app-icon {
  flex-shrink: 0;
  margin-top: 2px;
  color: var(--text-muted);
}
.drawer-desc {
  margin: 4px 0 0;
  padding: 10px 12px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border);
  background: color-mix(in srgb, var(--bg-card) 60%, transparent);
  font-size: 13px;
  line-height: 1.65;
  color: var(--text-secondary);
  white-space: pre-wrap;
  word-break: break-word;
}

/* 子项作为独立区块：浅底色 + 边框 + 缩进，与主任务信息拉开层级 */
.drawer-subtasks {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 14px;
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
}
.subtasks-head {
  display: flex;
  align-items: center;
  gap: 10px;
}
.subtasks-heading {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  font-weight: 700;
  color: var(--text);
  white-space: nowrap;
}
.subtasks-count {
  font-size: 12px;
  font-weight: 600;
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}
.subtasks-bar {
  flex: 1;
  height: 4px;
  border-radius: var(--radius-pill);
  background: color-mix(in srgb, var(--text-muted) 22%, transparent);
  overflow: hidden;
}
.subtasks-bar i {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: var(--accent);
  transition: width 280ms cubic-bezier(0.22, 1, 0.36, 1);
}
.drawer-subtask-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding-left: 6px;
  border-left: 2px solid var(--border-strong);
  margin-left: 2px;
}
.drawer-subtask {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 5px 4px;
  border-radius: 6px;
}
.drawer-subtask:hover {
  background: color-mix(in srgb, var(--bg-card) 70%, transparent);
}
.drawer-subtask-check {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  margin-top: 1px;
  border-radius: 4px;
  border: 1.5px solid var(--border-strong);
  background: var(--bg-card);
  color: #ffffff;
  flex-shrink: 0;
  transition:
    background var(--transition),
    border-color var(--transition);
}
.drawer-subtask-check:hover:not(:disabled) {
  border-color: var(--accent);
  background: var(--accent-soft);
}
.drawer-subtask-check.checked {
  border-color: var(--success);
  background: var(--success);
}
.drawer-subtask-check:disabled {
  cursor: default;
  opacity: 0.8;
}
.drawer-subtask-title {
  flex: 1;
  min-width: 0;
  font-size: 13px;
  line-height: 1.5;
  color: var(--text);
  word-break: break-word;
}
.drawer-subtask.done .drawer-subtask-title {
  color: var(--text-muted);
  text-decoration: line-through;
  text-decoration-color: color-mix(in srgb, var(--text-muted) 70%, transparent);
}
.subtask-del {
  flex-shrink: 0;
  width: 24px;
  height: 24px;
  opacity: 0;
  color: var(--text-muted);
  transition: opacity var(--transition), color var(--transition);
}
.drawer-subtask:hover .subtask-del,
.subtask-del:focus-visible {
  opacity: 1;
}
.subtask-del:hover:not(:disabled) {
  color: var(--danger);
}
.subtasks-empty {
  margin: 0;
  padding: 4px 2px;
  font-size: 12.5px;
  color: var(--text-muted);
}
.subtask-add-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 2px;
}
.subtask-add-row .input {
  flex: 1;
  min-width: 0;
  height: 34px;
}
.subtask-add-row .btn {
  height: 34px;
  flex-shrink: 0;
}
.subtasks-limit {
  margin: 0;
}

.drawer-logs {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.drawer-section-label {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text-secondary);
}
.drawer-log-list {
  margin: 0;
  padding: 8px 12px 8px 26px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
  font-size: 12px;
  line-height: 1.7;
  color: var(--text-secondary);
  word-break: break-word;
}
</style>
