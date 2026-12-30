<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import type { Occurrence, TaskScheduleLog } from '@/types/task'
import { api } from '@/api'
import { todayStr } from '@/utils/format'
import {
  describeScheduleLog,
  dueAfterStartError,
  occurrenceScheduleText,
  startTimeError,
} from '@/utils/schedule'
import { errorMessage, toast } from '@/utils/toast'
import AppIcon from './AppIcon.vue'
import DateInput from './DateInput.vue'

const props = defineProps<{ open: boolean; occurrence: Occurrence }>()
const emit = defineEmits<{ close: [] }>()

const planDate = ref('')
const planTime = ref('')
const dueDate = ref('')
const dueTime = ref('')
const logs = ref<TaskScheduleLog[]>([])
const error = ref('')
const saving = ref(false)

const originalText = computed(() => occurrenceScheduleText(props.occurrence))

watch(
  () => props.open,
  async (open) => {
    if (!open) return
    planDate.value = todayStr()
    planTime.value = ''
    dueDate.value = ''
    dueTime.value = ''
    error.value = ''
    saving.value = false
    logs.value = []
    try {
      logs.value = await api.getTaskScheduleLogs(props.occurrence.taskId)
    } catch {
      /* 轨迹加载失败不阻塞重开 */
    }
  },
  { immediate: true },
)

// 清空截止日期时同时清空截止时间
watch(dueDate, (value) => {
  if (!value) dueTime.value = ''
})

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape' && props.open && !saving.value) emit('close')
}
onMounted(() => window.addEventListener('keydown', onKey))
onUnmounted(() => window.removeEventListener('keydown', onKey))

async function submit() {
  if (saving.value) return
  error.value = ''
  if (!planDate.value) {
    error.value = '请选择新的开始日期'
    return
  }
  const startErr = startTimeError(planDate.value, planTime.value)
  if (startErr) {
    error.value = startErr
    return
  }
  if (dueDate.value) {
    const dueErr = dueAfterStartError(planDate.value, planTime.value, dueDate.value, dueTime.value)
    if (dueErr) {
      error.value = dueErr
      return
    }
  }
  saving.value = true
  try {
    await api.reopenTask({
      occurrenceId: props.occurrence.id,
      planDate: planDate.value,
      planTime: planTime.value || null,
      dueDate: dueDate.value || null,
      dueTime: dueDate.value ? dueTime.value || null : null,
    })
    toast('已重开，任务回到待办', 'success')
    emit('close')
  } catch (e) {
    error.value = errorMessage(e, '重开失败，请重试')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <Teleport to="body">
    <Transition name="modal">
      <div v-if="open" class="modal-backdrop">
        <div class="modal-card reopen-card" role="dialog" aria-modal="true" aria-label="重开任务">
          <div class="modal-head">
            <h2 class="modal-title">重开任务</h2>
            <button class="icon-btn" type="button" aria-label="关闭" :disabled="saving" @click="emit('close')">
              <AppIcon name="x" :size="18" />
            </button>
          </div>

          <form class="form" @submit.prevent="submit">
            <p class="reopen-summary">
              <AppIcon name="restore" :size="13" />
              <span>
                「{{ occurrence.title }}」已逾期。重开将<strong>清空原截止时间</strong>并回到待办状态，同时记录一条改期轨迹。
              </span>
            </p>

            <div class="reopen-origin">
              <span class="field-label">原起止时间</span>
              <span class="reopen-origin-text">{{ originalText }}</span>
            </div>

            <div class="field-row">
              <div class="field">
                <span class="field-label">新的开始日期 <span class="required">*</span></span>
                <DateInput v-model="planDate" aria-label="新的开始日期" />
              </div>
              <div class="field">
                <label class="field-label" for="reopen-plan-time">新的开始时间</label>
                <input id="reopen-plan-time" v-model="planTime" class="input" type="time" />
              </div>
            </div>

            <div class="field-row">
              <div class="field">
                <span class="field-label">新的截止日期 <span class="optional">（可选）</span></span>
                <DateInput v-model="dueDate" aria-label="新的截止日期" clearable placeholder="不设截止" />
              </div>
              <div class="field">
                <label class="field-label" for="reopen-due-time">新的截止时间</label>
                <input id="reopen-due-time" v-model="dueTime" class="input" type="time" :disabled="!dueDate" />
              </div>
            </div>

            <p class="field-hint">
              开始时间须不早于当前时间（精确到分钟；只选日期时今天及以后允许）。不选截止日期则不判断延期；只选截止日期不选时间按当天
              23:59:59。重开回到待办后，仍需手动点「开始」才会重新进入进行中。
            </p>

            <div v-if="logs.length > 0" class="log-box">
              <span class="field-label">改期轨迹</span>
              <ul class="log-list">
                <li v-for="log in logs" :key="log.id">{{ describeScheduleLog(log) }}</li>
              </ul>
            </div>

            <p v-if="error" class="form-error" role="alert">
              <AppIcon name="alert" :size="14" />{{ error }}
            </p>

            <div class="modal-actions">
              <button class="btn btn-ghost" type="button" :disabled="saving" @click="emit('close')">取消</button>
              <button class="btn btn-primary" type="submit" :disabled="saving">
                {{ saving ? '保存中…' : '确认重开' }}
              </button>
            </div>
          </form>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.reopen-card {
  max-width: 540px;
}
.form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.field {
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.field-row {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 14px;
}
.field-label {
  display: block;
  margin-bottom: 6px;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text-secondary);
}
.required {
  color: var(--danger);
}
.optional {
  font-weight: 500;
  color: var(--text-muted);
}
.reopen-summary {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin: 0;
  padding: 9px 12px;
  border-radius: var(--radius-sm);
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 13px;
  line-height: 1.5;
}
.reopen-summary .app-icon {
  flex-shrink: 0;
  margin-top: 2px;
}
.reopen-origin {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 8px 12px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
}
.reopen-origin .field-label {
  margin-bottom: 0;
}
.reopen-origin-text {
  font-size: 12.5px;
  color: var(--text-secondary);
  word-break: break-word;
}
.log-box {
  display: flex;
  flex-direction: column;
}
.log-list {
  margin: 0;
  padding: 8px 12px 8px 26px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
  font-size: 12px;
  line-height: 1.7;
  color: var(--text-secondary);
  word-break: break-word;
  max-height: 130px;
  overflow-y: auto;
}
.form-error {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  padding: 9px 12px;
  border-radius: var(--radius-sm);
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 13px;
  font-weight: 500;
}
@media (max-width: 520px) {
  .field-row {
    grid-template-columns: 1fr;
  }
}
</style>
