<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import type { Occurrence, Task, TaskSummary } from '@/types/task'
import { REPEAT_DAILY, STATUS_CANCELLED, STATUS_DONE, STATUS_TODO, TASK_TYPE_NORMAL, TASK_TYPE_REPEAT } from '@/types/task'
import { api } from '@/api'
import { useTaskStore } from '@/stores/taskStore'
import { useSettingsStore } from '@/stores/settingsStore'
import { assignSequence, isOccurrenceCountable, isRepeatSummaryCountable } from '@/utils/sequence'
import { flashFocusTarget } from '@/utils/focus'
import { toast, toastError } from '@/utils/toast'
import AppIcon from '@/components/AppIcon.vue'
import TaskItem from '@/components/TaskItem.vue'
import TaskForm from '@/components/TaskForm.vue'
import RuleEditModal from '@/components/RuleEditModal.vue'
import RepeatTaskCard from '@/components/RepeatTaskCard.vue'
import ConfirmDialog from '@/components/ConfirmDialog.vue'

const props = withDefaults(defineProps<{ focusId?: number | null }>(), { focusId: null })
const emit = defineEmits<{ openHistory: [taskId: number] }>()

const store = useTaskStore()
const settings = useSettingsStore()

type StatusFilter = 'all' | 0 | 1 | 2
type TypeFilter = 'all' | 0 | 1
type DateFilter = 'all' | 'dated' | 'undated'

const STATUS_TABS: { value: StatusFilter; label: string }[] = [
  { value: 'all', label: '全部' },
  { value: STATUS_TODO, label: '待办' },
  { value: STATUS_DONE, label: '已完成' },
  { value: STATUS_CANCELLED, label: '已取消' },
]
const TYPE_TABS: { value: TypeFilter; label: string }[] = [
  { value: 'all', label: '全部类型' },
  { value: TASK_TYPE_NORMAL, label: '普通待办' },
  { value: TASK_TYPE_REPEAT, label: '周期任务' },
]

const statusFilter = ref<StatusFilter>('all')
const typeFilter = ref<TypeFilter>('all')
const dateFilter = ref<DateFilter>('all')
const search = ref('')
const debouncedSearch = ref('')
let searchTimer: number | undefined

const formOpen = ref(false)
const formRepeatType = ref(0)
const editingTask = ref<Task | null>(null)
const editingOcc = ref<Occurrence | null>(null)
const ruleTarget = ref<Task | null>(null)
const deleteTarget = ref<{ id: number; title: string; taskType: number } | null>(null)
const deleting = ref(false)

async function focusCurrent() {
  await nextTick()
  if (props.focusId != null) flashFocusTarget(`[data-task-id="${props.focusId}"]`)
}

async function load() {
  try {
    await store.loadAllTasks({
      status: statusFilter.value === 'all' ? null : statusFilter.value,
      taskType: typeFilter.value === 'all' ? null : typeFilter.value,
      search: debouncedSearch.value.trim() || null,
      undated: dateFilter.value === 'all' ? null : dateFilter.value === 'undated',
    })
    if (props.focusId != null) await focusCurrent()
  } catch (e) {
    toastError(e, '加载任务列表失败')
  }
}

// 从全局搜索结果跳转定位：清空筛选确保目标可见，加载后滚动并短暂高亮
watch(
  () => props.focusId,
  (id) => {
    if (id == null) return
    statusFilter.value = 'all'
    typeFilter.value = 'all'
    dateFilter.value = 'all'
    search.value = ''
    debouncedSearch.value = ''
    load()
  },
)

onMounted(load)
watch(() => store.revision, load)
watch([statusFilter, typeFilter, dateFilter], load)
watch(search, (v) => {
  window.clearTimeout(searchTimer)
  searchTimer = window.setTimeout(() => {
    debouncedSearch.value = v
    load()
  }, 250)
})

const normalSummaries = computed(() =>
  store.allTasks
    .filter((s) => s.task.taskType === TASK_TYPE_NORMAL && !!s.normalOccurrence)
    .map((s) => ({ summary: s, occ: s.normalOccurrence as Occurrence })),
)
const repeatSummaries = computed(() => store.allTasks.filter((s) => s.task.taskType === TASK_TYPE_REPEAT))
// 整页连续编号：普通待办在前，周期任务接着编号；已完成 / 已取消 / 今日已完成不显示序号也不占号
const normalSeq = computed(() =>
  assignSequence(normalSummaries.value, (item) => isOccurrenceCountable(item.occ), 1),
)
const repeatSeq = computed(() =>
  assignSequence(repeatSummaries.value, isRepeatSummaryCountable, normalSeq.value.next),
)
const isEmpty = computed(() => normalSummaries.value.length === 0 && repeatSummaries.value.length === 0)
const hasFilter = computed(
  () =>
    statusFilter.value !== 'all' ||
    typeFilter.value !== 'all' ||
    dateFilter.value !== 'all' ||
    !!search.value.trim(),
)

const deleteMessage = computed(() => {
  const t = deleteTarget.value
  if (!t) return ''
  if (t.taskType === TASK_TYPE_REPEAT) {
    return `确定删除周期任务「${t.title}」吗？它的全部执行记录（含历史记录）也会一并删除，且无法恢复。`
  }
  return `确定删除待办「${t.title}」吗？该操作无法恢复。`
})

function openCreate(type: number) {
  if (settings.locked) return
  editingTask.value = null
  editingOcc.value = null
  formRepeatType.value = type
  formOpen.value = true
}

async function openEditNormal(occ: Occurrence) {
  if (settings.locked) return
  try {
    editingTask.value = await api.getTask(occ.taskId)
    editingOcc.value = occ
    formRepeatType.value = 0
    formOpen.value = true
  } catch (e) {
    toastError(e, '打开编辑窗口失败')
  }
}

function openEditRepeat(summary: TaskSummary) {
  if (settings.locked) return
  editingTask.value = summary.task
  editingOcc.value = null
  formRepeatType.value = REPEAT_DAILY
  formOpen.value = true
}

function askDelete(occ: Occurrence) {
  if (settings.locked) return
  deleteTarget.value = { id: occ.taskId, title: occ.title, taskType: occ.taskType }
}

function askDeleteRepeat(summary: TaskSummary) {
  if (settings.locked) return
  deleteTarget.value = { id: summary.task.id, title: summary.task.title, taskType: TASK_TYPE_REPEAT }
}

async function confirmDelete() {
  const target = deleteTarget.value
  if (!target) return
  deleting.value = true
  try {
    await store.removeTask(target.id)
    toast('任务已删除', 'success')
    deleteTarget.value = null
  } catch (e) {
    toastError(e, '删除任务失败')
  } finally {
    deleting.value = false
  }
}

function resetFilters() {
  statusFilter.value = 'all'
  typeFilter.value = 'all'
  dateFilter.value = 'all'
  search.value = ''
}
</script>

<template>
  <section class="view all-tasks-view">
    <div class="view-toolbar">
      <div class="view-subtitle">统一管理普通待办（含未安排）与周期任务模板</div>
      <div class="view-toolbar-actions">
        <button class="btn btn-ghost" type="button" :disabled="settings.locked" @click="openCreate(TASK_TYPE_REPEAT)">
          <AppIcon name="repeat" :size="15" />新建周期任务
        </button>
        <button class="btn btn-primary" type="button" :disabled="settings.locked" @click="openCreate(TASK_TYPE_NORMAL)">
          <AppIcon name="plus" :size="16" />新建待办
        </button>
      </div>
    </div>

    <div class="card filter-card">
      <div class="filter-row">
        <div class="segmented" role="tablist" aria-label="按状态筛选">
          <button
            v-for="tab in STATUS_TABS"
            :key="String(tab.value)"
            class="seg-btn"
            :class="{ active: statusFilter === tab.value }"
            type="button"
            role="tab"
            :aria-selected="statusFilter === tab.value"
            @click="statusFilter = tab.value"
          >
            {{ tab.label }}
          </button>
        </div>
        <div class="segmented" role="tablist" aria-label="按类型筛选">
          <button
            v-for="tab in TYPE_TABS"
            :key="String(tab.value)"
            class="seg-btn"
            :class="{ active: typeFilter === tab.value }"
            type="button"
            role="tab"
            :aria-selected="typeFilter === tab.value"
            @click="typeFilter = tab.value"
          >
            {{ tab.label }}
          </button>
        </div>
        <select v-model="dateFilter" class="input date-filter-select" aria-label="按日期筛选">
          <option value="all">全部日期</option>
          <option value="dated">有日期</option>
          <option value="undated">未安排</option>
        </select>
        <div class="search-box">
          <AppIcon name="search" :size="15" />
          <input v-model="search" class="input search-input" type="search" placeholder="搜索任务名称或描述" />
        </div>
      </div>
    </div>

    <div v-if="isEmpty" class="card">
      <div class="empty-state">
        <div class="empty-icon"><AppIcon name="list" :size="22" /></div>
        <div class="empty-text">
          {{ hasFilter ? '没有符合筛选条件的任务，试试调整筛选或搜索关键词' : '还没有任务，点击右上角新建一个待办或周期任务吧' }}
        </div>
        <button v-if="hasFilter" class="btn btn-ghost btn-sm" type="button" @click="resetFilters">清除筛选条件</button>
      </div>
    </div>

    <template v-else>
      <div v-if="normalSummaries.length > 0" class="card">
        <div class="section-title">
          <AppIcon name="today" :size="15" />
          普通待办
          <span class="count-pill">{{ normalSummaries.length }}</span>
        </div>
        <div class="normal-list">
          <TaskItem
            v-for="(item, index) in normalSummaries"
            :key="item.summary.task.id"
            :data-task-id="item.summary.task.id"
            :occurrence="item.occ"
            :seq="normalSeq.numbers[index] ?? null"
            show-date
            show-history
            @edit="openEditNormal"
            @delete="askDelete"
            @history="emit('openHistory', $event)"
          />
        </div>
      </div>

      <div v-if="repeatSummaries.length > 0" class="repeat-group">
        <div class="section-title group-title">
          <AppIcon name="repeat" :size="15" />
          周期任务
          <span class="count-pill">{{ repeatSummaries.length }}</span>
        </div>
        <RepeatTaskCard
          v-for="(s, index) in repeatSummaries"
          :key="s.task.id"
          :data-task-id="s.task.id"
          :summary="s"
          :seq="repeatSeq.numbers[index] ?? null"
          @history="emit('openHistory', $event)"
          @edit-rule="ruleTarget = $event.task"
          @edit="openEditRepeat"
          @delete="askDeleteRepeat"
        />
      </div>
    </template>

    <TaskForm
      :open="formOpen"
      :task="editingTask"
      :occurrence="editingOcc"
      :initial-repeat-type="formRepeatType"
      default-undated
      @close="formOpen = false"
      @saved="formOpen = false"
    />

    <RuleEditModal :open="!!ruleTarget" :task="ruleTarget" @close="ruleTarget = null" @saved="ruleTarget = null" />

    <ConfirmDialog
      :open="!!deleteTarget"
      title="删除任务"
      :message="deleteMessage"
      confirm-text="删除"
      danger
      :busy="deleting"
      @cancel="deleteTarget = null"
      @confirm="confirmDelete"
    />
  </section>
</template>

<style scoped>
.filter-card {
  padding: 14px 16px;
}
.filter-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px 12px;
}
.date-filter-select {
  width: auto;
  height: 36px;
  min-width: 112px;
}
.search-box {
  position: relative;
  flex: 1;
  min-width: 180px;
  display: flex;
  align-items: center;
  color: var(--text-muted);
}
.search-box .app-icon {
  position: absolute;
  left: 11px;
  pointer-events: none;
}
.search-input {
  padding-left: 34px;
  height: 36px;
}
.normal-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.repeat-group {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.group-title {
  margin-bottom: 2px;
  padding: 0 2px;
}
</style>
