<script setup lang="ts">
import { ref } from 'vue'
import { formatDateCN } from '@/utils/format'
import AppIcon from './AppIcon.vue'

const props = withDefaults(
  defineProps<{
    modelValue: string
    disabled?: boolean
    placeholder?: string
    ariaLabel?: string
    /** 是否显示清除按钮（用于可选日期，如待办的计划日期） */
    clearable?: boolean
  }>(),
  { disabled: false, placeholder: '年 / 月 / 日', ariaLabel: '选择日期', clearable: false },
)

const emit = defineEmits<{ 'update:modelValue': [value: string] }>()
const nativeEl = ref<HTMLInputElement | null>(null)

function clear() {
  if (props.disabled) return
  emit('update:modelValue', '')
}

function openPicker() {
  if (props.disabled) return
  const el = nativeEl.value as (HTMLInputElement & { showPicker?: () => void }) | null
  if (!el) return
  try {
    if (typeof el.showPicker === 'function') {
      el.showPicker()
      return
    }
  } catch {
    /* 忽略：回退到原生输入 */
  }
  el.focus()
  el.click()
}

function onChange(e: Event) {
  emit('update:modelValue', (e.target as HTMLInputElement).value)
}
</script>

<template>
  <div
    class="date-input input"
    :class="{ 'is-disabled': disabled, 'is-empty': !modelValue }"
    role="button"
    :aria-label="ariaLabel"
    :aria-disabled="disabled"
    @click="openPicker"
  >
    <span class="date-text">{{ modelValue ? formatDateCN(modelValue, false) : placeholder }}</span>
    <button
      v-if="clearable && modelValue && !disabled"
      class="date-clear"
      type="button"
      title="清除日期"
      aria-label="清除日期"
      @click.stop="clear"
    >
      <AppIcon name="x" :size="13" />
    </button>
    <AppIcon name="calendar" :size="15" class="date-icon" />
    <input
      ref="nativeEl"
      class="date-native"
      type="date"
      tabindex="-1"
      :value="modelValue"
      :disabled="disabled"
      :aria-label="ariaLabel"
      @change="onChange"
    />
  </div>
</template>

<style scoped>
.date-input {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  cursor: pointer;
  user-select: none;
}
.date-input.is-empty .date-text {
  color: var(--text-muted);
}
.date-input.is-disabled {
  background: var(--bg-subtle);
  color: var(--text-muted);
  cursor: not-allowed;
  opacity: 0.7;
}
.date-input:not(.is-disabled):hover {
  border-color: var(--accent);
}
.date-text {
  flex: 1;
  min-width: 0;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--text);
}
.date-input.is-empty .date-text,
.date-input.is-disabled .date-text {
  color: var(--text-muted);
}
.date-icon {
  color: var(--text-muted);
  flex-shrink: 0;
}
.date-clear {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  border-radius: 50%;
  color: var(--text-muted);
  flex-shrink: 0;
  transition:
    background var(--transition),
    color var(--transition);
}
.date-clear:hover {
  background: var(--bg-subtle);
  color: var(--text);
}
.date-native {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  padding: 0;
  border: none;
  opacity: 0;
  pointer-events: none;
}
</style>
