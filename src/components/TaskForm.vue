<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import type { Occurrence, ReminderRule, Task, TaskScheduleLog } from '@/types/task'
import { REPEAT_NONE, TASK_TYPE_REPEAT, type RepeatValue } from '@/types/task'
import { api } from '@/api'
import { useSettingsStore } from '@/stores/settingsStore'
import { isoToLocalDate, isoToLocalTime, todayStr } from '@/utils/format'
import { describeScheduleLog, startTimeError } from '@/utils/schedule'
import { defaultRuleFor, ruleToText, validateRepeatValue } from '@/utils/repeat'
import {
  MAX_REMINDER_DAYS,
  MAX_REMINDER_MINUTES,
  buildReminderPreview,
  splitReminderMinutes,
} from '@/utils/reminder'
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
    /** 新建时的预填内容（清单条目转待办时使用） */
    initialTitle?: string
    initialDescription?: string
    initialSubtasks?: string[]
    /** 清单条目转待办：来源条目 ID；有值时保存会创建关联待办而不是普通新建 */
    sourceWorkItemId?: number | null
    /** 转待办时在表单顶部显示的来源提示 */
    sourceHint?: string
  }>(),
  {
    task: null,
    occurrence: null,
    initialRepeatType: REPEAT_NONE,
    initialDate: '',
    defaultUndated: false,
    initialTitle: '',
    initialDescription: '',
    initialSubtasks: () => [],
    sourceWorkItemId: null,
    sourceHint: '',
  },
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
/** 编辑普通待办时展示的改期轨迹（重开改期记录） */
const scheduleLogs = ref<TaskScheduleLog[]>([])
const titleInput = ref<HTMLInputElement | null>(null)
const settings = useSettingsStore()

type ReminderMode = 'none' | 'before_due' | 'at_time'
const reminderMode = ref<ReminderMode>('none')
const reminderDays = ref<number | string>(0)
const reminderHours = ref<number | string>(0)
const reminderMinutes = ref<number | string>(30)
const reminderAtDays = ref<number | string>(0)
const reminderAtTime = ref('09:00')

const isEdit = computed(() => !!props.task)
const isEditRepeat = computed(() => !!props.task && props.task.taskType === TASK_TYPE_REPEAT)
const isRepeatMode = computed(() => (isEdit.value ? isEditRepeat.value : repeat.value.repeatType !== REPEAT_NONE))
/** 通过「新建周期任务」入口打开时必须选择周期规则（不提供"不重复"选项） */
const mustRepeat = computed(() => !isEdit.value && props.initialRepeatType !== REPEAT_NONE)
const ruleSummary = computed(() => ruleToText(props.task?.repeatRule ?? null))
const modalTitle = computed(() => {
  if (isEdit.value) return isEditRepeat.value ? '编辑周期任务' : '编辑待办'
  if (props.sourceWorkItemId) return '转为待办'
  return isRepeatMode.value ? '新建周期任务' : '新建待办'
})

function applyReminder(rule: ReminderRule | null | undefined) {
  reminderDays.value = 0
  reminderHours.value = 0
  reminderMinutes.value = 30
  reminderAtDays.value = 0
  reminderAtTime.value = '09:00'
  if (!rule) {
    reminderMode.value = 'none'
    return
  }
  if (rule.type === 'before_due') {
    reminderMode.value = 'before_due'
    const parts = splitReminderMinutes(rule.minutes_before)
    reminderDays.value = parts.days
    reminderHours.value = parts.hours
    reminderMinutes.value = parts.minutes
  } else {
    reminderMode.value = 'at_time'
    reminderAtDays.value = rule.days_before
    reminderAtTime.value = rule.time
  }
}

const hasExplicitDue = computed(() => {
  if (isRepeatMode.value) return !!defaultDueTime.value
  return !!dueDate.value && !!dueTime.value
})

function toInt(value: number | string): number {
  const n = typeof value === 'string' ? Number(value) : value
  return Number.isFinite(n) ? Math.trunc(n) : 0
}

function parseReminderInt(value: number | string): number | null {
  if (typeof value === 'string' && value.trim() === '') return null
  const n = typeof value === 'string' ? Number(value) : value
  if (!Number.isFinite(n) || !Number.isInteger(n)) return null
  return n
}

const currentReminderRule = computed<ReminderRule | null>(() => {
  if (reminderMode.value === 'none') return null
  if (reminderMode.value === 'before_due') {
    const d = Math.max(0, toInt(reminderDays.value))
    const h = Math.max(0, toInt(reminderHours.value))
    const m = Math.max(0, toInt(reminderMinutes.value))
    return { type: 'before_due', minutes_before: d * 1440 + h * 60 + m }
  }
  return {
    type: 'at_time',
    days_before: Math.max(0, toInt(reminderAtDays.value)),
    time: reminderAtTime.value,
  }
})

const reminderAtDateLabel = computed(() =>
  !isRepeatMode.value && dueDate.value ? '截止日期前' : '计划日期前',
)

const reminderPreview = computed(() => {
  if (!isRepeatMode.value && !planDate.value) return null
  return buildReminderPreview(currentReminderRule.value, {
    isRepeat: isRepeatMode.value,
    planDate: planDate.value,
    dueDate: isRepeatMode.value ? '' : dueDate.value,
    dueTime: isRepeatMode.value ? '' : dueTime.value,
    defaultDueTime: defaultDueTime.value,
  })
})

function buildReminderForSubmit(): { rule: ReminderRule | null; error: string | null } {
  if (!isRepeatMode.value && !planDate.value) {
    if (reminderMode.value !== 'none') return { rule: null, error: '设置提醒前请先选择计划日期' }
    return { rule: null, error: null }
  }
  if (reminderMode.value === 'none') return { rule: null, error: null }
  if (reminderMode.value === 'before_due') {
    if (!hasExplicitDue.value) {
      return {
        rule: null,
        error: isRepeatMode.value
          ? '提前时长提醒需要先填写默认截止时间'
          : '提前时长提醒需要先填写截止时间',
      }
    }
    const days = parseReminderInt(reminderDays.value)
    const hours = parseReminderInt(reminderHours.value)
    const minutes = parseReminderInt(reminderMinutes.value)
    if (
      days === null ||
      hours === null ||
      minutes === null ||
      days < 0 ||
      days > MAX_REMINDER_DAYS ||
      hours < 0 ||
      hours > 23 ||
      minutes < 0 ||
      minutes > 59
    ) {
      return { rule: null, error: '提前时长填写有误：天 0-365、小时 0-23、分钟 0-59' }
    }
    const total = days * 1440 + hours * 60 + minutes
    if (total > MAX_REMINDER_MINUTES) {
      return { rule: null, error: `提前提醒时间不能超过 ${MAX_REMINDER_DAYS} 天` }
    }
    return { rule: { type: 'before_due', minutes_before: total }, error: null }
  }
  const days = parseReminderInt(reminderAtDays.value)
  if (days === null || days < 0 || days > MAX_REMINDER_DAYS) {
    return { rule: null, error: `提前天数需在 0 到 ${MAX_REMINDER_DAYS} 之间` }
  }
  if (!/^\d{2}:\d{2}$/.test(reminderAtTime.value)) {
    return { rule: null, error: '请选择提醒时间（HH:MM）' }
  }
  return {
    rule: { type: 'at_time', days_before: days, time: reminderAtTime.value },
    error: null,
  }
}

function resetForm() {
  const t = props.task
  const o = props.occurrence
  error.value = ''
  saving.value = false
  subtaskKeySeq = 0
  subtaskRows.value = []
  scheduleLogs.value = []
  if (t && o && t.taskType !== TASK_TYPE_REPEAT) {
    const taskId = t.id
    api
      .getTaskScheduleLogs(taskId)
      .then((logs) => {
        if (props.task?.id === taskId) scheduleLogs.value = logs
      })
      .catch(() => {
        /* 轨迹加载失败不影响编辑 */
      })
  }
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
    applyReminder(t.reminder)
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
    applyReminder(t.reminder)
    if (!planDate.value) reminderMode.value = 'none'
  } else {
    title.value = props.initialTitle
    description.value = props.initialDescription
    subtaskRows.value = props.initialSubtasks
      .slice(0, MAX_SUBTASKS)
      .map((s) => ({ key: ++subtaskKeySeq, id: null, title: s }))
    const initType = props.initialRepeatType || REPEAT_NONE
    const undatedByDefault = initType === REPEAT_NONE && props.defaultUndated
    planDate.value = props.initialDate || (undatedByDefault ? '' : todayStr())
    planTime.value = ''
    dueDate.value = ''
    dueTime.value = ''
    repeat.value = { repeatType: initType, rule: defaultRuleFor(initType) }
    defaultDueTime.value = ''
    endDate.value = ''
    applyReminder(null)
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

watch(planDate, (value) => {
  if (!value) {
    planTime.value = ''
    dueDate.value = ''
    dueTime.value = ''
    reminderMode.value = 'none'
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
  if (e.key === 'Escape' && props.open && !saving.value) emit('close')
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

  // 普通待办的开始时间（计划日期 + 可选计划时间）须不早于当前时间；
  // 编辑旧任务时开始时间未改动则放行（与后端口径一致）
  if (!isRepeatMode.value) {
    const originalStartDate = props.task ? (props.task.startDate ?? '') : null
    const originalPlanTime = props.task ? (props.task.planTime ?? '') : null
    const nextPlanTime = planDate.value ? planTime.value || '' : ''
    const startChanged =
      !props.task || planDate.value !== originalStartDate || nextPlanTime !== (originalPlanTime ?? '')
    if (startChanged) {
      const startErr = startTimeError(planDate.value, nextPlanTime)
      if (startErr) {
        error.value = startErr
        return
      }
    }
  }

  const reminderResult = buildReminderForSubmit()
  if (reminderResult.error) {
    error.value = reminderResult.error
    return
  }
  const reminderPayload = reminderResult.rule

  const hasDate = !!planDate.value
  const duePayload = hasDate
    ? { dueDate: dueDate.value || null, dueTime: dueDate.value ? dueTime.value || null : null }
    : { dueDate: null, dueTime: null }
  const normalizedSubtasks = subtaskRows.value
    .map((row) => ({ id: row.id, title: row.title.trim() }))
    .filter((row) => row.title.length > 0)

  saving.value = true
  let convertedTaskId: number | null = null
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
          reminder: reminderPayload,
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
          reminder: reminderPayload,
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
        reminder: reminderPayload,
      })
    } else if (props.sourceWorkItemId) {
      const converted = await api.convertWorkItemToTask({
        workItemId: props.sourceWorkItemId,
        title: trimmedTitle,
        description: description.value.trim(),
        planDate: planDate.value || null,
        planTime: hasDate ? planTime.value || null : null,
        dueDate: duePayload.dueDate,
        dueTime: duePayload.dueTime,
        reminder: reminderPayload,
        subtasks: normalizedSubtasks.map((row) => row.title),
      })
      convertedTaskId = converted.id
    } else {
      await api.createTask({
        title: trimmedTitle,
        description: description.value.trim(),
        planDate: planDate.value || null,
        planTime: hasDate ? planTime.value || null : null,
        dueDate: duePayload.dueDate,
        dueTime: duePayload.dueTime,
        reminder: reminderPayload,
        subtasks: normalizedSubtasks.map((row) => row.title),
      })
    }
    toast(
      props.task
        ? '任务已更新'
        : props.sourceWorkItemId
          ? convertedTaskId !== null
            ? `已转为待办 #${convertedTaskId}`
            : '已转为待办'
          : isRepeatMode.value
            ? '周期任务已创建'
            : '待办已创建',
      'success',
    )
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
      <div v-if="open" class="modal-backdrop">
        <div class="modal-card task-form-card" role="dialog" aria-modal="true" :aria-label="modalTitle">
          <div class="modal-head">
            <h2 class="modal-title">{{ modalTitle }}</h2>
            <button class="icon-btn" type="button" aria-label="关闭" :disabled="saving" @click="emit('close')">
              <AppIcon name="x" :size="18" />
            </button>
          </div>

          <form class="form" @submit.prevent="submit">
            <p v-if="sourceHint" class="field-hint convert-hint">
              <AppIcon name="info" :size="13" />{{ sourceHint }}
            </p>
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
                开始时间（计划日期 + 计划时间）须不早于当前时间：填了计划时间按分钟比较，只选日期时今天及以后允许。
              </p>
              <div v-if="scheduleLogs.length > 0" class="schedule-log-box">
                <span class="field-label">改期轨迹</span>
                <ul class="schedule-log-list">
                  <li v-for="log in scheduleLogs" :key="log.id">{{ describeScheduleLog(log) }}</li>
                </ul>
              </div>
            </template>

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

            <div class="field reminder-field">
              <span class="field-label">提醒 <span class="optional">（可选）</span></span>
              <p v-if="!isRepeatMode && !planDate" class="field-hint reminder-empty-hint">
                <AppIcon name="clock" :size="12" />无日期待办不提供提醒，请先选择计划日期
              </p>
              <template v-else>
                <div class="segmented reminder-mode" role="group" aria-label="提醒方式">
                  <button
                    type="button"
                    class="seg-btn"
                    :class="{ active: reminderMode === 'none' }"
                    @click="reminderMode = 'none'"
                  >
                    不提醒
                  </button>
                  <button
                    type="button"
                    class="seg-btn"
                    :class="{ active: reminderMode === 'before_due' }"
                    :disabled="!hasExplicitDue"
                    :title="!hasExplicitDue ? '先填写截止时间，或改用指定时刻' : undefined"
                    @click="reminderMode = 'before_due'"
                  >
                    提前时长
                  </button>
                  <button
                    type="button"
                    class="seg-btn"
                    :class="{ active: reminderMode === 'at_time' }"
                    @click="reminderMode = 'at_time'"
                  >
                    指定时刻
                  </button>
                </div>

                <template v-if="reminderMode === 'before_due'">
                  <div class="reminder-duration-row">
                    <span class="reminder-row-label">提前</span>
                    <input
                      v-model.number="reminderDays"
                      class="input reminder-num"
                      type="number"
                      min="0"
                      max="365"
                      step="1"
                      :disabled="!hasExplicitDue"
                      aria-label="提前天数"
                    />
                    <span class="reminder-unit">天</span>
                    <input
                      v-model.number="reminderHours"
                      class="input reminder-num"
                      type="number"
                      min="0"
                      max="23"
                      step="1"
                      :disabled="!hasExplicitDue"
                      aria-label="提前小时"
                    />
                    <span class="reminder-unit">小时</span>
                    <input
                      v-model.number="reminderMinutes"
                      class="input reminder-num"
                      type="number"
                      min="0"
                      max="59"
                      step="1"
                      :disabled="!hasExplicitDue"
                      aria-label="提前分钟"
                    />
                    <span class="reminder-unit">分钟</span>
                  </div>
                  <p v-if="!hasExplicitDue" class="field-hint warn">
                    <AppIcon name="alert" :size="12" />先填写截止时间，或改用指定时刻
                  </p>
                </template>

                <template v-else-if="reminderMode === 'at_time'">
                  <div class="reminder-duration-row">
                    <span class="reminder-row-label">{{ reminderAtDateLabel }}</span>
                    <input
                      v-model.number="reminderAtDays"
                      class="input reminder-num"
                      type="number"
                      min="0"
                      max="365"
                      step="1"
                      aria-label="提前天数"
                    />
                    <span class="reminder-unit">天</span>
                    <input
                      v-model="reminderAtTime"
                      class="input reminder-time"
                      type="time"
                      aria-label="提醒时间"
                    />
                  </div>
                </template>

                <p v-if="reminderPreview" class="field-hint reminder-preview">
                  <AppIcon name="clock" :size="12" />{{ reminderPreview }}
                </p>
                <p v-if="reminderMode !== 'none' && !settings.autostart" class="field-hint warn">
                  <AppIcon name="info" :size="12" />提醒需要程序保持运行，可在设置中开启开机启动
                </p>
              </template>
            </div>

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
.convert-hint {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin: 0;
  padding: 9px 12px;
  border-radius: var(--radius-sm);
  background: var(--accent-soft);
  color: var(--accent);
  line-height: 1.5;
}
.convert-hint .app-icon {
  flex-shrink: 0;
  margin-top: 2px;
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
.schedule-log-box {
  display: flex;
  flex-direction: column;
  margin-top: -4px;
}
.schedule-log-list {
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
.reminder-mode {
  align-self: flex-start;
}
.reminder-duration-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 8px;
}
.reminder-row-label {
  font-size: 12.5px;
  color: var(--text-secondary);
}
.reminder-num {
  width: 64px;
  height: 34px;
  padding: 0 8px;
  text-align: center;
}
.reminder-time {
  width: 112px;
  height: 34px;
  padding: 0 8px;
}
.reminder-unit {
  font-size: 12.5px;
  color: var(--text-secondary);
}
.reminder-empty-hint,
.reminder-preview {
  display: flex;
  align-items: center;
  gap: 4px;
}
.reminder-preview {
  color: var(--text-secondary);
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
