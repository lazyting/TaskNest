<script setup lang="ts">
import type { Occurrence } from '@/types/task'
import type { SequenceNumbers } from '@/utils/sequence'
import TaskItem from './TaskItem.vue'
import AppIcon from './AppIcon.vue'

withDefaults(
  defineProps<{
    items: Occurrence[]
    /** 与 items 一一对应的序号（null 表示不显示序号）；不传则不显示序号 */
    numbers?: SequenceNumbers
    compact?: boolean
    showDate?: boolean
    showActions?: boolean
    showHistory?: boolean
    emptyIcon?: string
    emptyText?: string
  }>(),
  {
    numbers: undefined,
    compact: false,
    showDate: false,
    showActions: true,
    showHistory: false,
    emptyIcon: 'today',
    emptyText: '暂无任务',
  },
)

const emit = defineEmits<{
  edit: [occ: Occurrence]
  delete: [occ: Occurrence]
  history: [taskId: number]
}>()
</script>

<template>
  <div class="task-list" :class="{ compact }">
    <TransitionGroup name="task-fade">
      <TaskItem
        v-for="(item, index) in items"
        :key="item.id"
        :occurrence="item"
        :seq="numbers?.[index] ?? null"
        :compact="compact"
        :show-date="showDate"
        :show-actions="showActions"
        :show-history="showHistory"
        @edit="emit('edit', $event)"
        @delete="emit('delete', $event)"
        @history="emit('history', $event)"
      />
    </TransitionGroup>
    <div v-if="items.length === 0" class="empty-state">
      <div class="empty-icon"><AppIcon :name="emptyIcon" :size="22" /></div>
      <div class="empty-text">{{ emptyText }}</div>
    </div>
  </div>
</template>

<style scoped>
.task-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.task-list.compact {
  gap: 0;
}
</style>
