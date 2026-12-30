<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import type { Task, TaskSummary } from '@/types/task'
import { REPEAT_DAILY } from '@/types/task'
import { useTaskStore } from '@/stores/taskStore'
import { useSettingsStore } from '@/stores/settingsStore'
import { assignSequence, isRepeatSummaryCountable } from '@/utils/sequence'
import { flashFocusTarget } from '@/utils/focus'
import { toast, toastError } from '@/utils/toast'
import AppIcon from '@/components/AppIcon.vue'
import RepeatTaskCard from '@/components/RepeatTaskCard.vue'
import TaskForm from '@/components/TaskForm.vue'
import RuleEditModal from '@/components/RuleEditModal.vue'
import ConfirmDialog from '@/components/ConfirmDialog.vue'

const props = withDefaults(defineProps<{ focusId?: number | null }>(), { focusId: null })
const emit = defineEmits<{ openHistory: [taskId: number] }>()

const store = useTaskStore()
const settings = useSettingsStore()

const formOpen = ref(false)
const editingTask = ref<Task | null>(null)
const ruleTarget = ref<Task | null>(null)
const deleteTarget = ref<TaskSummary | null>(null)
const deleting = ref(false)

async function load() {
  try {
    await store.loadRepeatTasks()
    if (props.focusId != null) {
      const id = props.focusId
      await nextTick()
      flashFocusTarget(`[data-task-id="${id}"]`)
    }
  } catch (e) {
    toastError(e, '加载周期任务失败')
  }
}
// 从全局搜索结果跳转定位
watch(
  () => props.focusId,
  (id) => {
    if (id != null) load()
  },
)
onMounted(load)
watch(() => store.revision, load)

const activeCount = computed(() => store.repeatTasks.filter((s) => s.task.isActive).length)
const pausedCount = computed(() => store.repeatTasks.length - activeCount.value)
// 整页连续编号：今日记录已完成 / 已取消的周期任务不显示序号也不占号
const repeatSeq = computed(() => assignSequence(store.repeatTasks, isRepeatSummaryCountable, 1))

const deleteMessage = computed(() => {
  const s = deleteTarget.value
  if (!s) return ''
  return `确定删除周期任务「${s.task.title}」吗？它的全部执行记录（共 ${s.total} 条，含历史记录）也会一并删除，且无法恢复。`
})

function openCreate() {
  if (settings.locked) return
  editingTask.value = null
  formOpen.value = true
}

function openEdit(summary: TaskSummary) {
  if (settings.locked) return
  editingTask.value = summary.task
  formOpen.value = true
}

async function confirmDelete() {
  const target = deleteTarget.value
  if (!target) return
  deleting.value = true
  try {
    await store.removeTask(target.task.id)
    toast('周期任务已删除', 'success')
    deleteTarget.value = null
  } catch (e) {
    toastError(e, '删除周期任务失败')
  } finally {
    deleting.value = false
  }
}
</script>

<template>
  <section class="view repeat-view">
    <div class="view-toolbar">
      <div class="view-subtitle">每天、每周、每月、每年重复执行，每一次都有独立的完成记录</div>
      <div class="view-toolbar-actions">
        <button class="btn btn-primary" type="button" :disabled="settings.locked" @click="openCreate">
          <AppIcon name="plus" :size="16" />新建周期任务
        </button>
      </div>
    </div>

    <div v-if="store.repeatTasks.length > 0" class="overview">
      <div class="overview-chip">
        <span class="overview-num">{{ store.repeatTasks.length }}</span>
        <span class="overview-label">全部周期任务</span>
      </div>
      <div class="overview-chip success">
        <span class="overview-num">{{ activeCount }}</span>
        <span class="overview-label">进行中</span>
      </div>
      <div class="overview-chip warning">
        <span class="overview-num">{{ pausedCount }}</span>
        <span class="overview-label">已暂停</span>
      </div>
    </div>

    <div v-if="store.repeatTasks.length === 0" class="card">
      <div class="empty-state">
        <div class="empty-icon"><AppIcon name="repeat" :size="22" /></div>
        <div class="empty-text">还没有周期任务。例如「每天阅读 30 分钟」「每周一、三、五运动」，每次执行都会独立记录。</div>
        <button class="btn btn-primary btn-sm" type="button" :disabled="settings.locked" @click="openCreate">
          <AppIcon name="plus" :size="14" />新建周期任务
        </button>
      </div>
    </div>

    <div v-else class="repeat-list">
      <RepeatTaskCard
        v-for="(s, index) in store.repeatTasks"
        :key="s.task.id"
        :data-task-id="s.task.id"
        :summary="s"
        :seq="repeatSeq.numbers[index] ?? null"
        :stats="store.repeatStats[s.task.id] ?? null"
        show-stats
        @history="emit('openHistory', $event)"
        @edit-rule="ruleTarget = $event.task"
        @edit="openEdit"
        @delete="deleteTarget = $event"
      />
    </div>

    <TaskForm
      :open="formOpen"
      :task="editingTask"
      :initial-repeat-type="REPEAT_DAILY"
      @close="formOpen = false"
      @saved="formOpen = false"
    />

    <RuleEditModal :open="!!ruleTarget" :task="ruleTarget" @close="ruleTarget = null" @saved="ruleTarget = null" />

    <ConfirmDialog
      :open="!!deleteTarget"
      title="删除周期任务"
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
.overview {
  display: flex;
  gap: 12px;
  flex-wrap: wrap;
}
.overview-chip {
  display: flex;
  align-items: baseline;
  gap: 8px;
  padding: 10px 16px;
  border-radius: var(--radius-md);
  background: var(--bg-card);
  border: 1px solid var(--border);
  box-shadow: var(--shadow-card);
}
.overview-num {
  font-size: 20px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}
.overview-chip.success .overview-num {
  color: var(--success);
}
.overview-chip.warning .overview-num {
  color: var(--warning);
}
.overview-label {
  font-size: 12.5px;
  color: var(--text-muted);
}
.repeat-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
</style>
