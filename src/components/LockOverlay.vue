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
    <!-- 透明遮罩：内容清晰可见，仅拦截业务操作，只保留解锁入口 -->
    <div v-if="settings.locked" class="lock-overlay" role="dialog" aria-label="已锁定" aria-modal="true">
      <div class="lock-pill">
        <span class="lock-state">
          <AppIcon name="lock" :size="14" />
          已锁定 · 仅可解锁
        </span>
        <button class="btn btn-primary btn-sm" type="button" :disabled="busy" @click="unlock">
          <AppIcon name="unlock" :size="14" />
          解锁
        </button>
      </div>
    </div>
  </Transition>
</template>
