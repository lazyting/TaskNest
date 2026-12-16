<script setup lang="ts">
import { ref } from 'vue'
import { useSettingsStore } from '@/stores/settingsStore'
import { toastError } from '@/utils/toast'
import AppIcon from './AppIcon.vue'

const settings = useSettingsStore()
const busy = ref(false)

async function unlock() {
  if (busy.value) return
  busy.value = true
  try {
    await settings.setLocked(false)
  } catch (e) {
    toastError(e, '解锁失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <Transition name="lock-fade">
    <div v-if="settings.locked" class="lock-overlay" role="dialog" aria-label="已锁定" aria-modal="true">
      <div class="lock-card">
        <div class="lock-icon"><AppIcon name="lock" :size="26" /></div>
        <div class="lock-title">已锁定</div>
        <div class="lock-desc">防误触模式中，任务操作已暂停</div>
        <button class="btn btn-primary" :disabled="busy" @click="unlock">
          <AppIcon name="unlock" :size="16" />
          解锁
        </button>
      </div>
    </div>
  </Transition>
</template>
