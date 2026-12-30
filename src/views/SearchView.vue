<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import type { HighlightRange, SearchCategory, SearchResultItem } from '@/types/search'
import { api } from '@/api'
import { statusLabel } from '@/utils/format'
import { toneOfStatus } from '@/utils/overdue'
import { WORK_ITEM_KIND_ISSUE, WORK_ITEM_KIND_REQUIREMENT } from '@/types/workItem'
import { statusOptions, type TagTone } from '@/utils/workItem'
import { errorMessage } from '@/utils/toast'
import AppIcon from '@/components/AppIcon.vue'

const props = defineProps<{ query: string }>()
const emit = defineEmits<{ select: [item: SearchResultItem]; close: [] }>()

interface Segment {
  text: string
  hit: boolean
}

const CATEGORY_LABEL: Record<SearchCategory, string> = {
  task: '待办',
  repeat: '周期',
  issue: '问题',
  idea: '想法',
  subtask: '子项',
}

const results = ref<SearchResultItem[]>([])
const loading = ref(false)
const error = ref('')
const selected = ref(0)
const listEl = ref<HTMLElement | null>(null)
let requestSeq = 0

/** 把文本按高亮区间切成 [普通/高亮] 片段（按 Unicode 码点下标，与后端一致） */
function splitHighlights(text: string, ranges: HighlightRange[]): Segment[] {
  if (!text) return []
  const chars = Array.from(text)
  if (!ranges || ranges.length === 0) return [{ text, hit: false }]
  const sorted = [...ranges].sort((a, b) => a.start - b.start)
  const segments: Segment[] = []
  let pos = 0
  for (const r of sorted) {
    const start = Math.max(pos, Math.min(chars.length, r.start))
    const end = Math.max(start, Math.min(chars.length, r.end))
    if (end <= pos) continue
    if (start > pos) segments.push({ text: chars.slice(pos, start).join(''), hit: false })
    segments.push({ text: chars.slice(start, end).join(''), hit: true })
    pos = end
  }
  if (pos < chars.length) segments.push({ text: chars.slice(pos).join(''), hit: false })
  return segments.filter((s) => s.text.length > 0)
}

const rows = computed(() =>
  results.value.map((item) => ({
    item,
    titleSegs: splitHighlights(item.title, item.titleHighlights),
    snippetSegs: splitHighlights(item.snippet, item.snippetHighlights),
  })),
)

interface StatusInfo {
  label: string
  tone: TagTone
}

function statusInfo(item: SearchResultItem): StatusInfo {
  switch (item.category) {
    case 'task':
      return { label: statusLabel(item.status), tone: toneOfStatus(item.status) as TagTone }
    case 'repeat':
      return item.status === 0 ? { label: '启用中', tone: 'accent' } : { label: '已暂停', tone: 'muted' }
    case 'issue':
    case 'idea': {
      const kind = item.category === 'idea' ? WORK_ITEM_KIND_REQUIREMENT : WORK_ITEM_KIND_ISSUE
      const option = statusOptions(kind).find((s) => s.value === item.status)
      return { label: option?.label ?? '未知状态', tone: option?.tone ?? 'muted' }
    }
    default:
      return { label: statusLabel(item.status), tone: toneOfStatus(item.status) as TagTone }
  }
}

async function runSearch() {
  const q = props.query.trim()
  const seq = ++requestSeq
  error.value = ''
  if (!q) {
    results.value = []
    loading.value = false
    return
  }
  loading.value = true
  try {
    const list = await api.searchAll(q)
    if (seq !== requestSeq) return
    results.value = list
    selected.value = 0
  } catch (e) {
    if (seq !== requestSeq) return
    results.value = []
    error.value = errorMessage(e, '搜索失败，请重试')
  } finally {
    if (seq === requestSeq) loading.value = false
  }
}

watch(
  () => props.query,
  () => {
    void runSearch()
  },
  { immediate: true },
)

function choose(item: SearchResultItem) {
  emit('select', item)
}

function moveSelection(delta: number) {
  const total = rows.value.length
  if (total === 0) return
  selected.value = (selected.value + delta + total) % total
  void nextTick(() => {
    listEl.value?.querySelector<HTMLElement>('.result-item.active')?.scrollIntoView({ block: 'nearest' })
  })
}

function onKey(e: KeyboardEvent) {
  if (e.isComposing) return
  if (e.key === 'Escape') {
    emit('close')
    return
  }
  if (!props.query.trim() || rows.value.length === 0) return
  if (e.key === 'ArrowDown') {
    e.preventDefault()
    moveSelection(1)
  } else if (e.key === 'ArrowUp') {
    e.preventDefault()
    moveSelection(-1)
  } else if (e.key === 'Enter') {
    e.preventDefault()
    const row = rows.value[selected.value]
    if (row) choose(row.item)
  }
}

onMounted(() => window.addEventListener('keydown', onKey))
onUnmounted(() => window.removeEventListener('keydown', onKey))
</script>

<template>
  <section class="view search-view">
    <div v-if="!query.trim()" class="card search-state">
      <div class="state-icon"><AppIcon name="search" :size="22" /></div>
      <div class="state-title">输入关键词开始搜索</div>
      <div class="state-desc">搜索范围：待办、周期任务、子项、问题跟进、想法清单</div>
    </div>

    <div v-else-if="error" class="card search-state error">
      <div class="state-icon"><AppIcon name="alert" :size="22" /></div>
      <div class="state-title">{{ error }}</div>
    </div>

    <div v-else-if="loading && results.length === 0" class="card search-state">
      <div class="state-icon"><AppIcon name="search" :size="22" /></div>
      <div class="state-title">搜索中…</div>
    </div>

    <div v-else-if="results.length === 0" class="card search-state">
      <div class="state-icon"><AppIcon name="search" :size="22" /></div>
      <div class="state-title">没有找到匹配「{{ query }}」的内容</div>
      <div class="state-desc">只做字面匹配（不支持同义词），多个词需同时命中，可以试试减少关键词</div>
    </div>

    <div v-else class="card result-card">
      <div class="result-summary">
        找到 {{ results.length }} 条结果
        <span class="result-hint">↑↓ 选择 · Enter 跳转 · Esc 返回</span>
      </div>
      <ul ref="listEl" class="result-list" role="listbox" aria-label="搜索结果">
        <li
          v-for="(row, index) in rows"
          :key="`${row.item.category}-${row.item.id}`"
          class="result-item"
          :class="{ active: index === selected }"
          role="option"
          :aria-selected="index === selected"
          @mouseenter="selected = index"
          @click="choose(row.item)"
        >
          <div class="result-main">
            <div class="result-title">
              <span class="cat-tag" :class="`cat-${row.item.category}`">
                {{ CATEGORY_LABEL[row.item.category] }}
              </span>
              <span class="title-text">
                <template v-for="(seg, i) in row.titleSegs" :key="i">
                  <mark v-if="seg.hit">{{ seg.text }}</mark>
                  <template v-else>{{ seg.text }}</template>
                </template>
              </span>
            </div>

            <div v-if="row.item.snippet" class="result-snippet">
              <template v-for="(seg, i) in row.snippetSegs" :key="i">
                <mark v-if="seg.hit">{{ seg.text }}</mark>
                <template v-else>{{ seg.text }}</template>
              </template>
            </div>

            <div class="result-meta">
              <span class="status-text" :class="statusInfo(row.item).tone">
                {{ statusInfo(row.item).label }}
              </span>
              <span v-if="row.item.category === 'subtask' && row.item.context" class="meta-context">
                所属待办：{{ row.item.context }}
              </span>
            </div>
          </div>
          <AppIcon name="chevronRight" :size="14" class="result-arrow" />
        </li>
      </ul>
    </div>
  </section>
</template>

<style scoped>
.search-view {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.search-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 44px 20px;
  text-align: center;
}
.search-state.error .state-title {
  color: var(--danger);
}
.state-icon {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  border-radius: 50%;
  background: var(--bg-subtle);
  color: var(--text-muted);
}
.state-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--text);
  word-break: break-word;
}
.state-desc {
  font-size: 12.5px;
  color: var(--text-muted);
  line-height: 1.6;
}
.result-card {
  padding: 8px;
}
.result-summary {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 10px;
  padding: 8px 10px 6px;
  font-size: 12px;
  color: var(--text-muted);
}
.result-hint {
  white-space: nowrap;
}
.result-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.result-item {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 10px 12px;
  border-radius: var(--radius-sm);
  border: 1px solid transparent;
  cursor: pointer;
  transition:
    background var(--transition),
    border-color var(--transition);
}
.result-item:hover,
.result-item.active {
  background: var(--bg-subtle);
  border-color: var(--border);
}
.result-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.result-title {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  font-size: 14px;
  font-weight: 600;
  line-height: 1.45;
  color: var(--text);
  word-break: break-word;
}
.title-text {
  min-width: 0;
  word-break: break-word;
}
.cat-tag {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 7px;
  border-radius: var(--radius-pill);
  font-size: 11px;
  font-weight: 600;
  flex-shrink: 0;
}
.cat-task,
.cat-repeat {
  color: var(--accent);
  background: var(--accent-soft);
}
.cat-issue {
  color: var(--warning);
  background: var(--warning-soft);
}
.cat-idea {
  color: var(--success);
  background: var(--success-soft);
}
.cat-subtask {
  color: var(--text-secondary);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
}
.result-snippet {
  font-size: 12.5px;
  line-height: 1.55;
  color: var(--text-secondary);
  word-break: break-word;
}
.result-title mark,
.result-snippet mark {
  background: color-mix(in srgb, var(--warning) 34%, transparent);
  color: inherit;
  padding: 0 1px;
  border-radius: 3px;
}
.result-meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 2px 10px;
  font-size: 11.5px;
  color: var(--text-muted);
  min-width: 0;
}
.status-text {
  font-weight: 600;
  white-space: nowrap;
}
.status-text.accent {
  color: var(--accent);
}
.status-text.success {
  color: var(--success);
}
.status-text.warning {
  color: var(--warning);
}
.status-text.danger {
  color: var(--danger);
}
.status-text.muted {
  color: var(--text-muted);
}
.meta-context {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}
.result-arrow {
  color: var(--text-muted);
  margin-top: 3px;
  flex-shrink: 0;
  opacity: 0;
  transition: opacity var(--transition);
}
.result-item:hover .result-arrow,
.result-item.active .result-arrow {
  opacity: 1;
}
</style>
