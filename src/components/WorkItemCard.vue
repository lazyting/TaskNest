<script setup lang="ts">
import { computed, ref } from 'vue'
import { api } from '@/api'
import type { WorkItem } from '@/types/workItem'
import { useSettingsStore } from '@/stores/settingsStore'
import { formatDateTimeCN } from '@/utils/format'
import {
  closedVerb,
  isClosedStatus,
  priorityLabel,
  priorityTone,
  statusLabel,
  statusOptions,
  statusTone,
} from '@/utils/workItem'
import { WORK_ITEM_KIND_REQUIREMENT } from '@/types/workItem'
import { toast, toastError } from '@/utils/toast'
import AppIcon from './AppIcon.vue'
import SeqBadge from './SeqBadge.vue'

const props = withDefaults(
  defineProps<{
    item: WorkItem
    kind: number
    /** 列表序号；null 表示已进入终态，不显示序号 */
    seq?: number | null
  }>(),
  { seq: null },
)
const emit = defineEmits<{ edit: [item: WorkItem]; delete: [item: WorkItem]; convert: [item: WorkItem] }>()

const settings = useSettingsStore()
const busy = ref(false)

const statuses = computed(() => statusOptions(props.kind))
const closed = computed(() => isClosedStatus(props.kind, props.item.status))
const closedText = computed(() =>
  props.item.closedAt
    ? `${closedVerb(props.kind, props.item.status)} ${formatDateTimeCN(props.item.closedAt)}`
    : '',
)

/** 关联待办的状态文案（0 待办，1 已完成，2 已取消） */
function linkedStatusLabel(status: number): string {
  if (status === 1) return '已完成'
  if (status === 2) return '已取消'
  return '待办中'
}

/** 卡片内快速切换状态：调用与编辑表单相同的更新接口，后端会广播事件触发列表刷新 */
async function onStatusChange(e: Event) {
  const select = e.target as HTMLSelectElement
  const next = Number(select.value)
  if (next === props.item.status) return
  if (settings.locked || busy.value) {
    select.value = String(props.item.status)
    return
  }
  busy.value = true
  try {
    await api.updateWorkItem({
      id: props.item.id,
      title: props.item.title,
      description: props.item.description,
      priority: props.item.priority,
      status: next,
    })
    toast(`状态已更新为「${statusLabel(props.kind, next)}」`, 'success')
  } catch (err) {
    select.value = String(props.item.status)
    toastError(err, '更新状态失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="card wi-card" :class="[`prio-${item.priority}`, { closed }]">
    <div class="wi-main">
      <div class="wi-title-row">
        <!-- 序号与标题固定同一行：宽度不足时标题在自身区域内换行 -->
        <div class="wi-title-main">
          <SeqBadge :value="seq" />
          <span class="wi-title" :title="item.title">{{ item.title }}</span>
        </div>
        <span class="tag" :class="`tone-${priorityTone(item.priority)}`">{{ priorityLabel(item.priority) }}</span>
        <span class="tag" :class="`tone-${statusTone(kind, item.status)}`">{{ statusLabel(kind, item.status) }}</span>
      </div>
      <p v-if="item.description" class="wi-desc">{{ item.description }}</p>
      <div class="wi-meta">
        <span class="meta-chip">#{{ item.id }}</span>
        <span class="meta-chip">创建于 {{ formatDateTimeCN(item.createdAt) }}</span>
        <span class="meta-chip">更新于 {{ formatDateTimeCN(item.updatedAt) }}</span>
        <span v-if="closedText" class="meta-chip closed-chip">
          <AppIcon name="check" :size="11" />{{ closedText }}
        </span>
        <span
          v-for="task in item.linkedTasks"
          :key="task.id"
          class="meta-chip linked-chip"
          :title="`待办 #${task.id}：${task.title}`"
        >
          <AppIcon name="list" :size="11" />已转待办 #{{ task.id }} · {{ linkedStatusLabel(task.status) }}
        </span>
      </div>
    </div>

    <div class="wi-side">
      <select
        class="input wi-status-select"
        :value="item.status"
        :disabled="settings.locked || busy"
        :aria-label="`更改状态：${item.title}`"
        @change="onStatusChange"
      >
        <option v-for="s in statuses" :key="s.value" :value="s.value">{{ s.label }}</option>
      </select>
      <div class="wi-actions">
        <button
          v-if="kind === WORK_ITEM_KIND_REQUIREMENT"
          class="btn btn-ghost btn-sm convert-btn"
          type="button"
          title="转为待办"
          :disabled="settings.locked"
          @click="emit('convert', item)"
        >
          <AppIcon name="list" :size="13" />转待办
        </button>
        <button class="icon-btn" type="button" title="编辑" :disabled="settings.locked" @click="emit('edit', item)">
          <AppIcon name="edit" :size="14" />
        </button>
        <button class="icon-btn danger" type="button" title="删除" :disabled="settings.locked" @click="emit('delete', item)">
          <AppIcon name="trash" :size="14" />
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.wi-card {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  padding: 14px 18px;
}
/* 高优先级 / 紧急：卡片左侧用主题色条提示 */
.wi-card.prio-2 {
  box-shadow: inset 3px 0 0 var(--warning), var(--shadow-card);
}
.wi-card.prio-3 {
  box-shadow: inset 3px 0 0 var(--danger), var(--shadow-card);
}
.wi-card.closed .wi-title {
  color: var(--text-secondary);
}

.wi-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 5px;
}
.wi-title-row {
  display: flex;
  align-items: flex-start;
  flex-wrap: wrap;
  gap: 6px;
}
.wi-title-main {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  flex: 0 1 auto;
  min-width: 0;
  max-width: 100%;
}
.wi-title {
  flex: 0 1 auto;
  min-width: 0;
  font-size: 14.5px;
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
.wi-desc {
  margin: 0;
  font-size: 13px;
  color: var(--text-secondary);
  line-height: 1.55;
  white-space: pre-wrap;
  word-break: break-word;
  overflow: hidden;
  text-overflow: ellipsis;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
}
.wi-meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 12px;
  margin-top: 2px;
}
.meta-chip {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  font-size: 11.5px;
  color: var(--text-muted);
  white-space: nowrap;
}
.closed-chip {
  color: var(--text-secondary);
}
.linked-chip {
  color: var(--accent);
}

.wi-side {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 8px;
  flex-shrink: 0;
}
.wi-status-select {
  width: auto;
  min-width: 98px;
  height: 32px;
  padding: 0 26px 0 10px;
  font-size: 12.5px;
  font-weight: 500;
}
.wi-actions {
  display: flex;
  align-items: center;
  gap: 4px;
  opacity: 0.55;
  transition: opacity var(--transition);
}
.convert-btn {
  height: 28px;
  padding: 0 8px;
  gap: 4px;
  font-size: 12px;
}
.convert-btn:disabled {
  opacity: 0.5;
}
.wi-card:hover .wi-actions,
.wi-card:focus-within .wi-actions {
  opacity: 1;
}

@media (max-width: 560px) {
  .wi-card {
    flex-direction: column;
  }
  .wi-side {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    width: 100%;
  }
}
</style>
