<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { api } from '@/api'
import type { WorkItem, WorkItemTaskDraft } from '@/types/workItem'
import { useSettingsStore } from '@/stores/settingsStore'
import { PRIORITY_OPTIONS, kindMeta, statusOptions } from '@/utils/workItem'
import { assignSequence, isWorkItemCountable } from '@/utils/sequence'
import { flashFocusTarget } from '@/utils/focus'
import { toast, toastError } from '@/utils/toast'
import AppIcon from '@/components/AppIcon.vue'
import WorkItemCard from '@/components/WorkItemCard.vue'
import WorkItemForm from '@/components/WorkItemForm.vue'
import TaskForm from '@/components/TaskForm.vue'
import ConfirmDialog from '@/components/ConfirmDialog.vue'

const props = withDefaults(defineProps<{ kind: number; focusId?: number | null }>(), { focusId: null })

const settings = useSettingsStore()

type StatusFilter = 'all' | number
type PriorityFilter = 'all' | number

interface WorkItemEventPayload {
  itemId?: number
  kind?: number
}

const WORK_ITEM_EVENTS = ['work_item:created', 'work_item:updated', 'work_item:deleted'] as const

const meta = computed(() => kindMeta(props.kind))
const items = ref<WorkItem[]>([])
const statusFilter = ref<StatusFilter>('all')
const priorityFilter = ref<PriorityFilter>('all')
const search = ref('')
const debouncedSearch = ref('')

const formOpen = ref(false)
const editingItem = ref<WorkItem | null>(null)
const deleteTarget = ref<WorkItem | null>(null)
const deleting = ref(false)

// 想法转待办：读取后端预填草稿后打开待办表单
const convertOpen = ref(false)
const convertSource = ref<WorkItem | null>(null)
const convertDraft = ref<WorkItemTaskDraft | null>(null)
let preparingConvert = false

let searchTimer: number | undefined
let reloadTimer: number | undefined
const unlisteners: UnlistenFn[] = []

const statusTabs = computed<{ value: StatusFilter; label: string }[]>(() => [
  { value: 'all', label: '全部' },
  ...statusOptions(props.kind).map((s) => ({ value: s.value as StatusFilter, label: s.label })),
])
const hasFilter = computed(
  () => statusFilter.value !== 'all' || priorityFilter.value !== 'all' || !!search.value.trim(),
)
// 整页连续编号：未进入终态的条目参与编号，终态（已解决 / 已关闭 / 完成了 / 先放着）不显示序号
const itemSeq = computed(() =>
  assignSequence(items.value, (item) => isWorkItemCountable(props.kind, item), 1),
)
const deleteMessage = computed(() => {
  const item = deleteTarget.value
  if (!item) return ''
  return `确定删除${meta.value.itemName}「${item.title}」吗？该操作无法恢复。`
})

async function load() {
  try {
    items.value = await api.listWorkItems({
      kind: props.kind,
      status: statusFilter.value === 'all' ? null : statusFilter.value,
      priority: priorityFilter.value === 'all' ? null : priorityFilter.value,
      search: debouncedSearch.value.trim() || null,
    })
    if (props.focusId != null) {
      const id = props.focusId
      await nextTick()
      flashFocusTarget(`[data-work-item-id="${id}"]`)
    }
  } catch (e) {
    toastError(e, `加载${meta.value.label}失败`)
  }
}

// 从全局搜索结果跳转定位：清空筛选确保目标可见，加载后滚动并短暂高亮
watch(
  () => props.focusId,
  (id) => {
    if (id == null) return
    statusFilter.value = 'all'
    priorityFilter.value = 'all'
    search.value = ''
    debouncedSearch.value = ''
    load()
  },
)

/** 后端（界面或 MCP）写入后广播事件，短防抖刷新列表 */
function scheduleReload() {
  window.clearTimeout(reloadTimer)
  reloadTimer = window.setTimeout(load, 60)
}

function onWorkItemEvent(e: { payload: WorkItemEventPayload }) {
  if (e.payload?.kind !== undefined && e.payload.kind !== props.kind) return
  scheduleReload()
}

onMounted(async () => {
  await load()
  if (!isTauri()) return
  try {
    for (const evt of WORK_ITEM_EVENTS) {
      unlisteners.push(await listen<WorkItemEventPayload>(evt, onWorkItemEvent))
    }
  } catch (e) {
    console.error('注册清单事件监听失败', e)
  }
})

onUnmounted(() => {
  window.clearTimeout(searchTimer)
  window.clearTimeout(reloadTimer)
  unlisteners.forEach((u) => u())
})

watch([statusFilter, priorityFilter], load)
watch(search, (v) => {
  window.clearTimeout(searchTimer)
  searchTimer = window.setTimeout(() => {
    debouncedSearch.value = v
    load()
  }, 250)
})

function openCreate() {
  if (settings.locked) return
  editingItem.value = null
  formOpen.value = true
}

function openEdit(item: WorkItem) {
  if (settings.locked) return
  editingItem.value = item
  formOpen.value = true
}

function askDelete(item: WorkItem) {
  if (settings.locked) return
  deleteTarget.value = item
}

async function confirmDelete() {
  const target = deleteTarget.value
  if (!target) return
  deleting.value = true
  try {
    await api.deleteWorkItem(target.id)
    toast(`${meta.value.itemName}已删除`, 'success')
    deleteTarget.value = null
  } catch (e) {
    toastError(e, `删除${meta.value.itemName}失败`)
  } finally {
    deleting.value = false
  }
}

function onSaved() {
  formOpen.value = false
  load()
}

async function openConvert(item: WorkItem) {
  if (settings.locked || preparingConvert) return
  preparingConvert = true
  try {
    const draft = await api.getWorkItemTaskDraft(item.id)
    convertDraft.value = draft
    convertSource.value = item
    convertOpen.value = true
  } catch (e) {
    toastError(e, `读取${meta.value.itemName}失败`)
  } finally {
    preparingConvert = false
  }
}

const convertHint = computed(() => {
  const item = convertSource.value
  if (!item) return ''
  return `来自${meta.value.itemName} #${item.id}「${item.title}」，保存后自动关联（不改变${meta.value.itemName}状态）`
})

function onConvertSaved() {
  convertOpen.value = false
  load()
}

function resetFilters() {
  statusFilter.value = 'all'
  priorityFilter.value = 'all'
  search.value = ''
}
</script>

<template>
  <section class="view work-items-view">
    <div class="view-toolbar">
      <div class="view-subtitle">{{ meta.subtitle }}</div>
      <div class="view-toolbar-actions">
        <button class="btn btn-primary" type="button" :disabled="settings.locked" @click="openCreate">
          <AppIcon name="plus" :size="16" />{{ meta.createLabel }}
        </button>
      </div>
    </div>

    <div class="card filter-card">
      <div class="filter-row">
        <div class="segmented" role="tablist" :aria-label="`按状态筛选${meta.itemName}`">
          <button
            v-for="tab in statusTabs"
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
        <select v-model="priorityFilter" class="input priority-select" aria-label="按优先级筛选">
          <option value="all">全部优先级</option>
          <option v-for="p in PRIORITY_OPTIONS" :key="p.value" :value="p.value">{{ p.label }}</option>
        </select>
        <div class="search-box">
          <AppIcon name="search" :size="15" />
          <input
            v-model="search"
            class="input search-input"
            type="search"
            :placeholder="`搜索${meta.itemName}标题或描述`"
          />
        </div>
      </div>
    </div>

    <div v-if="items.length === 0" class="card">
      <div class="empty-state">
        <div class="empty-icon"><AppIcon :name="meta.icon" :size="22" /></div>
        <div class="empty-text">
          {{ hasFilter ? `没有符合筛选条件的${meta.itemName}，试试调整筛选或搜索关键词` : meta.emptyText }}
        </div>
        <button v-if="hasFilter" class="btn btn-ghost btn-sm" type="button" @click="resetFilters">清除筛选条件</button>
        <button v-else class="btn btn-primary btn-sm" type="button" :disabled="settings.locked" @click="openCreate">
          <AppIcon name="plus" :size="14" />{{ meta.createLabel }}
        </button>
      </div>
    </div>

    <div v-else class="wi-list">
      <WorkItemCard
        v-for="(item, index) in items"
        :key="item.id"
        :data-work-item-id="item.id"
        :item="item"
        :kind="kind"
        :seq="itemSeq.numbers[index] ?? null"
        @edit="openEdit"
        @delete="askDelete"
        @convert="openConvert"
      />
    </div>

    <WorkItemForm :open="formOpen" :kind="kind" :item="editingItem" @close="formOpen = false" @saved="onSaved" />

    <TaskForm
      :open="convertOpen"
      :default-undated="true"
      :source-work-item-id="convertSource?.id ?? null"
      :initial-title="convertDraft?.title ?? ''"
      :initial-description="convertDraft?.description ?? ''"
      :initial-subtasks="convertDraft?.subtasks ?? []"
      :source-hint="convertHint"
      @close="convertOpen = false"
      @saved="onConvertSaved"
    />

    <ConfirmDialog
      :open="!!deleteTarget"
      :title="`删除${meta.itemName}`"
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
.priority-select {
  width: auto;
  height: 36px;
  min-width: 124px;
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
.wi-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
</style>
