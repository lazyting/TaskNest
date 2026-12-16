<script setup lang="ts">
import { computed } from 'vue'

const props = withDefaults(defineProps<{ done: number; total: number; canceled?: number; compact?: boolean }>(), {
  canceled: 0,
  compact: false,
})

const rate = computed(() => (props.total > 0 ? Math.min(1, props.done / props.total) : 0))
const percent = computed(() => Math.round(rate.value * 100))
const allDone = computed(() => props.total > 0 && props.done >= props.total)
</script>

<template>
  <div class="progress" :class="{ compact }">
    <div class="progress-head">
      <span class="progress-title">今日进度</span>
      <span class="progress-count">
        {{ done }} / {{ total }}
        <template v-if="canceled > 0"> · 已取消 {{ canceled }}</template>
      </span>
    </div>
    <div class="progress-track" role="progressbar" :aria-valuenow="percent" aria-valuemin="0" aria-valuemax="100">
      <div class="progress-fill" :class="{ complete: allDone }" :style="{ width: percent + '%' }"></div>
    </div>
    <div v-if="!compact" class="progress-foot">
      {{ total === 0 ? '今天还没有安排任务' : allDone ? '今日任务全部完成，太棒了！' : `完成度 ${percent}%` }}
    </div>
  </div>
</template>

<style scoped>
.progress {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.progress-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
}
.progress-title {
  font-size: 13px;
  font-weight: 700;
  color: var(--text);
}
.progress-count {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}
.progress-track {
  height: 10px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  overflow: hidden;
}
.compact .progress-track {
  height: 7px;
}
.progress-fill {
  height: 100%;
  border-radius: inherit;
  background: var(--accent);
  transition:
    width 320ms cubic-bezier(0.22, 1, 0.36, 1),
    background var(--transition);
}
.progress-fill.complete {
  background: var(--success);
}
.progress-foot {
  font-size: 12px;
  color: var(--text-muted);
}
</style>
