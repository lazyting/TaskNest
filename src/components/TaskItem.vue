<script setup lang="ts">
import { computed, ref } from 'vue'
import { api } from '@/api'
import type { Occurrence } from '@/types/task'
import { STATUS_CANCELLED, STATUS_DONE, STATUS_TODO, TASK_TYPE_NORMAL, TASK_TYPE_REPEAT } from '@/types/task'
import { useTaskStore } from '@/stores/taskStore'
import { useSettingsStore } from '@/stores/settingsStore'
import { describeOverdue } from '@/utils/overdue'
import { formatDateTimeCN, formatMonthDay, repeatTypeLabel, todayStr } from '@/utils/format'
import { formatReminderLabel } from '@/utils/reminder'
import { toastError } from '@/utils/toast'
import AppIcon from './AppIcon.vue'
import SeqBadge from './SeqBadge.vue'
import ReopenDialog from './ReopenDialog.vue'
import TaskDetailDrawer from './TaskDetailDrawer.vue'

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
const startBusy = ref(false)
const reopenOpen = ref(false)
const detailOpen = ref(false)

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
/**
 * 进行中：只能手动开始（started_at 非空且状态为待办），不会按计划时间或子项进度自动进入。
 * 完成 / 取消 / 重开时由后端清空开始时间。
 */
const inProgress = computed(() => isTodo.value && occ.value.startedAt != null)
/** 普通待办的待办状态可手动开始 / 暂停（周期任务是每日打卡，不参与进行中） */
const canStart = computed(() => isTodo.value && occ.value.taskType === TASK_TYPE_NORMAL)
/** 已逾期且处于进行中的普通待办可重开并另选时间 */
const canReopen = computed(() => canStart.value && inProgress.value && occ.value.overdueState === 'overdue')
/** 待办且有子项时用细进度条展示推进情况（已完成 / 已取消不展示进度条） */
const showProgress = computed(() => isTodo.value && hasSubtasks.value)
const progressPercent = computed(() =>
  subtasks.value.length > 0 ? (subtaskDone.value / subtasks.value.length) * 100 : 0,
)
/** 已完成 / 已取消（或周期任务无子项）仍用文字 chip 展示子项数量；展示进度条时不重复显示 */
const showSubtaskChip = computed(() => hasSubtasks.value && !showProgress.value)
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

/** 手动开始 / 暂停（退出进行中）；数据变更通过后端 task:updated 事件刷新 */
async function toggleInProgress() {
  if (locked.value || startBusy.value) return
  startBusy.value = true
  try {
    if (inProgress.value) await api.pauseOccurrence(occ.value.id)
    else await api.startOccurrence(occ.value.id)
  } catch (e) {
    toastError(e, inProgress.value ? '暂停进行中失败' : '开始任务失败')
  } finally {
    startBusy.value = false
  }
}

/** 打开右侧任务详情抽屉（查看与勾选 / 添加子项）；悬浮组件紧凑模式不提供 */
function openDetail() {
  if (props.compact) return
  detailOpen.value = true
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
        <!-- 序号与标题固定同一行：宽度不足时标题在自身区域内换行，不把序号挤到上一行 -->
        <div class="task-title-main">
          <SeqBadge :value="seq" />
          <button
            v-if="!compact"
            class="task-title task-title-btn"
            type="button"
            :title="occ.title"
            @click="openDetail"
          >{{ occ.title }}</button>
          <span v-else class="task-title" :title="occ.title">{{ occ.title }}</span>
        </div>
        <span
          v-if="inProgress"
          class="tag tone-accent progress-tag"
          title="已手动开始，尚未完成（点击暂停可退出进行中）"
        >进行中</span>
        <span v-if="badge && badge.label" class="tag" :class="`tone-${badge.tone}`">
          <AppIcon :name="badge.icon" :size="11" />{{ badge.label }}
        </span>
      </div>

      <button
        v-if="showProgress"
        class="task-progress"
        :class="{ 'task-progress-btn': !compact }"
        type="button"
        :disabled="compact"
        :title="!compact ? '查看任务详情与子项' : `已完成 ${subtaskDone} / ${subtasks.length} 个子项`"
        :aria-label="!compact ? `查看任务详情与子项（已完成 ${subtaskDone} / ${subtasks.length}）` : undefined"
        @click="openDetail"
      >
        <span
          class="task-progress-track"
          role="progressbar"
          :aria-valuenow="subtaskDone"
          aria-valuemin="0"
          :aria-valuemax="subtasks.length"
          :aria-valuetext="`已完成 ${subtaskDone} / ${subtasks.length} 个子项`"
        >
          <i class="task-progress-fill" :style="{ width: `${progressPercent}%` }"></i>
        </span>
        <span class="task-progress-text">子项 {{ subtaskDone }}/{{ subtasks.length }}</span>
        <AppIcon v-if="!compact" name="chevronRight" :size="13" class="task-progress-arrow" />
      </button>

      <div v-if="!compact || showPlanDate || showUndated || repeatText || reminderLabel || showDefaultDueChip || showSubtaskChip" class="task-meta">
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
        <button
          v-if="showSubtaskChip && !compact"
          class="meta-chip subtask-link"
          type="button"
          title="查看任务详情与子项"
          :aria-label="`查看任务详情与子项（已完成 ${subtaskDone} / ${subtasks.length}）`"
          @click="openDetail"
        >
          <AppIcon name="list" :size="11" />子项 {{ subtaskDone }}/{{ subtasks.length }}
          <AppIcon name="chevronRight" :size="11" />
        </button>
        <span v-else-if="showSubtaskChip" class="meta-chip">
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
        v-if="showActions && canStart"
        class="icon-btn"
        :class="{ active: inProgress }"
        type="button"
        :title="inProgress ? '暂停（退出进行中）' : '开始（标记为进行中）'"
        :aria-label="inProgress ? '暂停进行中' : '开始任务'"
        :disabled="locked || startBusy"
        @click="toggleInProgress"
      >
        <AppIcon :name="inProgress ? 'pause' : 'play'" :size="14" />
      </button>
      <button
        v-if="showActions && canReopen"
        class="icon-btn"
        type="button"
        title="重开 · 另选时间"
        aria-label="重开并另选时间"
        :disabled="locked"
        @click="reopenOpen = true"
      >
        <AppIcon name="restore" :size="14" />
      </button>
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

    <ReopenDialog v-if="reopenOpen" :open="reopenOpen" :occurrence="occ" @close="reopenOpen = false" />
    <TaskDetailDrawer
      v-if="detailOpen"
      :open="detailOpen"
      :occurrence="occ"
      :readonly="!showActions"
      @close="detailOpen = false"
    />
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
  align-items: flex-start;
  flex-wrap: wrap;
  gap: 6px;
}
/* 序号 + 标题作为不可拆分的整体：标题过长时在自身宽度内换行，序号保持与首行对齐 */
.task-title-main {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  flex: 0 1 auto;
  min-width: 0;
  max-width: 100%;
}

.task-title {
  flex: 0 1 auto;
  min-width: 0;
  font-size: 14px;
  font-weight: 600;
  color: var(--text);
  line-height: 1.4;
  word-break: break-word;
  overflow-wrap: anywhere;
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

.progress-tag::before {
  content: '';
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
  flex-shrink: 0;
}

.task-progress {
  display: flex;
  align-items: center;
  gap: 8px;
  align-self: flex-start;
  margin-top: 3px;
  padding: 2px 4px 2px 0;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  font: inherit;
  color: inherit;
  text-align: left;
  cursor: default;
}
.task-progress:disabled {
  opacity: 1;
  cursor: default;
}
.task-progress-btn {
  cursor: pointer;
  transition: background var(--transition);
}
.task-progress-btn:hover {
  background: var(--bg-subtle);
}
.task-progress-btn:hover .task-progress-text {
  color: var(--accent);
}
.task-progress-btn:hover .task-progress-arrow {
  opacity: 1;
  transform: translateX(1px);
}
.task-progress-arrow {
  color: var(--accent);
  opacity: 0.5;
  flex-shrink: 0;
  transition:
    opacity var(--transition),
    transform var(--transition);
}
.task-progress-track {
  width: 96px;
  height: 4px;
  border-radius: var(--radius-pill);
  background: color-mix(in srgb, var(--text-muted) 22%, transparent);
  overflow: hidden;
  flex-shrink: 0;
}
.compact .task-progress-track {
  width: 72px;
}
.task-progress-fill {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: var(--accent);
  transition: width 280ms cubic-bezier(0.22, 1, 0.36, 1);
}
.task-progress-text {
  font-size: 11.5px;
  font-weight: 600;
  line-height: 1.2;
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.task-title-btn {
  padding: 0;
  border: none;
  background: transparent;
  text-align: left;
  cursor: pointer;
  transition: color var(--transition);
}
.task-title-btn:hover {
  color: var(--accent);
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

.subtask-link {
  padding: 0;
  border: none;
  background: transparent;
  font: inherit;
  color: var(--text-muted);
  cursor: pointer;
  transition: color var(--transition);
}
.subtask-link:hover {
  color: var(--accent);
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
.task-actions .icon-btn.active {
  color: var(--accent);
  opacity: 1;
}
.task-item:hover .task-actions,
.task-item:focus-within .task-actions {
  opacity: 1;
}
</style>
