<!-- Pencere önizlemesi: kartlardaki boş kutuların üstüne Windows (DWM) pencerelerin canlı küçük resmini çizer. -->
<script lang="ts">
  import { X } from '@lucide/svelte'
  import { tick, untrack } from 'svelte'
  import { call, t } from '$lib/app.svelte'
  import type { Item } from '../../modules/dock/types'
  import type { Send } from './Menu.svelte'

  let { item, at, close, send }: { item: Item; /** Panelin yeri; değişince resimler de taşınır. */ at?: string; close: () => void; send: Send } = $props()

  interface Win { hwnd: number; title: string; w: number; h: number }
  let windows = $state.raw<Win[]>([])
  let root = $state<HTMLElement>()
  const W = 230
  const H = 144
  const few = $derived(windows.length < 4 ? 1 : 0.8)

  const handles = $derived(item.windows.map((w) => w[0]).join())
  $effect(() => {
    void handles
    const id = untrack(() => item.id)
    send('preview', { id }).then((v) => (windows = (v as Win[]) ?? []))
  })
  $effect(() => {
    const ready = at && windows.length
    tick().then(() => {
      if (!root || !ready) return
      const places = [...root.querySelectorAll<HTMLElement>('[data-hwnd]')].map((e) => {
        const r = e.getBoundingClientRect()
        return [Number(e.dataset.hwnd), [r.left, r.top, r.width, r.height].map((v) => Math.round(v * devicePixelRatio))]
      })
      send('thumbs', { places })
    })
  })
  const box = (w: Win) => {
    if (!w.w) return { w: W * 0.7, h: H }
    const k = Math.min(W / w.w, H / w.h) * few
    return { w: Math.max(110, w.w * k), h: w.h * k, img: w.w * k }
  }
  function choose(w: Win) {
    close()
    send('activate', { hwnd: w.hwnd })
  }
  const shut = (w: Win) => void call('dock', 'close', { hwnd: w.hwnd })
</script>

<div class="cards" bind:this={root}>
  {#each windows as w (w.hwnd)}
    {const b = $derived(box(w))}
    <div class="card" style:width="{b.w + 20}px">
      <button class="open" aria-label={w.title} onclick={() => choose(w)} onauxclick={(e) => e.button === 1 && shut(w)}></button>
      <div class="head">
        {#if item.icon}<img src={item.icon} alt="" />{/if}
        <span>{w.title || item.name}</span>
        <button class="x" aria-label={t('Close window', 'Pencereyi kapat')} onclick={() => shut(w)}><X size={14} /></button>
      </div>
      <div class="view" style:height="{H * few}px">
        {#if w.w}<div data-hwnd={w.hwnd} style:width="{b.img}px" style:height="{b.h}px"></div>
        {:else if item.icon}<img src={item.icon} alt="" />{/if}
      </div>
    </div>
  {/each}
</div>

<style>
  .cards { display: flex; flex-wrap: wrap; justify-content: center; max-width: min(1060px, 92vw); max-height: 88vh; overflow: hidden; border-radius: inherit; }
  :global(.left) .cards, :global(.right) .cards { max-width: 560px; }
  .card { position: relative; flex: 1 0 auto; display: flex; flex-direction: column; padding: 2px 10px 10px; overflow: hidden; }
  .card:hover { background: var(--hover); }
  .open { position: absolute; inset: 0; z-index: 1; }
  .head { position: relative; z-index: 2; display: flex; align-items: center; gap: 8px; height: 34px; font-size: 13px; pointer-events: none; }
  .head img { width: 17px; height: 17px; }
  .head span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .x { display: grid; place-items: center; width: 24px; height: 24px; margin-right: -4px; border-radius: 6px; color: var(--muted); opacity: 0; pointer-events: auto; }
  .card:hover .x, .x:focus-visible { opacity: 1; }
  .x:hover { background: var(--bad); color: var(--solid); }
  .view { display: grid; place-items: center; }
  .view > img { width: 56px; height: 56px; opacity: 0.9; }
</style>
