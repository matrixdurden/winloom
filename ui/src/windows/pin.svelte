<!-- Ekrana iğnelenmiş görüntü: tutup taşınır, tekerlek büyütür, Ctrl+tekerlek saydamlaştırır. -->
<script lang="ts">
  import { Copy, X } from '@lucide/svelte'
  import { call, t } from '$lib/app.svelte'

  const label = (window as { __LABEL__?: string }).__LABEL__ ?? ''
  let url = $state<string | null>(null)
  let scale = 1
  let opacity = $state(1)
  call<string>('screenshot', 'pin', { label }).then((u) => (url = u))

  function wheel(e: WheelEvent) {
    e.preventDefault()
    const by = e.deltaY < 0 ? 1.1 : 1 / 1.1
    if (e.ctrlKey) opacity = Math.min(1, Math.max(0.2, opacity * by))
    else call('screenshot', 'pin_scale', { label, scale: (scale = Math.min(5, Math.max(0.1, scale * by))) })
  }
  const close = () => call('screenshot', 'unpin', { label })
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') close()
    if (e.ctrlKey && e.key.toLowerCase() === 'c') call('screenshot', 'pin_copy', { label })
  }
  // Sayfa tekerleği yakınlaştırma için kullanmasın: dinleyici `passive` olmamalı.
  const zoom = (n: HTMLElement) => n.addEventListener('wheel', wheel, { passive: false })
</script>

<svelte:window onkeydown={key} oncontextmenu={(e) => e.preventDefault()} />

<div class="pin" {@attach zoom} data-tauri-drag-region ondblclick={close} role="img" aria-label={t('Pinned screenshot', 'İğnelenmiş görüntü')} style:opacity style:background-image={url ? `url("${url}")` : undefined}>
  <div class="bar">
    <button aria-label={t('Copy', 'Kopyala')} title="Ctrl+C" onclick={() => call('screenshot', 'pin_copy', { label })}><Copy size={15} /></button>
    <button aria-label={t('Close', 'Kapat')} title="Esc" onclick={close}><X size={15} /></button>
  </div>
</div>

<style>
  :global(html[data-view='pin'], html[data-view='pin'] body) { background: transparent; overflow: hidden; }
  .pin { position: fixed; inset: 0; background-size: 100% 100%; box-shadow: inset 0 0 0 1.5px var(--accent); cursor: move; }
  .bar { position: absolute; top: 5px; right: 5px; display: flex; gap: 3px; opacity: 0; transition: opacity var(--fast); }
  .pin:hover .bar, .bar:focus-within { opacity: 1; }
  button { display: grid; place-items: center; width: 26px; height: 26px; border-radius: 6px; background: var(--solid); color: var(--text); box-shadow: 0 1px 5px #0006; }
</style>
