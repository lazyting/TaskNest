<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import type { Occurrence, Task } from '@/types/task'
import { STATUS_CANCELLED, STATUS_DONE } from '@/types/task'
import { api } from '@/api'
import { useTaskStore } from '@/stores/taskStore'
import { addDaysStr, formatDateCN, todayStr } from '@/utils/format'
import { assignSequence, isOccurrenceCountable } from '@/utils/sequence'
import { toastError } from '@/utils/toast'
import AppIcon from '@/components/AppIcon.vue'
import DateInput from '@/components/DateInput.vue'
import TaskList from '@/components/TaskList.vue'

const props = withDefaults(defineProps<{ initialTaskId?: number | null }>(), { initialTaskId: null })

type StatusFilter = 'all' | 0 | 1 | 2

const store = useTaskStore()
const tasks = ref<Task[]>([])
const taskId = ref<number | null>(props.initialTaskId)
const status = ref<StatusFilter>('all')
const fromDate = ref('')
const toDate = ref('')
const loading = ref(false)
const activeRange = ref<'all' | '7' | '30' | 'custom'>('all')

const STATUS_OPTIONS: { value: StatusFilter; label: string }[] = [
  { value: 'all', label: '全部状态' },
  { value: 1, label: '已完成' },
  { value: 0, label: '待办' },
  { value: 2, label: '已取消' },
]

async function loadTasks() {
  try {
    const list = await api.getTasks()
    tasks.value = list.map((s) => s.task)
  } catch {
    /* 下拉列表加载失败不影响记录展示 */
  }
}

async function load() {
  loading.value = true
  try {
    await store.loadHistory({
      taskId: taskId.value,
      status: status.value === 'all' ? null : status.value,
      fromDate: fromDate.value || null,
      toDate: toDate.value || null,
    })
  } catch (e) {
    toastError(e, '加载历史记录失败')
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  await loadTasks()
  await load()
})

watch(
  () => store.revision,
  () => {
    void loadTasks()
    void load()
  },
)

watch(
  () => props.initialTaskId,
  (v) => {
    taskId.value = v ?? null
  },
)

watch([taskId, status, fromDate, toDate], load)

function setRange(days: number | null) {
  if (days === null) {
    activeRange.value = 'all'
    fromDate.value = ''
    toDate.value = ''
  } else {
    activeRange.value = days === 7 ? '7' : '30'
    toDate.value = todayStr()
    fromDate.value = addDaysStr(todayStr(), -(days - 1))
  }
}

function onManualDate() {
  activeRange.value = 'custom'
}

function clearFilters() {
  taskId.value = null
  status.value = 'all'
  setRange(null)
}

const hasFilter = computed(
  () => taskId.value !== null || status.value !== 'all' || !!fromDate.value || !!toDate.value,
)

const stats = computed(() => {
  const list = store.history
  return {
    total: list.length,
    done: list.filter((o) => o.status === STATUS_DONE).length,
    onTime: list.filter((o) => o.overdueState === 'on_time' || o.overdueState === 'early').length,
    late: list.filter((o) => o.overdueState === 'late').length,
    overdue: list.filter((o) => o.overdueState === 'overdue').length,
    cancelled: list.filter((o) => o.status === STATUS_CANCELLED).length,
  }
})

const grouped = computed(() => {
  const map = new Map<string, Occurrence[]>()
  for (const o of store.history) {
    // 无日期待办不进入历史记录（后端已过滤，这里做类型兜底）
    if (!o.planDate) continue
    const arr = map.get(o.planDate)
    if (arr) arr.push(o)
    else map.set(o.planDate, [o])
  }
  // 整页连续编号：跨日期分组延续，已完成 / 已取消不显示序号也不占号
  let seq = 1
  return [...map.entries()].map(([date, items]) => {
    const assigned = assignSequence(items, isOccurrenceCountable, seq)
    seq = assigned.next
    return {
      date,
      items,
      numbers: assigned.numbers,
      done: items.filter((i) => i.status === STATUS_DONE).length,
      total: items.filter((i) => i.status !== STATUS_CANCELLED).length,
    }
  })
})
</script>

<template>
  <section class="view history-view">
    <div class="view-toolbar">
      <div class="view-subtitle">查看每个执行记录的实际完成时间、延期情况与基础统计</div>
      <div class="view-toolbar-actions">
        <button v-if="hasFilter" class="btn btn-ghost btn-sm" type="button" @click="clearFilters">
          <AppIcon name="x" :size="14" />清除筛选
        </button>
      </div>
    </div>

    <div class="card filter-card">
      <div class="filter-row">
        <div class="filter-item">
          <label class="filter-label" for="history-task">任务</label>
          <select id="history-task" v-model="taskId" class="input filter-select">
            <option :value="null">全部任务</option>
            <option v-for="t in tasks" :key="t.id" :value="t.id">{{ t.title }}</option>
          </select>
        </div>
        <div class="filter-item">
          <label class="filter-label" for="history-status">状态</label>
          <select id="history-status" v-model="status" class="input filter-select">
            <option v-for="opt in STATUS_OPTIONS" :key="String(opt.value)" :value="opt.value">{{ opt.label }}</option>
          </select>
        </div>
        <div class="filter-item">
          <span class="filter-label">开始日期</span>
          <DateInput v-model="fromDate" class="filter-date" aria-label="开始日期" @update:model-value="onManualDate" />
        </div>
        <div class="filter-item">
          <span class="filter-label">结束日期</span>
          <DateInput v-model="toDate" class="filter-date" aria-label="结束日期" @update:model-value="onManualDate" />
        </div>
        <div class="filter-item">
          <span class="filter-label">快捷范围</span>
          <div class="segmented">
            <button class="seg-btn" :class="{ active: activeRange === 'all' }" type="button" @click="setRange(null)">全部</button>
            <button class="seg-btn" :class="{ active: activeRange === '7' }" type="button" @click="setRange(7)">近 7 天</button>
            <button class="seg-btn" :class="{ active: activeRange === '30' }" type="button" @click="setRange(30)">近 30 天</button>
          </div>
        </div>
      </div>
    </div>

    <div class="stats-grid">
      <div class="stat-card">
        <span class="stat-num">{{ stats.total }}</span>
        <span class="stat-label">记录总数</span>
      </div>
      <div class="stat-card success">
        <span class="stat-num">{{ stats.done }}</span>
        <span class="stat-label">已完成</span>
      </div>
      <div class="stat-card success">
        <span class="stat-num">{{ stats.onTime }}</span>
        <span class="stat-label">按时 / 提前完成</span>
      </div>
      <div class="stat-card warning">
        <span class="stat-num">{{ stats.late }}</span>
        <span class="stat-label">延期完成</span>
      </div>
      <div class="stat-card danger">
        <span class="stat-num">{{ stats.overdue }}</span>
        <span class="stat-label">逾期待办</span>
      </div>
      <div class="stat-card">
        <span class="stat-num">{{ stats.cancelled }}</span>
        <span class="stat-label">已取消</span>
      </div>
    </div>

    <div v-if="grouped.length === 0" class="card">
      <div class="empty-state">
        <div class="empty-icon"><AppIcon name="clock" :size="22" /></div>
        <div class="empty-text">{{ loading ? '正在加载…' : hasFilter ? '没有符合条件的历史记录' : '暂无历史记录，完成任务后会在这里留下执行记录' }}</div>
      </div>
    </div>

    <div v-else class="history-groups">
      <div v-for="g in grouped" :key="g.date" class="history-group">
        <div class="group-head">
          <span class="group-date">{{ formatDateCN(g.date) }}</span>
          <span class="group-count">完成 {{ g.done }} / {{ g.total }}</span>
        </div>
        <div class="card group-card">
          <TaskList :items="g.items" :numbers="g.numbers" :show-actions="false" :show-history="false" />
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.filter-card {
  padding: 14px 16px;
}
.filter-row {
  display: flex;
  align-items: flex-end;
  flex-wrap: wrap;
  gap: 12px;
}
.filter-item {
  display: flex;
  flex-direction: column;
  gap: 5px;
  min-width: 0;
}
.filter-label {
  font-size: 12px;
  font-weight: 600;
  color: var(--text-muted);
}
.filter-select {
  height: 34px;
  min-width: 140px;
  max-width: 220px;
  font-size: 13px;
}
.filter-date {
  height: 34px;
  width: 172px;
  font-size: 13px;
}
.stats-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
  gap: 10px;
}
.stat-card {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 12px 14px;
  border-radius: var(--radius-md);
  background: var(--bg-card);
  border: 1px solid var(--border);
  box-shadow: var(--shadow-card);
}
.stat-num {
  font-size: 22px;
  font-weight: 700;
  line-height: 1.2;
  color: var(--text);
  font-variant-numeric: tabular-nums;
}
.stat-label {
  font-size: 12px;
  color: var(--text-muted);
}
.stat-card.success .stat-num {
  color: var(--success);
}
.stat-card.warning .stat-num {
  color: var(--warning);
}
.stat-card.danger .stat-num {
  color: var(--danger);
}
.history-groups {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.group-head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 2px 8px;
}
.group-date {
  font-size: 13.5px;
  font-weight: 700;
  color: var(--text);
}
.group-count {
  margin-left: auto;
  font-size: 12px;
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}
.group-card {
  padding: 8px;
}
</style>
