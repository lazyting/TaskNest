<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import type { DaySummary } from '@/types/task'
import { useTaskStore } from '@/stores/taskStore'
import { formatDateCN, parseDateStr, toDateStr, todayStr } from '@/utils/format'
import { assignSequence, isOccurrenceCountable } from '@/utils/sequence'
import { toastError } from '@/utils/toast'
import AppIcon from '@/components/AppIcon.vue'
import TaskList from '@/components/TaskList.vue'

const store = useTaskStore()
const today = todayStr()
const initial = new Date()

const year = ref(initial.getFullYear())
const month = ref(initial.getMonth() + 1)
const selected = ref(today)
const loading = ref(false)

const WEEK_HEADERS = ['一', '二', '三', '四', '五', '六', '日']

interface CalendarCell {
  date: string
  day: number
  inMonth: boolean
}

const grid = computed<CalendarCell[]>(() => {
  const first = new Date(year.value, month.value - 1, 1)
  const offset = (first.getDay() + 6) % 7 // 周一作为一周的第一天
  const cells: CalendarCell[] = []
  for (let i = 0; i < 42; i++) {
    const d = new Date(year.value, month.value - 1, 1 - offset + i)
    cells.push({ date: toDateStr(d), day: d.getDate(), inMonth: d.getMonth() === month.value - 1 })
  }
  return cells
})

const summaryMap = computed<Record<string, DaySummary>>(() => {
  const map: Record<string, DaySummary> = {}
  for (const d of store.calendarDays) map[d.date] = d
  return map
})

const selectedSummary = computed(() => summaryMap.value[selected.value] ?? null)
// 选中日期的执行记录连续编号：待办显示序号，已完成 / 已取消不显示序号也不占号
const daySeq = computed(() => assignSequence(store.selectedOccurrences, isOccurrenceCountable, 1))

function effectiveTotal(s: DaySummary): number {
  return Math.max(0, s.total - s.cancelled)
}

function cellStatus(date: string): string {
  const s = summaryMap.value[date]
  if (!s) return ''
  const eff = effectiveTotal(s)
  if (eff > 0) {
    if (s.done >= eff) return 'all-done'
    if (s.done > 0) return 'some-done'
    return date < today ? 'missed' : 'pending'
  }
  return ''
}

function cellBadge(date: string): string {
  const s = summaryMap.value[date]
  if (!s) return ''
  const eff = effectiveTotal(s)
  return eff > 0 ? `${s.done}/${eff}` : ''
}

/** 日历格显示的农历文本（初一显示月名，其余显示日名） */
function cellLunar(date: string): string {
  return summaryMap.value[date]?.lunarText ?? ''
}

async function loadMonth() {
  loading.value = true
  try {
    await store.loadCalendar(year.value, month.value)
  } catch (e) {
    toastError(e, '加载日历数据失败')
  } finally {
    loading.value = false
  }
}

async function loadDay() {
  try {
    await store.loadDay(selected.value)
  } catch (e) {
    toastError(e, '加载当日记录失败')
  }
}

async function reload() {
  await loadMonth()
  await loadDay()
}

onMounted(reload)
watch(() => store.revision, reload)

async function changeMonth(delta: number) {
  const d = new Date(year.value, month.value - 1 + delta, 1)
  year.value = d.getFullYear()
  month.value = d.getMonth() + 1
  const sel = parseDateStr(selected.value)
  if (sel.getFullYear() !== year.value || sel.getMonth() !== month.value - 1) {
    const now = new Date()
    const inView = now.getFullYear() === year.value && now.getMonth() === month.value - 1
    selected.value = inView ? today : toDateStr(new Date(year.value, month.value - 1, 1))
  }
  await reload()
}

async function goToday() {
  const now = new Date()
  year.value = now.getFullYear()
  month.value = now.getMonth() + 1
  selected.value = today
  await reload()
}

async function selectDay(date: string) {
  const d = parseDateStr(date)
  const monthChanged = d.getFullYear() !== year.value || d.getMonth() !== month.value - 1
  if (monthChanged) {
    year.value = d.getFullYear()
    month.value = d.getMonth() + 1
    selected.value = date
    await reload()
  } else {
    selected.value = date
    await loadDay()
  }
}
</script>

<template>
  <section class="view calendar-view">
    <div class="view-toolbar">
      <div class="month-nav">
        <button class="icon-btn" type="button" aria-label="上个月" @click="changeMonth(-1)">
          <AppIcon name="chevronLeft" :size="18" />
        </button>
        <span class="month-title">{{ year }} 年 {{ month }} 月</span>
        <button class="icon-btn" type="button" aria-label="下个月" @click="changeMonth(1)">
          <AppIcon name="chevronRight" :size="18" />
        </button>
        <button class="btn btn-ghost btn-sm" type="button" @click="goToday">回到今天</button>
      </div>
      <div class="legend">
        <span class="legend-item"><i class="dot all-done"></i>全部完成</span>
        <span class="legend-item"><i class="dot some-done"></i>部分完成</span>
        <span class="legend-item"><i class="dot missed"></i>有遗漏</span>
        <span class="legend-item"><i class="dot pending"></i>待进行</span>
      </div>
    </div>

    <div class="calendar-layout">
      <div class="card calendar-card" :class="{ loading }">
        <div class="week-row">
          <div v-for="w in WEEK_HEADERS" :key="w" class="week-cell">{{ w }}</div>
        </div>
        <div class="days-grid">
          <button
            v-for="cell in grid"
            :key="cell.date"
            type="button"
            class="day-cell"
            :class="[
              cellStatus(cell.date) ? `status-${cellStatus(cell.date)}` : '',
              { outside: !cell.inMonth, today: cell.date === today, selected: cell.date === selected },
            ]"
            :title="formatDateCN(cell.date)"
            @click="selectDay(cell.date)"
          >
            <span class="day-num">{{ cell.day }}</span>
            <span v-if="cellLunar(cell.date)" class="day-lunar">{{ cellLunar(cell.date) }}</span>
            <span v-if="cellBadge(cell.date)" class="day-badge">{{ cellBadge(cell.date) }}</span>
          </button>
        </div>
      </div>

      <div class="card day-panel">
        <div class="day-panel-head">
          <div class="section-title day-title">
            <AppIcon name="calendar" :size="15" />
            {{ formatDateCN(selected) }}
            <span v-if="selectedSummary?.lunarFull" class="day-lunar-full">农历{{ selectedSummary.lunarFull }}</span>
          </div>
          <div v-if="selectedSummary && selectedSummary.total > 0" class="day-counts">
            <span class="tag tone-success">完成 {{ selectedSummary.done }}</span>
            <span class="tag tone-accent">待办 {{ selectedSummary.pending }}</span>
            <span v-if="selectedSummary.cancelled > 0" class="tag tone-muted">取消 {{ selectedSummary.cancelled }}</span>
          </div>
        </div>
        <TaskList
          :items="store.selectedOccurrences"
          :numbers="daySeq.numbers"
          :show-actions="false"
          empty-icon="calendar"
          empty-text="这一天没有任务记录"
        />
      </div>
    </div>
  </section>
</template>

<style scoped>
.month-nav {
  display: flex;
  align-items: center;
  gap: 6px;
}
.month-title {
  min-width: 118px;
  text-align: center;
  font-size: 16px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}
.legend {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px 14px;
  font-size: 12px;
  color: var(--text-muted);
}
.legend-item {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}
.dot {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  display: inline-block;
}
.dot.all-done {
  background: var(--success);
}
.dot.some-done {
  background: var(--accent);
}
.dot.missed {
  background: var(--danger);
}
.dot.pending {
  background: var(--border-strong);
}
.calendar-layout {
  display: grid;
  grid-template-columns: minmax(0, 1.25fr) minmax(280px, 1fr);
  gap: 16px;
  align-items: start;
}
@media (max-width: 980px) {
  .calendar-layout {
    grid-template-columns: 1fr;
  }
}
.calendar-card {
  padding: 16px;
}
.calendar-card.loading {
  opacity: 0.7;
}
.week-row {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  margin-bottom: 6px;
}
.week-cell {
  padding: 4px 0;
  text-align: center;
  font-size: 12px;
  font-weight: 600;
  color: var(--text-muted);
}
.days-grid {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: 4px;
}
.day-cell {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 1px;
  min-height: 66px;
  padding: 4px 2px;
  border-radius: var(--radius-sm);
  border: 1px solid transparent;
  background: transparent;
  transition:
    background var(--transition),
    border-color var(--transition);
}
.day-cell:hover {
  background: var(--bg-subtle);
}
.day-num {
  font-size: 14px;
  font-weight: 600;
  color: var(--text);
  line-height: 1.2;
  font-variant-numeric: tabular-nums;
}
.day-cell.outside .day-num {
  color: var(--text-muted);
  opacity: 0.55;
}
.day-lunar {
  font-size: 10px;
  line-height: 1.15;
  color: var(--text-muted);
  white-space: nowrap;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
}
.day-cell.outside .day-lunar {
  opacity: 0.55;
}
.day-cell.selected .day-lunar {
  color: var(--accent-contrast);
  opacity: 0.9;
}
.day-lunar-full {
  font-size: 12px;
  font-weight: 500;
  color: var(--text-muted);
  margin-left: 4px;
}
.day-badge {
  font-size: 10px;
  font-weight: 700;
  line-height: 1.2;
  padding: 1px 6px;
  border-radius: var(--radius-pill);
  font-variant-numeric: tabular-nums;
}
.day-cell.status-all-done .day-badge {
  background: var(--success-soft);
  color: var(--success);
}
.day-cell.status-some-done .day-badge {
  background: var(--accent-soft);
  color: var(--accent);
}
.day-cell.status-missed .day-badge {
  background: var(--danger-soft);
  color: var(--danger);
}
.day-cell.status-pending .day-badge {
  background: var(--bg-subtle);
  color: var(--text-muted);
}
.day-cell.status-all-done {
  background: color-mix(in srgb, var(--success-soft) 55%, transparent);
}
.day-cell.status-missed {
  background: color-mix(in srgb, var(--danger-soft) 55%, transparent);
}
.day-cell.today {
  border-color: var(--accent);
}
.day-cell.today .day-num {
  color: var(--accent);
}
.day-cell.selected {
  background: var(--accent);
}
.day-cell.selected .day-num {
  color: var(--accent-contrast);
}
.day-cell.selected .day-badge {
  background: rgba(255, 255, 255, 0.24);
  color: var(--accent-contrast);
}
.day-cell.selected.outside .day-num {
  color: var(--accent-contrast);
  opacity: 0.8;
}
.day-panel {
  min-height: 360px;
}
.day-panel-head {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-bottom: 12px;
}
.day-title {
  margin-bottom: 0;
}
.day-counts {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
</style>
