<script setup lang="ts">
import { computed } from 'vue'
import {
  REPEAT_DAILY,
  REPEAT_MONTHLY,
  REPEAT_NONE,
  REPEAT_WEEKLY,
  REPEAT_YEARLY,
  type CalendarKind,
  type RepeatRule,
  type RepeatValue,
  type YearlyDate,
} from '@/types/task'
import {
  LUNAR_DAY_NAMES,
  LUNAR_MONTH_NAMES,
  MAX_MONTHLY_DAYS,
  MAX_YEARLY_DATES,
  daysInMonth,
  nextYearlyEntry,
  ruleToText,
} from '@/utils/repeat'
import AppIcon from './AppIcon.vue'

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
const monthlyDays = computed(() => (rule.value && rule.value.type === 'monthly' ? rule.value.days : []))
const yearlyDates = computed(() => (rule.value && rule.value.type === 'yearly' ? rule.value.dates : []))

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
      return { type: 'monthly', days: [now.getDate()] }
    case REPEAT_YEARLY:
      return { type: 'yearly', dates: [{ month: now.getMonth() + 1, day: now.getDate(), calendar: 'solar' }] }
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
  emit('update:modelValue', {
    repeatType: REPEAT_WEEKLY,
    rule: { type: 'weekly', weekdays: [...set].sort((a, b) => a - b) },
  })
}

// ---------------- 每月（支持多条，最多 5 条） ----------------

function emitMonthly(days: number[]) {
  emit('update:modelValue', { repeatType: REPEAT_MONTHLY, rule: { type: 'monthly', days } })
}

function setMonthlyDay(index: number, e: Event) {
  const day = Number((e.target as HTMLSelectElement).value)
  const days = [...monthlyDays.value]
  days[index] = day
  emitMonthly(days)
}

function addMonthlyDay() {
  if (props.disabled || monthlyDays.value.length >= MAX_MONTHLY_DAYS) return
  const used = new Set(monthlyDays.value)
  let candidate = new Date().getDate()
  for (let i = 0; i < 31; i++) {
    if (!used.has(candidate)) break
    candidate = (candidate % 31) + 1
  }
  emitMonthly([...monthlyDays.value, candidate])
}

function removeMonthlyDay(index: number) {
  if (props.disabled || monthlyDays.value.length <= 1) return
  emitMonthly(monthlyDays.value.filter((_, i) => i !== index))
}

// ---------------- 每年（支持多条，最多 5 条，公历 / 农历） ----------------

function emitYearly(dates: YearlyDate[]) {
  emit('update:modelValue', { repeatType: REPEAT_YEARLY, rule: { type: 'yearly', dates } })
}

function updateYearly(index: number, patch: Partial<YearlyDate>) {
  emitYearly(yearlyDates.value.map((item, i) => (i === index ? { ...item, ...patch } : item)))
}

function setYearlyCalendar(index: number, e: Event) {
  const calendar = (e.target as HTMLSelectElement).value as CalendarKind
  const item = yearlyDates.value[index]
  const maxDay = calendar === 'lunar' ? 30 : daysInMonth(item.month, 2024)
  updateYearly(index, { calendar, day: Math.min(item.day, maxDay) })
}

function setYearlyMonth(index: number, e: Event) {
  const month = Number((e.target as HTMLSelectElement).value)
  const item = yearlyDates.value[index]
  const maxDay = item.calendar === 'lunar' ? 30 : daysInMonth(month, 2024)
  updateYearly(index, { month, day: Math.min(item.day, maxDay) })
}

function setYearlyDay(index: number, e: Event) {
  updateYearly(index, { day: Number((e.target as HTMLSelectElement).value) })
}

function addYearlyDate() {
  if (props.disabled || yearlyDates.value.length >= MAX_YEARLY_DATES) return
  emitYearly([...yearlyDates.value, nextYearlyEntry(yearlyDates.value)])
}

function removeYearlyDate(index: number) {
  if (props.disabled || yearlyDates.value.length <= 1) return
  emitYearly(yearlyDates.value.filter((_, i) => i !== index))
}

function monthOptions(calendar: CalendarKind) {
  if (calendar === 'lunar') return LUNAR_MONTH_NAMES.map((label, i) => ({ value: i + 1, label }))
  return Array.from({ length: 12 }, (_, i) => ({ value: i + 1, label: `${i + 1} 月` }))
}

function dayOptions(item: YearlyDate) {
  if (item.calendar === 'lunar') return LUNAR_DAY_NAMES.map((label, i) => ({ value: i + 1, label }))
  const max = daysInMonth(item.month, 2024)
  return Array.from({ length: max }, (_, i) => ({ value: i + 1, label: `${i + 1} 日` }))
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

    <!-- 每周：多选星期 -->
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

    <!-- 每月：支持多个日期，最多 5 条 -->
    <div v-else-if="rule && rule.type === 'monthly'" class="repeat-detail">
      <span class="detail-label">每月重复日期（最多 {{ MAX_MONTHLY_DAYS }} 条）</span>
      <div class="entry-list">
        <div v-for="(day, idx) in monthlyDays" :key="idx" class="entry-row">
          <span class="entry-prefix">每月</span>
          <select
            class="input select-sm"
            :value="day"
            :disabled="disabled"
            :aria-label="`每月日期 ${idx + 1}`"
            @change="setMonthlyDay(idx, $event)"
          >
            <option v-for="d in 31" :key="d" :value="d">{{ d }} 日</option>
          </select>
          <button
            class="icon-btn entry-remove"
            type="button"
            title="移除该日期"
            :disabled="disabled || monthlyDays.length <= 1"
            @click="removeMonthlyDay(idx)"
          >
            <AppIcon name="x" :size="14" />
          </button>
        </div>
      </div>
      <button
        class="btn btn-ghost btn-sm add-entry"
        type="button"
        :disabled="disabled || monthlyDays.length >= MAX_MONTHLY_DAYS"
        @click="addMonthlyDay"
      >
        <AppIcon name="plus" :size="14" />添加日期（{{ monthlyDays.length }}/{{ MAX_MONTHLY_DAYS }}）
      </button>
      <p v-if="monthlyDays.some((d) => d >= 29)" class="field-hint">当月没有所选日期时，按当月最后一天执行。</p>
    </div>

    <!-- 每年：支持多条，最多 5 条，每条可选公历或农历 -->
    <div v-else-if="rule && rule.type === 'yearly'" class="repeat-detail">
      <span class="detail-label">每年重复日期（最多 {{ MAX_YEARLY_DATES }} 条，支持公历 / 农历）</span>
      <div class="entry-list">
        <div v-for="(item, idx) in yearlyDates" :key="idx" class="entry-row">
          <select
            class="input select-sm select-calendar"
            :value="item.calendar"
            :disabled="disabled"
            :aria-label="`日期 ${idx + 1} 历法`"
            @change="setYearlyCalendar(idx, $event)"
          >
            <option value="solar">公历</option>
            <option value="lunar">农历</option>
          </select>
          <select
            class="input select-sm"
            :value="item.month"
            :disabled="disabled"
            :aria-label="`日期 ${idx + 1} 月份`"
            @change="setYearlyMonth(idx, $event)"
          >
            <option v-for="opt in monthOptions(item.calendar)" :key="opt.value" :value="opt.value">{{ opt.label }}</option>
          </select>
          <select
            class="input select-sm"
            :value="item.day"
            :disabled="disabled"
            :aria-label="`日期 ${idx + 1} 日`"
            @change="setYearlyDay(idx, $event)"
          >
            <option v-for="opt in dayOptions(item)" :key="opt.value" :value="opt.value">{{ opt.label }}</option>
          </select>
          <button
            class="icon-btn entry-remove"
            type="button"
            title="移除该日期"
            :disabled="disabled || yearlyDates.length <= 1"
            @click="removeYearlyDate(idx)"
          >
            <AppIcon name="x" :size="14" />
          </button>
        </div>
      </div>
      <button
        class="btn btn-ghost btn-sm add-entry"
        type="button"
        :disabled="disabled || yearlyDates.length >= MAX_YEARLY_DATES"
        @click="addYearlyDate"
      >
        <AppIcon name="plus" :size="14" />添加日期（{{ yearlyDates.length }}/{{ MAX_YEARLY_DATES }}）
      </button>
      <p v-if="yearlyDates.some((d) => d.calendar === 'solar' && d.month === 2 && d.day === 29)" class="field-hint">
        2 月 29 日在非闰年按 2 月 28 日执行。
      </p>
      <p v-if="yearlyDates.some((d) => d.calendar === 'lunar')" class="field-hint">
        农历日期按非闰月匹配；农历三十在小月（29 天）时按当月最后一天执行。
      </p>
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
.entry-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.entry-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
}
.entry-prefix {
  font-size: 12.5px;
  color: var(--text-muted);
  min-width: 28px;
}
.entry-remove {
  width: 28px;
  height: 28px;
}
.add-entry {
  align-self: flex-start;
}
.select-sm {
  width: auto;
  height: 32px;
  padding: 0 8px;
  font-size: 13px;
}
.select-calendar {
  min-width: 64px;
}
.rule-preview {
  font-size: 12px;
  font-weight: 600;
  color: var(--text-secondary);
}
</style>
