<script setup lang="ts">
import { computed, ref } from 'vue'
import { api } from '@/api'
import type { Occurrence, Subtask } from '@/types/task'
import { STATUS_CANCELLED, STATUS_DONE, STATUS_TODO, TASK_TYPE_REPEAT } from '@/types/task'
import { useTaskStore } from '@/stores/taskStore'
import { useSettingsStore } from '@/stores/settingsStore'
import { describeOverdue } from '@/utils/overdue'
import { formatDateTimeCN, formatMonthDay, repeatTypeLabel, todayStr } from '@/utils/format'
import { formatReminderLabel } from '@/utils/reminder'
import { toast, toastError } from '@/utils/toast'
import AppIcon from './AppIcon.vue'
import SeqBadge from './SeqBadge.vue'

const props = withDefaults(
  defineProps<{
    occurrence: Occurrence
    /** 列表序号；null 表示该条目已完成 / 已取消，不显示序号 */
    seq?: number | null
    compact?: boolean
    showDate?: boolean
    showActions?: boolean
    showHistory?: boolean
  }>(),
  { seq: null, compact: false, showDate: false, showActions: true, showHistory: false },
)

const emit = defineEmits<{
  edit: [occ: Occurrence]
  delete: [occ: Occurrence]
  history: [taskId: number]
}>()

const store = useTaskStore()
const settings = useSettingsStore()
const busy = ref(false)
const busySubtaskId = ref<number | null>(null)

const occ = computed(() => props.occurrence)
const isDone = computed(() => occ.value.status === STATUS_DONE)
const isCancelled = computed(() => occ.value.status === STATUS_CANCELLED)
const isTodo = computed(() => occ.value.status === STATUS_TODO)
const locked = computed(() => settings.locked)

const badge = computed(() => {
  // 依赖 tick 以便"已逾期时长"实时刷新
  void store.tick
  const live =
    occ.value.overdueState === 'overdue' && occ.value.dueAt
      ? Math.max(0, (Date.now() - Date.parse(occ.value.dueAt)) / 1000)
      : undefined
  return describeOverdue(occ.value, live)
})

const showPlanDate = computed(
  () => props.showDate && !!occ.value.planDate && occ.value.planDate !== todayStr(),
)
const showUndated = computed(() => props.showDate && !occ.value.planDate)
const planDateLabel = computed(() => (occ.value.planDate ? formatMonthDay(occ.value.planDate) : ''))
const subtasks = computed(() => occ.value.subtasks ?? [])
const hasSubtasks = computed(() => subtasks.value.length > 0)
const subtaskDone = computed(() => subtasks.value.filter((s) => s.isDone).length)
const repeatText = computed(() =>
  occ.value.taskType === TASK_TYPE_REPEAT && occ.value.repeatType > 0 ? repeatTypeLabel(occ.value.repeatType) : '',
)
const reminderLabel = computed(() => formatReminderLabel(occ.value.reminder))
const showDefaultDueChip = computed(() => occ.value.dueIsDefault && isTodo.value)
const toggleTitle = computed(() => (isDone.value ? '取消完成' : isCancelled.value ? '恢复为待办' : '标记完成'))

async function toggle() {
  if (locked.value || busy.value) return
  busy.value = true
  try {
    if (isTodo.value) await store.complete(occ.value.id)
    else await store.undo(occ.value.id)
  } catch (e) {
    toastError(e, '更新任务状态失败')
  } finally {
    busy.value = false
  }
}

async function cancelTask() {
  if (locked.value || busy.value) return
  busy.value = true
  try {
    await store.cancel(occ.value.id)
  } catch (e) {
    toastError(e, '取消任务失败')
  } finally {
    busy.value = false
  }
}

/** 勾选 / 取消勾选子项：全部勾选会自动完成父任务，取消勾选会重新打开已完成任务（由后端统一处理） */
async function toggleSubtask(sub: Subtask) {
  if (locked.value || busySubtaskId.value !== null || !props.showActions) return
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
</script>

<template>
  <div
    class="task-item"
    :class="{
      done: isDone,
      cancelled: isCancelled,
      compact,
      overdue: occ.overdueState === 'overdue',
    }"
  >
    <button
      class="task-check"
      :class="{ checked: isDone, canceled: isCancelled }"
      type="button"
      role="checkbox"
      :aria-checked="isDone"
      :disabled="locked || busy"
      :title="toggleTitle"
      :aria-label="`${toggleTitle}：${occ.title}`"
      @click="toggle"
    >
      <AppIcon v-if="isDone" name="check" :size="compact ? 12 : 13" />
      <AppIcon v-else-if="isCancelled" name="ban" :size="compact ? 10 : 11" />
    </button>

    <div class="task-body">
      <div class="task-title-row">
        <SeqBadge :value="seq" />
        <span class="task-title" :title="occ.title">{{ occ.title }}</span>
        <span v-if="badge && badge.label" class="tag" :class="`tone-${badge.tone}`">
          <AppIcon :name="badge.icon" :size="11" />{{ badge.label }}
        </span>
      </div>

      <div v-if="!compact && occ.description" class="task-desc">{{ occ.description }}</div>

      <div v-if="!compact && hasSubtasks" class="subtask-list">
        <div
          v-for="s in subtasks"
          :key="s.id"
          class="subtask-item"
          :class="{ done: s.isDone, readonly: !showActions }"
        >
          <button
            class="subtask-check"
            :class="{ checked: s.isDone }"
            type="button"
            role="checkbox"
            :aria-checked="s.isDone"
            :aria-label="`${s.isDone ? '取消勾选' : '勾选'}子项：${s.title}`"
            :disabled="locked || busySubtaskId === s.id || !showActions"
            @click="toggleSubtask(s)"
          >
            <AppIcon v-if="s.isDone" name="check" :size="10" />
          </button>
          <span class="subtask-title">{{ s.title }}</span>
        </div>
      </div>

      <div v-if="!compact || showPlanDate || showUndated || repeatText || reminderLabel || showDefaultDueChip || hasSubtasks" class="task-meta">
        <span v-if="showPlanDate" class="meta-chip">
          <AppIcon name="calendar" :size="11" />{{ planDateLabel }}
        </span>
        <span v-if="showUndated" class="meta-chip undated-chip">
          <AppIcon name="calendar" :size="11" />未安排
        </span>
        <span v-if="repeatText" class="meta-chip">
          <AppIcon name="repeat" :size="11" />{{ repeatText }}
        </span>
        <span v-if="!compact && occ.planTime" class="meta-chip">
          <AppIcon name="clock" :size="11" />计划 {{ occ.planTime }}
        </span>
        <span v-if="reminderLabel" class="meta-chip">
          <AppIcon name="clock" :size="11" />{{ reminderLabel }}
        </span>
        <span v-if="!compact && occ.completedAt" class="meta-chip">
          <AppIcon name="today" :size="11" />完成于 {{ formatDateTimeCN(occ.completedAt, true) }}
        </span>
        <span v-if="hasSubtasks" class="meta-chip">
          <AppIcon name="list" :size="11" />子项 {{ subtaskDone }}/{{ subtasks.length }}
        </span>
        <span
          v-if="showDefaultDueChip"
          class="meta-chip default-due"
          title="未设置具体截止时间，按当天结束时间（23:59:59）作为默认判断基准"
        >
          <AppIcon name="clock" :size="11" />默认截止 23:59:59
        </span>
      </div>
    </div>

    <div v-if="(showActions || showHistory) && !compact" class="task-actions">
      <button
        v-if="showHistory"
        class="icon-btn"
        type="button"
        title="查看历史记录"
        :disabled="locked"
        @click="emit('history', occ.taskId)"
      >
        <AppIcon name="clock" :size="15" />
      </button>
      <button
        v-if="isTodo"
        class="icon-btn"
        type="button"
        title="取消任务"
        :disabled="locked || busy"
        @click="cancelTask"
      >
        <AppIcon name="ban" :size="14" />
      </button>
      <template v-if="showActions">
        <button class="icon-btn" type="button" title="编辑" :disabled="locked" @click="emit('edit', occ)">
          <AppIcon name="edit" :size="14" />
        </button>
        <button class="icon-btn danger" type="button" title="删除" :disabled="locked" @click="emit('delete', occ)">
          <AppIcon name="trash" :size="14" />
        </button>
      </template>
    </div>
  </div>
</template>

<style scoped>
.task-item {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 10px 12px;
  border-radius: var(--radius-md);
  border: 1px solid transparent;
  transition:
    background var(--transition),
    border-color var(--transition),
    opacity var(--transition);
}
.task-item:hover {
  background: var(--bg-subtle);
}

.task-item.compact {
  padding: 8px 10px;
  gap: 8px;
  border-radius: var(--radius-sm);
  background: color-mix(in srgb, var(--bg-card) var(--card-opacity-pct), transparent);
  border-color: color-mix(in srgb, var(--border) var(--window-opacity-pct), transparent);
  box-shadow: 0 1px 2px color-mix(in srgb, rgba(0, 0, 0, 0.04) var(--window-opacity-pct), transparent);
  margin-bottom: 6px;
}
.task-item.compact:hover {
  background: color-mix(in srgb, var(--bg-card) var(--card-opacity-pct), transparent);
  border-color: var(--border-strong);
}

.task-check {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  margin-top: 1px;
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
.compact .task-check {
  width: 18px;
  height: 18px;
}
.task-check:hover:not(:disabled) {
  border-color: var(--accent);
  background: var(--accent-soft);
}
.task-check:active:not(:disabled) {
  transform: scale(0.88);
}
.task-check.checked {
  border-color: var(--success);
  background: var(--success);
}
.task-check.canceled {
  border-style: dashed;
  border-color: var(--text-muted);
  color: var(--text-muted);
  background: var(--bg-subtle);
}

.task-body {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.task-title-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
}

.task-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--text);
  line-height: 1.4;
  word-break: break-word;
  overflow: hidden;
  text-overflow: ellipsis;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
}
.compact .task-title {
  font-size: 13px;
  -webkit-line-clamp: 1;
}
.compact .seq-badge {
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  font-size: 11px;
}

.task-item.done .task-title,
.task-item.cancelled .task-title {
  color: var(--text-muted);
  text-decoration: line-through;
  text-decoration-color: color-mix(in srgb, var(--text-muted) 70%, transparent);
}
.task-item.cancelled .task-title {
  text-decoration-style: dashed;
}

.task-desc {
  font-size: 12.5px;
  color: var(--text-secondary);
  line-height: 1.5;
  overflow: hidden;
  text-overflow: ellipsis;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  word-break: break-word;
}

.task-meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 10px;
  margin-top: 2px;
}
.undated-chip {
  color: var(--text-secondary);
}

.subtask-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-top: 4px;
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
}
.subtask-item {
  display: flex;
  align-items: flex-start;
  gap: 7px;
}
.subtask-check {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 16px;
  height: 16px;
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
.subtask-check:hover:not(:disabled) {
  border-color: var(--accent);
  background: var(--accent-soft);
}
.subtask-check.checked {
  border-color: var(--success);
  background: var(--success);
}
.subtask-check:disabled {
  cursor: default;
  opacity: 0.8;
}
.subtask-title {
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--text-secondary);
  word-break: break-word;
}
.subtask-item.done .subtask-title {
  color: var(--text-muted);
  text-decoration: line-through;
  text-decoration-color: color-mix(in srgb, var(--text-muted) 70%, transparent);
}
.meta-chip {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  font-size: 11.5px;
  color: var(--text-muted);
  white-space: nowrap;
}
.meta-chip.default-due {
  color: var(--warning);
}

.task-actions {
  display: flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
  opacity: 0.55;
  transition: opacity var(--transition);
}
.task-item:hover .task-actions,
.task-item:focus-within .task-actions {
  opacity: 1;
}
</style>
