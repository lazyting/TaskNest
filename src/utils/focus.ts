/**
 * 定位并短暂高亮列表中的目标元素（全局搜索结果跳转定位用）。
 * 延迟一小段时间等待目标视图完成渲染，再滚动到视口中间并播放高亮描边动画。
 */
export function flashFocusTarget(selector: string, delay = 80): void {
  window.setTimeout(() => {
    const el = document.querySelector<HTMLElement>(selector)
    if (!el) return
    el.scrollIntoView({ block: 'center', behavior: 'smooth' })
    el.classList.remove('focus-flash')
    // 强制重排，保证同一元素连续触发时动画可以重新播放
    void el.offsetWidth
    el.classList.add('focus-flash')
    window.setTimeout(() => el.classList.remove('focus-flash'), 2200)
  }, delay)
}
