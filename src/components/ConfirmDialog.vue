<script setup lang="ts">
import AppIcon from './AppIcon.vue'

withDefaults(
  defineProps<{
    open: boolean
    title?: string
    message: string
    confirmText?: string
    cancelText?: string
    danger?: boolean
    busy?: boolean
  }>(),
  { title: '请确认', confirmText: '确定', cancelText: '取消', danger: false, busy: false },
)

const emit = defineEmits<{ confirm: []; cancel: [] }>()
</script>

<template>
  <Teleport to="body">
    <Transition name="modal">
      <div v-if="open" class="modal-backdrop" @click.self="emit('cancel')">
        <div class="modal-card confirm-card" role="alertdialog" aria-modal="true">
          <div class="confirm-head">
            <div class="confirm-icon" :class="{ danger }">
              <AppIcon :name="danger ? 'alert' : 'info'" :size="20" />
            </div>
            <div class="confirm-title">{{ title }}</div>
          </div>
          <p class="confirm-message">{{ message }}</p>
          <div class="modal-actions">
            <button class="btn btn-ghost" :disabled="busy" @click="emit('cancel')">{{ cancelText }}</button>
            <button class="btn" :class="danger ? 'btn-danger' : 'btn-primary'" :disabled="busy" @click="emit('confirm')">
              {{ confirmText }}
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>
