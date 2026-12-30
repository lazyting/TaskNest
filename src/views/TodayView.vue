<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import type { Occurrence, Task } from '@/types/task'
import { TASK_TYPE_REPEAT } from '@/types/task'
import { api } from '@/api'
import { useTaskStore } from '@/stores/taskStore'
import { useSettingsStore } from '@/stores/settingsStore'
import { formatDateCN, todayStr } from '@/utils/format'
import { assignSequence, isOccurrenceCountable } from '@/utils/sequence'
import { toast, toastError } from '@/utils/toast'
import AppIcon from '@/components/AppIcon.vue'
import ProgressBar from '@/components/ProgressBar.vue'
import TaskList from '@/components/TaskList.vue'
import TaskForm from '@/components/TaskForm.vue'
import ConfirmDialog from '@/components/ConfirmDialog.vue'

const emit = defineEmits<{ openHistory: [taskId: number] }>()

const store = useTaskStore()
const settings = useSettingsStore()

const formOpen = ref(false)
const editingTask = ref<Task | null>(null)
const editingOcc = ref<Occurrence | null>(null)
const deleteTarget = ref<{ id: number; title: string; taskType: number } | null>(null)
const deleting = ref(false)
/** 所有手动进行中的普通待办（不受计划日期限制） */
const inProgressItems = ref<Occurrence[]>([])

async function load() {
  try {
    const [, inProgress] = await Promise.all([store.loadToday(), api.listInProgressTasks()])
    inProgressItems.value = inProgress
  } catch (e) {
    toastError(e, '加载今日任务失败')
  }
}
onMounted(load)
watch(() => store.revision, load)

const dateText = computed(() => formatDateCN(store.todayDate || todayStr()))
const hasOverdue = computed(() => store.overdueItems.length > 0)
/**
 * 「进行中」独立区块：只显示尚未出现在逾期 / 今日任务列表里的进行中待办
 * （例如未安排日期或计划在其他日期的任务），避免同一条任务重复出现。
 */
const inProgressExtra = computed(() => {
  const shown = new Set([...store.overdueItems, ...store.todayItems].map((o) => o.id))
  return inProgressItems.value.filter((o) => !shown.has(o.id))
})
const pendingCount = computed(() => Math.max(0, store.progress.total - store.progress.done))
// 整页连续编号：逾期未完成在前，今日任务接着编号；已完成 / 已取消不显示序号也不占号
const overdueSeq = computed(() => assignSequence(store.overdueItems, isOccurrenceCountable, 1))
const todaySeq = computed(() => assignSequence(store.todayItems, isOccurrenceCountable, overdueSeq.value.next))

const deleteMessage = computed(() => {
  const t = deleteTarget.value
  if (!t) return ''
  if (t.taskType === TASK_TYPE_REPEAT) {
    return `确定删除周期任务「${t.title}」吗？它的全部执行记录（含历史记录）也会一并删除，且无法恢复。`
  }
  return `确定删除待办「${t.title}」吗？该操作无法恢复。`
})

function openCreate() {
  if (settings.locked) return
  editingTask.value = null
  editingOcc.value = null
  formOpen.value = true
}

async function openEdit(occ: Occurrence) {
  if (settings.locked) return
  try {
    editingTask.value = await api.getTask(occ.taskId)
    editingOcc.value = occ
    formOpen.value = true
  } catch (e) {
    toastError(e, '打开编辑窗口失败')
  }
}

function askDelete(occ: Occurrence) {
  if (settings.locked) return
  deleteTarget.value = { id: occ.taskId, title: occ.title, taskType: occ.taskType }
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
</script>

<template>
  <section class="view today-view">
    <div class="view-toolbar">
      <div class="view-subtitle">{{ dateText }}</div>
      <div class="view-toolbar-actions">
        <button class="btn btn-primary" type="button" :disabled="settings.locked" @click="openCreate">
          <AppIcon name="plus" :size="16" />新建待办
        </button>
      </div>
    </div>

    <div class="card progress-card">
      <ProgressBar :done="store.progress.done" :total="store.progress.total" :canceled="store.progress.cancelled" />
      <div class="stat-row">
        <div class="stat">
          <span class="stat-num">{{ store.progress.done }}</span>
          <span class="stat-label">已完成</span>
        </div>
        <div class="stat">
          <span class="stat-num">{{ pendingCount }}</span>
          <span class="stat-label">待完成</span>
        </div>
        <div class="stat" :class="{ warn: store.overdueItems.length > 0 }">
          <span class="stat-num">{{ store.overdueItems.length }}</span>
          <span class="stat-label">逾期待办</span>
        </div>
        <div class="stat">
          <span class="stat-num">{{ store.progress.cancelled }}</span>
          <span class="stat-label">已取消</span>
        </div>
      </div>
    </div>

    <div v-if="inProgressExtra.length > 0" class="card in-progress-card">
      <div class="section-title accent">
        <AppIcon name="play" :size="14" />
        进行中
        <span class="count-pill">{{ inProgressExtra.length }}</span>
      </div>
      <TaskList
        :items="inProgressExtra"
        show-date
        show-history
        @edit="openEdit"
        @delete="askDelete"
        @history="emit('openHistory', $event)"
      />
    </div>

    <div v-if="hasOverdue" class="card overdue-card">
      <div class="section-title danger">
        <AppIcon name="alert" :size="15" />
        逾期未完成
        <span class="count-pill">{{ store.overdueItems.length }}</span>
      </div>
      <TaskList
        :items="store.overdueItems"
        :numbers="overdueSeq.numbers"
        show-date
        show-history
        empty-text="没有逾期的任务"
        @edit="openEdit"
        @delete="askDelete"
        @history="emit('openHistory', $event)"
      />
    </div>

    <div class="card">
      <div class="section-title">
        <AppIcon name="today" :size="15" />
        今日任务
        <span class="count-pill">{{ store.todayItems.length }}</span>
      </div>
      <TaskList
        :items="store.todayItems"
        :numbers="todaySeq.numbers"
        show-date
        show-history
        empty-icon="today"
        empty-text="今天还没有任务，点击右上角「新建待办」开始吧"
        @edit="openEdit"
        @delete="askDelete"
        @history="emit('openHistory', $event)"
      />
    </div>

    <TaskForm
      :open="formOpen"
      :task="editingTask"
      :occurrence="editingOcc"
      @close="formOpen = false"
      @saved="formOpen = false"
    />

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
.progress-card {
  display: flex;
  flex-direction: column;
  gap: 18px;
}
.stat-row {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 10px;
}
.stat {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 12px 14px;
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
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
.stat.warn .stat-num {
  color: var(--danger);
}
.overdue-card {
  border-color: color-mix(in srgb, var(--danger) 30%, var(--border));
  background: color-mix(in srgb, var(--danger-soft) 30%, var(--bg-card));
}
.in-progress-card {
  border-color: color-mix(in srgb, var(--accent) 30%, var(--border));
  background: color-mix(in srgb, var(--accent-soft) 22%, var(--bg-card));
}
.in-progress-card .section-title {
  color: var(--accent);
}
.in-progress-card .count-pill {
  background: var(--accent-soft);
  color: var(--accent);
}
</style>
