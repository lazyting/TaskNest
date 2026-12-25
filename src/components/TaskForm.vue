<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import type { Occurrence, Task } from '@/types/task'
import { REPEAT_NONE, TASK_TYPE_REPEAT, type RepeatValue } from '@/types/task'
import { api } from '@/api'
import { isoToLocalDate, isoToLocalTime, todayStr } from '@/utils/format'
import { defaultRuleFor, ruleToText, validateRepeatValue } from '@/utils/repeat'
import { errorMessage, toast } from '@/utils/toast'
import AppIcon from './AppIcon.vue'
import DateInput from './DateInput.vue'
import RepeatSelector from './RepeatSelector.vue'

const props = withDefaults(
  defineProps<{
    open: boolean
    task?: Task | null
    occurrence?: Occurrence | null
    initialRepeatType?: number
    initialDate?: string
    /** 新建普通待办时是否默认不设置计划日期（如「所有待办」页的新建入口） */
    defaultUndated?: boolean
  }>(),
  { task: null, occurrence: null, initialRepeatType: REPEAT_NONE, initialDate: '', defaultUndated: false },
)

const emit = defineEmits<{ close: []; saved: [] }>()

const MAX_SUBTASKS = 50

interface SubtaskRow {
  key: number
  id: number | null
  title: string
}

const title = ref('')
const description = ref('')
const planDate = ref('')
const planTime = ref('')
const dueDate = ref('')
const dueTime = ref('')
const subtaskRows = ref<SubtaskRow[]>([])
let subtaskKeySeq = 0
const repeat = ref<RepeatValue>({ repeatType: REPEAT_NONE, rule: null })
const defaultDueTime = ref('')
const endDate = ref('')
const error = ref('')
const saving = ref(false)
const titleInput = ref<HTMLInputElement | null>(null)

const isEdit = computed(() => !!props.task)
const isEditRepeat = computed(() => !!props.task && props.task.taskType === TASK_TYPE_REPEAT)
const isRepeatMode = computed(() => (isEdit.value ? isEditRepeat.value : repeat.value.repeatType !== REPEAT_NONE))
/** 通过「新建周期任务」入口打开时必须选择周期规则（不提供"不重复"选项） */
const mustRepeat = computed(() => !isEdit.value && props.initialRepeatType !== REPEAT_NONE)
const ruleSummary = computed(() => ruleToText(props.task?.repeatRule ?? null))
const modalTitle = computed(() => {
  if (isEdit.value) return isEditRepeat.value ? '编辑周期任务' : '编辑待办'
  return isRepeatMode.value ? '新建周期任务' : '新建待办'
})

function resetForm() {
  const t = props.task
  const o = props.occurrence
  error.value = ''
  saving.value = false
  subtaskKeySeq = 0
  subtaskRows.value = []
  if (t && t.taskType === TASK_TYPE_REPEAT) {
    title.value = t.title
    description.value = t.description
    planDate.value = t.startDate ?? ''
    planTime.value = ''
    dueDate.value = ''
    dueTime.value = ''
    repeat.value = { repeatType: t.repeatType, rule: t.repeatRule }
    defaultDueTime.value = t.defaultDueTime ?? ''
    endDate.value = t.endDate ?? ''
  } else if (t && o) {
    title.value = t.title
    description.value = t.description
    planDate.value = o.planDate ?? ''
    planTime.value = planDate.value ? t.planTime ?? '' : ''
    // 截止日期与时间分开回填；未选择时间（默认 23:59:59）时时间输入框保持空白
    dueDate.value = planDate.value ? isoToLocalDate(o.dueAt) : ''
    dueTime.value = o.dueIsDefault ? '' : planDate.value ? isoToLocalTime(o.dueAt) : ''
    subtaskRows.value = (o.subtasks ?? []).map((s) => ({ key: ++subtaskKeySeq, id: s.id, title: s.title }))
    repeat.value = { repeatType: REPEAT_NONE, rule: null }
    defaultDueTime.value = ''
    endDate.value = ''
  } else {
    title.value = ''
    description.value = ''
    const initType = props.initialRepeatType || REPEAT_NONE
    const undatedByDefault = initType === REPEAT_NONE && props.defaultUndated
    planDate.value = props.initialDate || (undatedByDefault ? '' : todayStr())
    planTime.value = ''
    dueDate.value = ''
    dueTime.value = ''
    repeat.value = { repeatType: initType, rule: defaultRuleFor(initType) }
    defaultDueTime.value = ''
    endDate.value = ''
  }
}

watch(
  () => props.open,
  async (open) => {
    if (open) {
      resetForm()
      await nextTick()
      titleInput.value?.focus()
    }
  },
)

// 清空截止日期时，同时清空已选择的截止时间
watch(dueDate, (value) => {
  if (!value) dueTime.value = ''
})

// 清空计划日期（转为无日期待办）时，计划时间与截止信息一并清空
watch(planDate, (value) => {
  if (!value) {
    planTime.value = ''
    dueDate.value = ''
    dueTime.value = ''
  }
})

// 新建时若从"未安排"切换为周期任务，自动补上今天的开始日期（周期任务必须有开始日期）
watch(
  () => repeat.value.repeatType,
  (type) => {
    if (!props.task && type !== REPEAT_NONE && !planDate.value) planDate.value = todayStr()
  },
)

function addSubtaskRow() {
  if (subtaskRows.value.length >= MAX_SUBTASKS) return
  subtaskRows.value.push({ key: ++subtaskKeySeq, id: null, title: '' })
}

function removeSubtaskRow(index: number) {
  subtaskRows.value.splice(index, 1)
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape' && props.open) emit('close')
}
onMounted(() => window.addEventListener('keydown', onKey))
onUnmounted(() => window.removeEventListener('keydown', onKey))

async function submit() {
  if (saving.value) return
  error.value = ''

  const trimmedTitle = title.value.trim()
  if (!trimmedTitle) {
    error.value = '请输入任务名称'
    return
  }
  // 周期任务必须选择开始日期；普通待办的计划日期可选（不选即无日期待办 / 未安排）
  if (isRepeatMode.value && !planDate.value) {
    error.value = '请选择开始日期'
    return
  }

  if (mustRepeat.value && repeat.value.repeatType === REPEAT_NONE) {
    error.value = '周期任务必须选择重复规则'
    return
  }

  const hasDate = !!planDate.value
  const duePayload = hasDate
    ? { dueDate: dueDate.value || null, dueTime: dueDate.value ? dueTime.value || null : null }
    : { dueDate: null, dueTime: null }
  const normalizedSubtasks = subtaskRows.value
    .map((row) => ({ id: row.id, title: row.title.trim() }))
    .filter((row) => row.title.length > 0)

  saving.value = true
  try {
    if (props.task) {
      if (props.task.taskType === TASK_TYPE_REPEAT) {
        if (endDate.value && props.task.startDate && endDate.value < props.task.startDate) {
          error.value = '结束日期不能早于开始日期'
          saving.value = false
          return
        }
        await api.updateTask({
          id: props.task.id,
          title: trimmedTitle,
          description: description.value.trim(),
          defaultDueTime: defaultDueTime.value || null,
          endDate: endDate.value || null,
        })
      } else {
        await api.updateTask({
          id: props.task.id,
          title: trimmedTitle,
          description: description.value.trim(),
          planDate: planDate.value || null,
          planTime: hasDate ? planTime.value || null : null,
          dueDate: duePayload.dueDate,
          dueTime: duePayload.dueTime,
          subtasks: normalizedSubtasks,
        })
      }
    } else if (repeat.value.repeatType !== REPEAT_NONE) {
      const ruleError = validateRepeatValue(repeat.value.repeatType, repeat.value.rule)
      if (ruleError || !repeat.value.rule) {
        error.value = ruleError ?? '请设置重复规则'
        saving.value = false
        return
      }
      if (endDate.value && endDate.value < planDate.value) {
        error.value = '结束日期不能早于开始日期'
        saving.value = false
        return
      }
      await api.createRepeatTask({
        title: trimmedTitle,
        description: description.value.trim(),
        repeatType: repeat.value.repeatType,
        repeatRule: repeat.value.rule,
        startDate: planDate.value,
        endDate: endDate.value || null,
        defaultDueTime: defaultDueTime.value || null,
      })
    } else {
      await api.createTask({
        title: trimmedTitle,
        description: description.value.trim(),
        planDate: planDate.value || null,
        planTime: hasDate ? planTime.value || null : null,
        dueDate: duePayload.dueDate,
        dueTime: duePayload.dueTime,
        subtasks: normalizedSubtasks.map((row) => row.title),
      })
    }
    toast(props.task ? '任务已更新' : isRepeatMode.value ? '周期任务已创建' : '待办已创建', 'success')
    emit('saved')
    emit('close')
  } catch (e) {
    error.value = errorMessage(e, '保存失败，请重试')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <Teleport to="body">
    <Transition name="modal">
      <div v-if="open" class="modal-backdrop" @click.self="emit('close')">
        <div class="modal-card task-form-card" role="dialog" aria-modal="true" :aria-label="modalTitle">
          <div class="modal-head">
            <h2 class="modal-title">{{ modalTitle }}</h2>
            <button class="icon-btn" type="button" aria-label="关闭" @click="emit('close')">
              <AppIcon name="x" :size="18" />
            </button>
          </div>

          <form class="form" @submit.prevent="submit">
            <div class="field">
              <label class="field-label" for="task-title">任务名称 <span class="required">*</span></label>
              <input
                id="task-title"
                ref="titleInput"
                v-model="title"
                class="input"
                type="text"
                maxlength="200"
                placeholder="例如：整理文档 / 每天阅读 30 分钟"
                autocomplete="off"
              />
            </div>

            <div class="field">
              <label class="field-label" for="task-desc">任务描述</label>
              <textarea
                id="task-desc"
                v-model="description"
                class="input"
                rows="2"
                placeholder="补充详细内容（可选）"
              ></textarea>
            </div>

            <div class="field-row">
              <div class="field">
                <span class="field-label">
                  {{ isRepeatMode ? '开始日期' : '计划日期' }}
                  <span v-if="isRepeatMode" class="required">*</span>
                  <span v-else class="optional">（可选）</span>
                </span>
                <DateInput
                  v-model="planDate"
                  :disabled="isEditRepeat"
                  :clearable="!isRepeatMode && !isEditRepeat"
                  :placeholder="isRepeatMode ? '年 / 月 / 日' : '未安排'"
                  :aria-label="isRepeatMode ? '开始日期' : '计划日期'"
                />
              </div>

              <div v-if="!isRepeatMode && !isEditRepeat" class="field">
                <label class="field-label" for="task-plan-time">计划时间</label>
                <input
                  id="task-plan-time"
                  v-model="planTime"
                  class="input"
                  type="time"
                  :disabled="!planDate"
                />
              </div>
            </div>

            <!-- 普通待办：截止日期与截止时间分开设置 -->
            <template v-if="!isRepeatMode && !isEditRepeat">
              <div class="field-row">
                <div class="field">
                  <span class="field-label">截止日期</span>
                  <DateInput v-model="dueDate" aria-label="截止日期" :disabled="!planDate" />
                </div>
                <div class="field">
                  <label class="field-label" for="task-due-time">截止时间</label>
                  <input
                    id="task-due-time"
                    v-model="dueTime"
                    class="input"
                    type="time"
                    :disabled="!dueDate || !planDate"
                  />
                </div>
              </div>
              <p class="field-hint due-hint">
                不选择截止日期则不判断延期；只选择截止日期、不选择时间时，按截止日期当天 23:59:59 作为截止时间（默认不显示时间）。
                不设置计划日期时，待办会放入「未安排」，不进入今日任务与日历，也不会逾期。
              </p>
            </template>

            <!-- 普通待办：一层子项 -->
            <div v-if="!isRepeatMode && !isEditRepeat" class="field">
              <span class="field-label">子项 <span class="optional">（可选）</span></span>
              <div v-if="subtaskRows.length > 0" class="subtask-edit-list">
                <div v-for="(row, idx) in subtaskRows" :key="row.key" class="subtask-edit-row">
                  <input
                    v-model="row.title"
                    class="input"
                    type="text"
                    maxlength="200"
                    :placeholder="`子项 ${idx + 1}`"
                    autocomplete="off"
                  />
                  <button
                    class="icon-btn danger"
                    type="button"
                    title="移除子项"
                    aria-label="移除子项"
                    @click="removeSubtaskRow(idx)"
                  >
                    <AppIcon name="trash" :size="14" />
                  </button>
                </div>
              </div>
              <button
                class="btn btn-ghost btn-sm add-subtask-btn"
                type="button"
                :disabled="subtaskRows.length >= MAX_SUBTASKS"
                @click="addSubtaskRow"
              >
                <AppIcon name="plus" :size="14" />添加子项
              </button>
              <p class="field-hint">
                把这件事拆成小步骤（只支持一层）；所有子项都勾选后，任务会自动标记为完成，留空的行会被忽略。
              </p>
            </div>

            <!-- 周期任务：重复规则 -->
            <template v-if="isRepeatMode">
              <div v-if="isEditRepeat" class="field">
                <span class="field-label">重复规则</span>
                <div class="rule-readonly">
                  <span class="tag tone-accent"><AppIcon name="repeat" :size="11" />{{ ruleSummary }}</span>
                  <span class="field-hint readonly-hint">重复规则请在「周期任务」页面中修改，修改只影响未来记录，不改变历史记录。</span>
                </div>
              </div>
              <div v-else class="field">
                <span class="field-label">重复类型 <span class="required">*</span></span>
                <RepeatSelector v-model="repeat" :allow-none="!mustRepeat" />
              </div>

              <div class="field-row">
                <div class="field">
                  <label class="field-label" for="task-default-due">默认截止时间</label>
                  <input id="task-default-due" v-model="defaultDueTime" class="input" type="time" />
                  <p class="field-hint">留空时以当天 23:59:59 作为默认截止基准（界面标记为「默认截止」）。</p>
                </div>
                <div class="field">
                  <span class="field-label">结束日期</span>
                  <DateInput v-model="endDate" aria-label="结束日期" />
                  <p class="field-hint">留空表示长期重复执行；结束日期当天仍会执行（含当天）。</p>
                </div>
              </div>
            </template>

            <p v-if="error" class="form-error" role="alert">
              <AppIcon name="alert" :size="14" />{{ error }}
            </p>

            <div class="modal-actions">
              <button class="btn btn-ghost" type="button" :disabled="saving" @click="emit('close')">取消</button>
              <button class="btn btn-primary" type="submit" :disabled="saving">
                <AppIcon name="check" :size="15" />{{ saving ? '保存中…' : '保存' }}
              </button>
            </div>
          </form>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  gap: 16px;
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
.subtask-edit-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.subtask-edit-row {
  display: flex;
  align-items: center;
  gap: 6px;
}
.subtask-edit-row .input {
  height: 34px;
}
.add-subtask-btn {
  align-self: flex-start;
  margin-top: 8px;
}
.rule-readonly {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  padding: 10px 12px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
}
.readonly-hint {
  margin-top: 0;
}
.due-hint {
  margin-top: -8px;
}
.form-error {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 9px 12px;
  border-radius: var(--radius-sm);
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 13px;
  font-weight: 500;
}
.task-form-card {
  max-width: 560px;
}
@media (max-width: 520px) {
  .field-row {
    grid-template-columns: 1fr;
  }
}
</style>
