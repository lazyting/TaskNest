<script setup lang="ts">
import { computed } from 'vue'
import { useSettingsStore } from '@/stores/settingsStore'

/**
 * 自定义背景图层：<img> 同级的两个绝对定位层（背景图 + 主题色遮罩）。
 * - main：铺在主窗口壳层下方，卡片/侧栏在开启背景图时略透明以透出背景
 * - widget：铺在悬浮组件壳层背景之上；整体跟随组件透明度滑杆（0% 时连同遮罩一起透明）
 */
const props = defineProps<{ variant: 'main' | 'widget' }>()

const settings = useSettingsStore()

const visible = computed(() => {
  if (!settings.backgroundUrl) return false
  return props.variant === 'main' || settings.backgroundWidget
})

const imageStyle = computed(() => ({
  backgroundImage: `url("${settings.backgroundUrl}")`,
  backgroundSize: settings.backgroundFit,
  opacity:
    props.variant === 'widget'
      ? `calc(${clamp(settings.backgroundOpacity)} * var(--window-opacity))`
      : String(clamp(settings.backgroundOpacity)),
}))

const dimStyle = computed(() => ({
  background: `color-mix(in srgb, var(--bg) ${Math.round(clampDim(settings.backgroundDim) * 100)}%, transparent)`,
  opacity: props.variant === 'widget' ? 'var(--window-opacity)' : '1',
}))

function clamp(v: number): number {
  return Math.min(1, Math.max(0, Number.isFinite(v) ? v : 1))
}
function clampDim(v: number): number {
  return Math.min(0.9, Math.max(0, Number.isFinite(v) ? v : 0.3))
}
</script>

<template>
  <div v-if="visible" class="app-bg" aria-hidden="true">
    <div class="app-bg-image" :style="imageStyle"></div>
    <div class="app-bg-dim" :style="dimStyle"></div>
  </div>
</template>

<style scoped>
.app-bg {
  position: absolute;
  inset: 0;
  z-index: -1;
  overflow: hidden;
  border-radius: inherit;
  pointer-events: none;
}
.app-bg-image {
  position: absolute;
  inset: 0;
  background-position: center;
  background-repeat: no-repeat;
}
.app-bg-dim {
  position: absolute;
  inset: 0;
}
</style>
