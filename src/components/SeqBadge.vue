<script setup lang="ts">
import { computed } from 'vue'
import { useSettingsStore } from '@/stores/settingsStore'

const props = defineProps<{ value: number | null | undefined }>()

const settings = useSettingsStore()

/** 按序号取色：单独规则 > 默认颜色 > 主题强调色（未设置时由 CSS 变量兜底） */
const color = computed(() => (props.value == null ? null : settings.seqColorFor(props.value)))
</script>

<template>
  <span
    v-if="value != null"
    class="seq-badge"
    :style="color ? { '--seq-color': color } : undefined"
    :title="`序号 ${value}`"
    >{{ value }}</span
  >
</template>

<style scoped>
.seq-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 20px;
  height: 20px;
  padding: 0 6px;
  border-radius: var(--radius-pill);
  background: color-mix(in srgb, var(--seq-color, var(--accent)) 14%, transparent);
  color: var(--seq-color, var(--accent));
  font-size: 11.5px;
  font-weight: 700;
  line-height: 1;
  font-variant-numeric: tabular-nums;
  flex-shrink: 0;
}
</style>
