<!-- Küçük ekran: dock'un şu anki ayarlarla görünüşü. -->
<script lang="ts">
  import { app, module, t } from '$lib/app.svelte'
  import Bar from './Bar.svelte'
  import { thickness, visible, type DockState } from './types'

  let { s }: { s: DockState } = $props()
  const c = $derived(s.config)
  const flat = $derived(c.edge !== 'bottom')
  const items = $derived(visible(s, null))
  let box = $state<HTMLElement>()
  let bar = $state<HTMLElement>()
  let zoom = $state(1)
  // Dock sığmıyorsa bütünü küçülür.
  $effect(() => {
    if (!box || !bar) return
    const seen = new ResizeObserver(() => {
      const [room, need] = flat ? [box!.clientHeight, bar!.offsetHeight] : [box!.clientWidth, bar!.offsetWidth]
      zoom = Math.min(1, (room - 28) / need)
    })
    seen.observe(box)
    seen.observe(bar)
    return () => seen.disconnect()
  })
  const vpn = $derived(module('tunnel')?.on ? (app.snap.modules.find((m) => m.id === 'tunnel')?.summary ?? null) : null)
</script>

<div class={['screen', c.edge]} bind:this={box} role="img" aria-label={t('Preview of the dock', 'Dock’un önizlemesi')}>
  <div class="window" aria-hidden="true"><i></i><i></i><i></i></div>
  <div class="hold" style:scale={zoom} style:--m="{c.margin}px" style:--t="{thickness(c.size)}px" inert>
    <Bar {s} {items} size={c.size} {vpn} still bind:el={bar} />
  </div>
</div>

<style>
  .screen { position: relative; height: 210px; border-radius: var(--r); border: 1px solid var(--line); overflow: hidden; display: flex; justify-content: center; background: linear-gradient(160deg, color-mix(in oklab, var(--accent) 34%, var(--raised)), color-mix(in oklab, var(--vpn) 30%, var(--raised)) 60%, color-mix(in oklab, var(--dpi) 26%, var(--raised))); }
  .left, .right { height: 340px; }
  .window { position: absolute; inset: 26px 22% 42%; border-radius: 10px; background: var(--solid); border: 1px solid var(--line); opacity: 0.85; padding: 11px 13px; display: flex; gap: 6px; }
  .window i { width: 8px; height: 8px; border-radius: 4px; background: var(--line); }
  .hold { position: absolute; bottom: var(--m); transform-origin: bottom; }
  .left .hold, .right .hold { inset: 0 auto 0 var(--m); display: flex; align-items: center; transform-origin: left; }
  .right .hold { inset: 0 var(--m) 0 auto; transform-origin: right; }
</style>
