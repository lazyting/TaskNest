<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import type { Task } from '@/types/task'
import { REPEAT_DAILY, type RepeatValue } from '@/types/task'
import { api } from '@/api'
import { ruleToText, validateRepeatValue } from '@/utils/repeat'
import { errorMessage, toast } from '@/utils/toast'
import AppIcon from './AppIcon.vue'
import RepeatSelector from './RepeatSelector.vue'

const props = defineProps<{ open: boolean; task: Task | null }>()
const emit = defineEmits<{ close: []; saved: [] }>()

const repeat = ref<RepeatValue>({ repeatType: REPEAT_DAILY, rule: { type: 'daily' } })
const error = ref('')
const saving = ref(false)

const currentText = computed(() => ruleToText(props.task?.repeatRule ?? null))

watch(
  () => props.open,
  (open) => {
    if (open && props.task) {
      repeat.value = { repeatType: props.task.repeatType, rule: props.task.repeatRule }
      error.value = ''
    }
  },
)

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape' && props.open && !saving.value) emit('close')
}
onMounted(() => window.addEventListener('keydown', onKey))
onUnmounted(() => window.removeEventListener('keydown', onKey))

async function save() {
  if (saving.value || !props.task) return
  error.value = ''
  const ruleError = validateRepeatValue(repeat.value.repeatType, repeat.value.rule)
  if (ruleError || !repeat.value.rule) {
    error.value = ruleError ?? '请设置重复规则'
    return
  }
  saving.value = true
  try {
    await api.updateRepeatRule({
      id: props.task.id,
      repeatType: repeat.value.repeatType,
      repeatRule: repeat.value.rule,
    })
    toast('重复规则已更新，仅对未来的执行记录生效', 'success')
    emit('saved')
    emit('close')
  } catch (e) {
    error.value = errorMessage(e, '保存重复规则失败')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <Teleport to="body">
    <Transition name="modal">
      <div v-if="open && task" class="modal-backdrop">
        <div class="modal-card" role="dialog" aria-modal="true" aria-label="修改重复规则">
          <div class="modal-head">
            <h2 class="modal-title">修改重复规则</h2>
            <button class="icon-btn" type="button" aria-label="关闭" :disabled="saving" @click="emit('close')">
              <AppIcon name="x" :size="18" />
            </button>
          </div>

          <div class="rule-info">
            <div class="rule-task-title">{{ task.title }}</div>
            <div class="rule-current">
              当前规则：<span class="tag tone-accent"><AppIcon name="repeat" :size="11" />{{ currentText }}</span>
            </div>
          </div>

          <RepeatSelector v-model="repeat" :allow-none="false" />

          <p class="field-hint rule-note">
            <AppIcon name="info" :size="13" />
            修改只影响未来日期的执行记录，历史记录保持不变。
          </p>

          <p v-if="error" class="form-error" role="alert"><AppIcon name="alert" :size="14" />{{ error }}</p>

          <div class="modal-actions">
            <button class="btn btn-ghost" type="button" :disabled="saving" @click="emit('close')">取消</button>
            <button class="btn btn-primary" type="button" :disabled="saving" @click="save">
              <AppIcon name="check" :size="15" />{{ saving ? '保存中…' : '保存规则' }}
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.rule-info {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 12px 14px;
  margin-bottom: 16px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
}
.rule-task-title {
  font-size: 14px;
  font-weight: 700;
}
.rule-current {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  font-size: 12.5px;
  color: var(--text-secondary);
}
.rule-note {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 14px;
}
.form-error {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 12px;
  padding: 9px 12px;
  border-radius: var(--radius-sm);
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 13px;
  font-weight: 500;
}
</style>
