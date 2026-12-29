<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { api } from '@/api'
import type { WorkItem } from '@/types/workItem'
import { PRIORITY_MEDIUM } from '@/types/workItem'
import { PRIORITY_OPTIONS, kindMeta, statusOptions } from '@/utils/workItem'
import { errorMessage, toast } from '@/utils/toast'
import AppIcon from './AppIcon.vue'

const props = withDefaults(
  defineProps<{
    open: boolean
    kind: number
    item?: WorkItem | null
  }>(),
  { item: null },
)

const emit = defineEmits<{ close: []; saved: [] }>()

const title = ref('')
const description = ref('')
const priority = ref(PRIORITY_MEDIUM)
const status = ref(0)
const error = ref('')
const saving = ref(false)
const titleInput = ref<HTMLInputElement | null>(null)

const meta = computed(() => kindMeta(props.kind))
const modalTitle = computed(() => (props.item ? meta.value.editLabel : meta.value.createLabel))
const statuses = computed(() => statusOptions(props.kind))

function resetForm() {
  error.value = ''
  saving.value = false
  const item = props.item
  if (item) {
    title.value = item.title
    description.value = item.description
    priority.value = item.priority
    status.value = item.status
  } else {
    title.value = ''
    description.value = ''
    priority.value = PRIORITY_MEDIUM
    status.value = 0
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
    error.value = `请输入${meta.value.itemName}标题`
    return
  }

  saving.value = true
  try {
    if (props.item) {
      await api.updateWorkItem({
        id: props.item.id,
        title: trimmedTitle,
        description: description.value.trim(),
        priority: priority.value,
        status: status.value,
      })
    } else {
      await api.createWorkItem({
        kind: props.kind,
        title: trimmedTitle,
        description: description.value.trim(),
        priority: priority.value,
        status: status.value,
      })
    }
    toast(props.item ? `${meta.value.itemName}已更新` : `${meta.value.itemName}已创建`, 'success')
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
        <div class="modal-card work-item-form-card" role="dialog" aria-modal="true" :aria-label="modalTitle">
          <div class="modal-head">
            <h2 class="modal-title">{{ modalTitle }}</h2>
            <button class="icon-btn" type="button" aria-label="关闭" :disabled="saving" @click="emit('close')">
              <AppIcon name="x" :size="18" />
            </button>
          </div>

          <form class="form" @submit.prevent="submit">
            <div class="field">
              <label class="field-label" for="work-item-title">标题 <span class="required">*</span></label>
              <input
                id="work-item-title"
                ref="titleInput"
                v-model="title"
                class="input"
                type="text"
                maxlength="200"
                :placeholder="meta.titlePlaceholder"
                autocomplete="off"
              />
            </div>

            <div class="field">
              <label class="field-label" for="work-item-desc">描述</label>
              <textarea
                id="work-item-desc"
                v-model="description"
                class="input"
                rows="5"
                maxlength="5000"
                :placeholder="meta.descPlaceholder"
              ></textarea>
            </div>

            <div class="field-row">
              <div class="field">
                <span class="field-label">优先级</span>
                <div class="segmented priority-seg" role="radiogroup" aria-label="优先级">
                  <button
                    v-for="p in PRIORITY_OPTIONS"
                    :key="p.value"
                    class="seg-btn"
                    :class="{ active: priority === p.value }"
                    type="button"
                    role="radio"
                    :aria-checked="priority === p.value"
                    @click="priority = p.value"
                  >
                    {{ p.label }}
                  </button>
                </div>
              </div>
              <div class="field">
                <label class="field-label" for="work-item-status">状态</label>
                <select id="work-item-status" v-model.number="status" class="input">
                  <option v-for="s in statuses" :key="s.value" :value="s.value">{{ s.label }}</option>
                </select>
              </div>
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
.priority-seg {
  align-self: flex-start;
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
.work-item-form-card {
  max-width: 560px;
}
@media (max-width: 520px) {
  .field-row {
    grid-template-columns: 1fr;
  }
}
</style>
