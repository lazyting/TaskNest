<script setup lang="ts">
import { computed, ref } from 'vue'
import type { RepeatStatistics, TaskSummary } from '@/types/task'
import { STATUS_DONE, STATUS_TODO } from '@/types/task'
import { useTaskStore } from '@/stores/taskStore'
import { useSettingsStore } from '@/stores/settingsStore'
import { formatDateCN, formatPercent, statusLabel } from '@/utils/format'
import { toneOfStatus } from '@/utils/overdue'
import { formatReminderLabel } from '@/utils/reminder'
import { toastError } from '@/utils/toast'
import AppIcon from './AppIcon.vue'
import SeqBadge from './SeqBadge.vue'

const props = withDefaults(
  defineProps<{
    summary: TaskSummary
    /** 列表序号；null 表示今日记录已完成 / 已取消，不显示序号 */
    seq?: number | null
    stats?: RepeatStatistics | null
    showStats?: boolean
  }>(),
  {
    seq: null,
    stats: null,
    showStats: false,
  },
)

const emit = defineEmits<{
  history: [taskId: number]
  editRule: [summary: TaskSummary]
  edit: [summary: TaskSummary]
  delete: [summary: TaskSummary]
}>()

const store = useTaskStore()
const settings = useSettingsStore()
const busy = ref(false)

const task = computed(() => props.summary.task)
const todayOcc = computed(() => props.summary.todayOccurrence)
const locked = computed(() => settings.locked)

const todayTag = computed(() => {
  const occ = todayOcc.value
  if (!occ) return { label: '今日无安排', tone: 'muted' as const }
  return { label: `今日：${statusLabel(occ.status)}`, tone: toneOfStatus(occ.status) }
})

function dueText(): string {
  const t = task.value.defaultDueTime
  return t ? `默认截止 ${t}` : '默认截止 23:59:59'
}

async function run(action: () => Promise<void>, fallback: string) {
  if (locked.value || busy.value) return
  busy.value = true
  try {
    await action()
  } catch (e) {
    toastError(e, fallback)
  } finally {
    busy.value = false
  }
}

function toggleToday() {
  const occ = todayOcc.value
  if (!occ) return
  if (occ.status === STATUS_TODO) void run(() => store.complete(occ.id), '完成任务失败')
  else if (occ.status === STATUS_DONE) void run(() => store.undo(occ.id), '取消完成失败')
}

function togglePause() {
  if (task.value.isActive) void run(() => store.pause(task.value.id), '暂停任务失败')
  else void run(() => store.resume(task.value.id), '恢复任务失败')
}
</script>

<template>
  <article class="repeat-card card" :class="{ paused: !task.isActive }">
    <div class="repeat-main">
      <div class="repeat-head">
        <!-- 序号与标题固定同一行：宽度不足时标题在自身区域内换行 -->
        <div class="repeat-title-main">
          <SeqBadge :value="seq" />
          <span class="repeat-title">{{ task.title }}</span>
        </div>
        <span class="tag tone-accent"><AppIcon name="repeat" :size="11" />{{ summary.ruleText }}</span>
        <span v-if="!task.isActive" class="tag tone-warning"><AppIcon name="pause" :size="11" />已暂停</span>
        <span v-else class="tag tone-success"><AppIcon name="play" :size="11" />进行中</span>
        <span class="tag" :class="`tone-${todayTag.tone}`">{{ todayTag.label }}</span>
      </div>

      <p v-if="task.description" class="repeat-desc">{{ task.description }}</p>

      <div class="repeat-meta">
        <span v-if="task.startDate" class="meta-chip"><AppIcon name="calendar" :size="11" />开始 {{ formatDateCN(task.startDate, false) }}</span>
        <span class="meta-chip"><AppIcon name="clock" :size="11" />{{ dueText() }}</span>
        <span v-if="task.endDate" class="meta-chip"><AppIcon name="flag" :size="11" />结束 {{ formatDateCN(task.endDate, false) }}</span>
        <span v-if="task.reminder" class="meta-chip"><AppIcon name="clock" :size="11" />{{ formatReminderLabel(task.reminder) }}</span>
        <span class="meta-chip"><AppIcon name="chart" :size="11" />共 {{ summary.total }} 次 · 已完成 {{ summary.done }} 次</span>
      </div>

      <div v-if="showStats && stats" class="repeat-stats">
        <div class="stat-item">
          <span class="stat-value">{{ formatPercent(stats.completionRate) }}</span>
          <span class="stat-name">完成率</span>
        </div>
        <div class="stat-item">
          <span class="stat-value">{{ stats.done }}</span>
          <span class="stat-name">已完成</span>
        </div>
        <div class="stat-item">
          <span class="stat-value">{{ stats.currentStreak }}</span>
          <span class="stat-name">当前连续</span>
        </div>
        <div class="stat-item">
          <span class="stat-value">{{ stats.longestStreak }}</span>
          <span class="stat-name">最长连续</span>
        </div>
        <div class="stat-item">
          <span class="stat-value">{{ formatPercent(stats.onTimeRate) }}</span>
          <span class="stat-name">按时完成率</span>
        </div>
        <div class="stat-item" :class="{ warn: stats.late > 0 }">
          <span class="stat-value">{{ stats.late }}</span>
          <span class="stat-name">延期完成</span>
        </div>
        <div class="stat-item" :class="{ danger: stats.overdue > 0 }">
          <span class="stat-value">{{ stats.overdue }}</span>
          <span class="stat-name">逾期待办</span>
        </div>
        <div class="stat-item">
          <span class="stat-value">{{ stats.cancelled }}</span>
          <span class="stat-name">已取消</span>
        </div>
      </div>
    </div>

    <div class="repeat-actions">
      <button
        v-if="todayOcc && (todayOcc.status === STATUS_TODO || todayOcc.status === STATUS_DONE)"
        class="icon-btn"
        type="button"
        :title="todayOcc.status === STATUS_TODO ? '完成今日记录' : '取消今日完成'"
        :disabled="locked || busy"
        @click="toggleToday"
      >
        <AppIcon :name="todayOcc.status === STATUS_TODO ? 'check' : 'undo'" :size="15" />
      </button>
      <button class="icon-btn" type="button" title="查看历史记录" :disabled="locked" @click="emit('history', task.id)">
        <AppIcon name="clock" :size="15" />
      </button>
      <button
        class="icon-btn"
        type="button"
        :title="task.isActive ? '暂停任务' : '恢复任务'"
        :disabled="locked || busy"
        @click="togglePause"
      >
        <AppIcon :name="task.isActive ? 'pause' : 'play'" :size="14" />
      </button>
      <button class="icon-btn" type="button" title="修改重复规则" :disabled="locked" @click="emit('editRule', summary)">
        <AppIcon name="repeat" :size="14" />
      </button>
      <button class="icon-btn" type="button" title="编辑" :disabled="locked" @click="emit('edit', summary)">
        <AppIcon name="edit" :size="14" />
      </button>
      <button class="icon-btn danger" type="button" title="删除" :disabled="locked" @click="emit('delete', summary)">
        <AppIcon name="trash" :size="14" />
      </button>
    </div>
  </article>
</template>

<style scoped>
.repeat-card {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  padding: 16px 18px;
  transition:
    border-color var(--transition),
    opacity var(--transition);
}
.repeat-card:hover {
  border-color: var(--border-strong);
}
.repeat-card.paused .repeat-title {
  color: var(--text-muted);
}
.repeat-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.repeat-head {
  display: flex;
  align-items: flex-start;
  flex-wrap: wrap;
  gap: 6px;
}
.repeat-title-main {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  flex: 0 1 auto;
  min-width: 0;
  max-width: 100%;
}
.repeat-title {
  flex: 0 1 auto;
  min-width: 0;
  font-size: 14.5px;
  font-weight: 700;
  color: var(--text);
  word-break: break-word;
  overflow-wrap: anywhere;
}
.repeat-desc {
  font-size: 12.5px;
  color: var(--text-secondary);
  line-height: 1.5;
  word-break: break-word;
}
.repeat-meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 12px;
}
.meta-chip {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  font-size: 11.5px;
  color: var(--text-muted);
  white-space: nowrap;
}
.repeat-stats {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(78px, 1fr));
  gap: 8px;
  margin-top: 8px;
}
.stat-item {
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
}
.stat-value {
  font-size: 15px;
  font-weight: 700;
  color: var(--text);
  font-variant-numeric: tabular-nums;
}
.stat-name {
  font-size: 11px;
  color: var(--text-muted);
}
.stat-item.warn .stat-value {
  color: var(--warning);
}
.stat-item.danger .stat-value {
  color: var(--danger);
}
.repeat-actions {
  display: flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
  flex-wrap: wrap;
  justify-content: flex-end;
}
</style>
