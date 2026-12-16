<script setup lang="ts">
import { toasts } from '@/utils/toast'
import AppIcon from './AppIcon.vue'

function iconOf(type: string): string {
  if (type === 'success') return 'check'
  if (type === 'error') return 'alert'
  return 'info'
}
</script>

<template>
  <Teleport to="body">
    <div class="toast-host" aria-live="polite">
      <TransitionGroup name="toast">
        <div v-for="t in toasts" :key="t.id" class="toast" :class="t.type">
          <AppIcon :name="iconOf(t.type)" :size="14" />
          <span>{{ t.message }}</span>
        </div>
      </TransitionGroup>
    </div>
  </Teleport>
</template>
