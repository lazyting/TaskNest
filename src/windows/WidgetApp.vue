<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { api } from '@/api'
import { useTaskStore } from '@/stores/taskStore'
import { useSettingsStore } from '@/stores/settingsStore'
import { todayStr } from '@/utils/format'
import { assignSequence, isOccurrenceCountable } from '@/utils/sequence'
import { errorMessage, toast } from '@/utils/toast'
import AppIcon from '@/components/AppIcon.vue'
import AppBackground from '@/components/AppBackground.vue'
import WindowToolbar from '@/components/WindowToolbar.vue'
import ProgressBar from '@/components/ProgressBar.vue'
import TaskList from '@/components/TaskList.vue'
import LockOverlay from '@/components/LockOverlay.vue'
import ReminderPanel from '@/components/ReminderPanel.vue'

const store = useTaskStore()
const settings = useSettingsStore()

const adding = ref(false)
const newTitle = ref('')
const saving = ref(false)
const quickInput = ref<HTMLInputElement | null>(null)
const showOverdue = ref(false)

async function load() {
  try {
    await store.loadToday()
  } catch (e) {
    console.error('加载今日任务失败', e)
  }
}

onMounted(load)
watch(() => store.revision, load)

const hasOverdue = computed(() => store.overdueItems.length > 0)

// 整页连续编号：逾期未完成在前，今日任务接着编号；已完成 / 已取消不显示序号也不占号
const overdueSeq = computed(() => assignSequence(store.overdueItems, isOccurrenceCountable, 1))
const todaySeq = computed(() => assignSequence(store.todayItems, isOccurrenceCountable, overdueSeq.value.next))

async function startAdd() {
  if (settings.locked) return
  adding.value = true
  await nextTick()
  quickInput.value?.focus()
}

function cancelAdd() {
  adding.value = false
  newTitle.value = ''
}

async function submitAdd() {
  const title = newTitle.value.trim()
  if (saving.value) return
  if (!title) {
    cancelAdd()
    return
  }
  saving.value = true
  try {
    const today = store.todayDate || todayStr()
    // 快速添加：计划日期为今天，截止日期默认为今天；未选择时间 → 当天 23:59:59
    await api.createTask({ title, planDate: today, dueDate: today })
    newTitle.value = ''
    adding.value = false
    toast('已添加到今日待办', 'success', 1800)
  } catch (e) {
    toast(errorMessage(e, '添加失败'), 'error')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div class="widget-shell">
    <AppBackground variant="widget" />
    <WindowToolbar />

    <section class="widget-progress">
      <ProgressBar
        :done="store.progress.done"
        :total="store.progress.total"
        :canceled="store.progress.cancelled"
        compact
      />
    </section>

    <main class="widget-main">
      <ReminderPanel />
      <div v-if="hasOverdue" class="widget-overdue">
        <button class="overdue-toggle" type="button" :aria-expanded="showOverdue" @click="showOverdue = !showOverdue">
          <AppIcon name="alert" :size="13" />
          <span>逾期未完成 {{ store.overdueItems.length }} 项</span>
          <AppIcon :name="showOverdue ? 'chevronLeft' : 'chevronRight'" :size="13" class="chevron" :class="{ open: showOverdue }" />
        </button>
        <div v-if="showOverdue" class="overdue-list">
          <TaskList :items="store.overdueItems" :numbers="overdueSeq.numbers" compact show-date :show-actions="false" empty-text="没有逾期任务" />
        </div>
      </div>

      <TaskList
        :items="store.todayItems"
        :numbers="todaySeq.numbers"
        compact
        show-date
        :show-actions="false"
        empty-icon="today"
        empty-text="今天暂无待办，点击下方按钮快速添加"
      />
    </main>

    <footer class="widget-footer">
      <div v-if="adding" class="quick-add-row">
        <input
          ref="quickInput"
          v-model="newTitle"
          class="quick-input"
          type="text"
          maxlength="200"
          placeholder="输入待办名称，回车保存"
          autocomplete="off"
          @keydown.enter.prevent="submitAdd"
          @keydown.esc="cancelAdd"
        />
        <button class="icon-btn primary" type="button" :disabled="saving" title="保存" @click="submitAdd">
          <AppIcon name="check" :size="15" />
        </button>
        <button class="icon-btn" type="button" title="取消" @click="cancelAdd">
          <AppIcon name="x" :size="15" />
        </button>
      </div>
      <button v-else class="quick-add-btn" type="button" @click="startAdd">
        <AppIcon name="plus" :size="15" />快速添加今日待办
      </button>
    </footer>

    <LockOverlay />
  </div>
</template>

<style scoped>
.widget-shell {
  position: relative;
  isolation: isolate;
  display: flex;
  flex-direction: column;
  height: 100vh;
  overflow: hidden;
  border-radius: 16px;
  color: var(--text);
  /* 透明度作用于整个框的背景层：0% 时背景/边框/阴影全部透明，仅保留文字 */
  background: color-mix(in srgb, var(--bg) var(--window-opacity-pct), transparent);
  border: 1px solid color-mix(in srgb, var(--border) var(--window-opacity-pct), transparent);
  box-shadow: 0 10px 36px color-mix(in srgb, rgba(0, 0, 0, 0.22) var(--window-opacity-pct), transparent);
}

.widget-progress {
  padding: 6px 14px 8px;
}

.widget-main {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 4px 10px 10px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.widget-overdue {
  padding: 4px;
  border-radius: var(--radius-sm);
  background: color-mix(in srgb, var(--danger-soft) var(--window-opacity-pct), transparent);
  border: 1px solid color-mix(in srgb, var(--danger) calc(22% * var(--window-opacity)), transparent);
}
.overdue-toggle {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: 4px 6px;
  color: var(--danger);
  font-size: 12px;
  font-weight: 600;
  text-align: left;
}
.overdue-toggle span {
  flex: 1;
}
.overdue-toggle .chevron.open {
  transform: rotate(90deg);
}
.chevron {
  transition: transform var(--transition);
}
.overdue-list {
  margin-top: 2px;
}

.widget-footer {
  padding: 10px 12px 12px;
  border-top: 1px solid color-mix(in srgb, var(--border) var(--window-opacity-pct), transparent);
  background: color-mix(in srgb, var(--bg-card) var(--card-opacity-pct), transparent);
}

.quick-add-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  width: 100%;
  height: 36px;
  border-radius: var(--radius-sm);
  border: 1px dashed color-mix(in srgb, var(--border-strong) var(--window-opacity-pct), transparent);
  color: var(--text-secondary);
  font-size: 13px;
  font-weight: 600;
  transition:
    border-color var(--transition),
    color var(--transition),
    background var(--transition);
}
.quick-add-btn:hover {
  border-color: var(--accent);
  color: var(--accent);
  background: var(--accent-soft);
}

.quick-add-row {
  display: flex;
  align-items: center;
  gap: 4px;
}
.quick-input {
  flex: 1;
  min-width: 0;
  height: 34px;
  padding: 0 10px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--accent);
  background: color-mix(in srgb, var(--bg-card) var(--card-opacity-pct), transparent);
  color: var(--text);
  outline: none;
  font-size: 13px;
  box-shadow: 0 0 0 3px var(--accent-soft);
}
.quick-input::placeholder {
  color: var(--text-muted);
}
</style>
