<!-- Sesin dalgası; iki ucundaki tutamaçla kırpılır. Yön tuşları 0,05 sn kaydırır. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import { run, t } from '$lib/app.svelte'
  import { Button } from '$kit'
  import type { Shape, Sound } from './types'
  let { sound: x, progress, ontrim }: { sound: Sound; progress: number | null; ontrim: (start: number, end: number) => void } = $props()

  let shape = $state.raw<Shape | null>(null)
  $effect(() => {
    void run<Shape>('soundboard', 'shape', { id: x.id }).then((r) => (shape = r ?? null))
  })
  const total = $derived(shape?.duration || x.duration || 1)
  let start = $state(untrack(() => x.start))
  let end = $state(untrack(() => x.end || x.duration))
  // Durum dışarıdan değişirse (sürüklemiyorken) uy.
  let held = $state<'start' | 'end' | null>(null)
  $effect(() => {
    const [a, b] = [x.start, x.end || total]
    if (!untrack(() => held)) [start, end] = [a, b]
  })
  const trimmed = $derived(start > 0.005 || end < total - 0.005)
  const path = $derived.by(() => {
    const p = shape?.peaks ?? []
    const top = Math.max(0.05, ...p)
    return p.map((v, i) => `M${i + 0.5} ${50 - (v / top) * 46}V${50 + (v / top) * 46}`).join('')
  })

  let box: HTMLDivElement
  const least = 0.05
  function to(which: 'start' | 'end', v: number) {
    if (which === 'start') start = Math.max(0, Math.min(v, end - least))
    else end = Math.min(total, Math.max(v, start + least))
  }
  const save = () => ontrim(start, end >= total - 0.005 ? 0 : end)
  function move(e: PointerEvent) {
    const r = box.getBoundingClientRect()
    if (held) to(held, ((e.clientX - r.left) / r.width) * total)
  }
  function key(e: KeyboardEvent, which: 'start' | 'end') {
    const by = { ArrowLeft: -0.05, ArrowRight: 0.05 }[e.key]
    if (!by) return
    e.preventDefault()
    to(which, (which === 'start' ? start : end) + by)
    save()
  }
  const say = (v: number) => `${v.toFixed(2).replace('.', ',')} ${t('s', 'sn')}`
</script>

<div>
  <div class="wave" bind:this={box}>
    {#if shape}<svg viewBox="0 0 {shape.peaks.length} 100" preserveAspectRatio="none" aria-hidden="true"><path d={path} /></svg>{/if}
    <span class="cut" style:left="0" style:width="{(start / total) * 100}%"></span>
    <span class="cut" style:right="0" style:width="{(1 - end / total) * 100}%"></span>
    {#if progress !== null}<span class="at" style:left="{((start + progress * (end - start)) / total) * 100}%"></span>{/if}
    {#each ['start', 'end'] as const as which}
      {const v = $derived(which === 'start' ? start : end)}
      <button class="grip" role="slider" aria-label={which === 'start' ? t('Start', 'Baş') : t('End', 'Son')} aria-valuemin={0} aria-valuemax={total} aria-valuenow={v} aria-valuetext={say(v)} style:left="{(v / total) * 100}%"
        onpointerdown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); held = which }} onpointermove={move} onpointerup={() => { held = null; save() }} onkeydown={(e) => key(e, which)}></button>
    {/each}
  </div>
  <p class="num">
    {trimmed ? t(`${say(start)} to ${say(end)}, plays ${say(end - start)}`, `${say(start)} – ${say(end)}, çalan ${say(end - start)}`) : say(total)}
    {#if trimmed}<Button kind="ghost" onclick={() => ontrim(0, 0)}>{t('Undo trimming', 'Kırpmayı geri al')}</Button>{:else}<span>{t('Drag the ends to trim', 'Kırpmak için uçları sürükle')}</span>{/if}
  </p>
</div>

<style>
  .wave { position: relative; height: 92px; border-radius: var(--r-s); background: var(--raised); touch-action: none; }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; }
  path { stroke: var(--accent); stroke-width: 0.8; fill: none; }
  .cut { position: absolute; top: 0; bottom: 0; background: color-mix(in oklab, var(--solid) 74%, transparent); }
  .at { position: absolute; top: 0; bottom: 0; width: 2px; margin-left: -1px; background: var(--text); }
  .grip { position: absolute; top: 0; bottom: 0; width: 18px; margin-left: -9px; cursor: ew-resize; touch-action: none; }
  .grip::before { content: ''; position: absolute; inset: 0 8px; background: var(--text); }
  .grip::after { content: ''; position: absolute; top: calc(50% - 13px); left: 5px; width: 8px; height: 26px; border-radius: 4px; background: var(--text); }
  p { display: flex; align-items: center; justify-content: space-between; min-height: 2.15rem; padding-top: 4px; color: var(--muted); font-size: 0.89rem; }
</style>
