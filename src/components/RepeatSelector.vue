<script setup lang="ts">
import { computed } from 'vue'
import {
  REPEAT_DAILY,
  REPEAT_MONTHLY,
  REPEAT_NONE,
  REPEAT_WEEKLY,
  REPEAT_YEARLY,
  type RepeatRule,
  type RepeatValue,
} from '@/types/task'
import { daysInMonth, ruleToText } from '@/utils/repeat'

const props = withDefaults(defineProps<{ modelValue: RepeatValue; disabled?: boolean; allowNone?: boolean }>(), {
  disabled: false,
  allowNone: true,
})

const emit = defineEmits<{ 'update:modelValue': [value: RepeatValue] }>()

const ALL_TYPES = [
  { value: REPEAT_NONE, label: '不重复' },
  { value: REPEAT_DAILY, label: '每天' },
  { value: REPEAT_WEEKLY, label: '每周' },
  { value: REPEAT_MONTHLY, label: '每月' },
  { value: REPEAT_YEARLY, label: '每年' },
]
const TYPES = computed(() => (props.allowNone ? ALL_TYPES : ALL_TYPES.filter((t) => t.value !== REPEAT_NONE)))

const WEEKDAY_OPTIONS = [
  { value: 1, label: '一' },
  { value: 2, label: '二' },
  { value: 3, label: '三' },
  { value: 4, label: '四' },
  { value: 5, label: '五' },
  { value: 6, label: '六' },
  { value: 7, label: '日' },
]

const rule = computed(() => props.modelValue.rule)
const yearlyDayCount = computed(() => {
  const r = rule.value
  if (r && r.type === 'yearly') return daysInMonth(r.month, 2024)
  return 31
})

function defaultRuleFor(type: number): RepeatRule | null {
  const now = new Date()
  switch (type) {
    case REPEAT_DAILY:
      return { type: 'daily' }
    case REPEAT_WEEKLY: {
      const weekday = now.getDay() === 0 ? 7 : now.getDay()
      return { type: 'weekly', weekdays: [weekday] }
    }
    case REPEAT_MONTHLY:
      return { type: 'monthly', day: now.getDate() }
    case REPEAT_YEARLY:
      return { type: 'yearly', month: now.getMonth() + 1, day: now.getDate() }
    default:
      return null
  }
}

function selectType(type: number) {
  if (props.disabled || type === props.modelValue.repeatType) return
  emit('update:modelValue', { repeatType: type, rule: defaultRuleFor(type) })
}

function toggleWeekday(day: number) {
  const r = rule.value
  if (props.disabled || !r || r.type !== 'weekly') return
  const set = new Set(r.weekdays)
  if (set.has(day)) set.delete(day)
  else set.add(day)
  emit('update:modelValue', { repeatType: REPEAT_WEEKLY, rule: { type: 'weekly', weekdays: [...set].sort((a, b) => a - b) } })
}

function setMonthlyDay(e: Event) {
  const day = Number((e.target as HTMLSelectElement).value)
  emit('update:modelValue', { repeatType: REPEAT_MONTHLY, rule: { type: 'monthly', day } })
}

function setYearlyMonth(e: Event) {
  const month = Number((e.target as HTMLSelectElement).value)
  const r = rule.value
  let day = r && r.type === 'yearly' ? r.day : 1
  const maxDay = daysInMonth(month, 2024)
  if (day > maxDay) day = maxDay
  emit('update:modelValue', { repeatType: REPEAT_YEARLY, rule: { type: 'yearly', month, day } })
}

function setYearlyDay(e: Event) {
  const r = rule.value
  if (!r || r.type !== 'yearly') return
  const day = Number((e.target as HTMLSelectElement).value)
  emit('update:modelValue', { repeatType: REPEAT_YEARLY, rule: { type: 'yearly', month: r.month, day } })
}
</script>

<template>
  <div class="repeat-selector" :class="{ disabled }">
    <div class="segmented" role="radiogroup" aria-label="重复类型">
      <button
        v-for="t in TYPES"
        :key="t.value"
        type="button"
        role="radio"
        class="seg-btn"
        :class="{ active: modelValue.repeatType === t.value }"
        :aria-checked="modelValue.repeatType === t.value"
        :disabled="disabled"
        @click="selectType(t.value)"
      >
        {{ t.label }}
      </button>
    </div>

    <div v-if="rule && rule.type === 'weekly'" class="repeat-detail">
      <span class="detail-label">每周重复日（可多选）</span>
      <div class="weekday-row">
        <button
          v-for="w in WEEKDAY_OPTIONS"
          :key="w.value"
          type="button"
          class="weekday-chip"
          :class="{ active: rule.weekdays.includes(w.value) }"
          :disabled="disabled"
          :aria-pressed="rule.weekdays.includes(w.value)"
          @click="toggleWeekday(w.value)"
        >
          {{ w.label }}
        </button>
      </div>
      <p v-if="rule.weekdays.length === 0" class="field-hint warn">请至少选择一天</p>
    </div>

    <div v-else-if="rule && rule.type === 'monthly'" class="repeat-detail inline">
      <span class="detail-label">每月</span>
      <select class="input select-sm" :value="rule.day" :disabled="disabled" aria-label="每月日期" @change="setMonthlyDay">
        <option v-for="d in 31" :key="d" :value="d">{{ d }} 日</option>
      </select>
      <span v-if="rule.day >= 29" class="inline-hint">当月没有 {{ rule.day }} 日时，按当月最后一天执行</span>
    </div>

    <div v-else-if="rule && rule.type === 'yearly'" class="repeat-detail inline">
      <span class="detail-label">每年</span>
      <select class="input select-sm" :value="rule.month" :disabled="disabled" aria-label="月份" @change="setYearlyMonth">
        <option v-for="m in 12" :key="m" :value="m">{{ m }} 月</option>
      </select>
      <select class="input select-sm" :value="rule.day" :disabled="disabled" aria-label="日期" @change="setYearlyDay">
        <option v-for="d in yearlyDayCount" :key="d" :value="d">{{ d }} 日</option>
      </select>
      <span v-if="rule.month === 2 && rule.day === 29" class="inline-hint">非闰年按 2 月 28 日执行</span>
    </div>

    <p v-if="rule" class="rule-preview">重复规则：{{ ruleToText(rule) }}</p>
  </div>
</template>

<style scoped>
.repeat-selector {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.repeat-detail {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
}
.repeat-detail.inline {
  flex-direction: row;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}
.detail-label {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text-secondary);
}
.weekday-row {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}
.weekday-chip {
  width: 34px;
  height: 34px;
  border-radius: 50%;
  border: 1px solid var(--border-strong);
  background: var(--bg-card);
  color: var(--text-secondary);
  font-size: 13px;
  font-weight: 600;
  transition:
    background var(--transition),
    color var(--transition),
    border-color var(--transition);
}
.weekday-chip:hover:not(:disabled):not(.active) {
  border-color: var(--accent);
  color: var(--accent);
}
.weekday-chip.active {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--accent-contrast);
}
.select-sm {
  width: auto;
  height: 32px;
  padding: 0 8px;
  font-size: 13px;
}
.inline-hint {
  font-size: 12px;
  color: var(--text-muted);
}
.rule-preview {
  font-size: 12px;
  font-weight: 600;
  color: var(--text-secondary);
}
</style>
