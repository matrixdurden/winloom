<!-- Duvar kâğıdının üstündeki parçacıklar. Boyutlar kapsayanın yüksekliğine göre (cqh): önizlemede ve
     masaüstünde aynı görünür. `onmove` verilirse sürüklenebilir. -->
<script lang="ts">
  import { Cloud, CloudDrizzle, CloudFog, CloudLightning, CloudRain, CloudSnow, CloudSun, Moon, Sun } from '@lucide/svelte'
  import { t } from '$lib/app.svelte'
  import { tell, type WidgetText } from './words'
  import type { Weather, Widget } from './list'

  interface Props { widgets: Widget[]; weather: Weather | null; grid: number[]; active?: boolean; chosen?: number | null; onmove?: (id: number, x: number, y: number) => void; onchoose?: (id: number) => void }
  let { widgets, weather, grid, active = true, chosen = null, onmove, onchoose }: Props = $props()

  let now = $state(new Date())
  const fine = $derived(widgets.some((w) => (w.kind === 'clock' && w.seconds) || w.kind === 'analog'))
  $effect(() => {
    if (!active) return
    const every = fine ? 1000 : 60000
    let timer: ReturnType<typeof setTimeout>
    // Saat vuruşuna oturur: saniye ya da dakika tam değişirken.
    const tick = () => ((now = new Date()), (timer = setTimeout(tick, every - (Date.now() % every) + 5)))
    tick()
    return () => clearTimeout(timer)
  })

  const fonts = { modern: "'Segoe UI Variable Display', 'Segoe UI', sans-serif", wide: "Bahnschrift, 'Segoe UI', sans-serif", serif: 'Georgia, serif', mono: "'JetBrains Mono Variable', Consolas, monospace" }
  const icon = (w: Weather) => {
    const c = w.code
    if (c <= 1) return w.day ? Sun : Moon
    if (c === 2) return CloudSun
    if (c === 3) return Cloud
    if (c <= 48) return CloudFog
    if (c <= 57) return CloudDrizzle
    if ((c >= 71 && c <= 77) || c === 85 || c === 86) return CloudSnow
    return c >= 95 ? CloudLightning : CloudRain
  }
  /** Zeminin o yerdeki parlaklığına göre koyu ya da açık yazı. */
  const ink = (w: Widget) => {
    if (w.color) return w.color
    const x = Math.min(15, Math.floor(w.x * 16))
    const y = Math.min(8, Math.floor(w.y * 9))
    const near = [-2, -1, 0, 1, 2].map((d) => grid[y * 16 + Math.min(15, Math.max(0, x + d))] ?? 0)
    return near.reduce((a, b) => a + b, 0) / 5 > 0.62 ? '#14161c' : '#ffffff'
  }

  let box = $state<HTMLElement>()
  function drag(e: PointerEvent & { currentTarget: HTMLElement }, w: Widget) {
    if (!onmove || !box) return
    if (e.type === 'pointerdown') {
      e.currentTarget.setPointerCapture(e.pointerId)
      onchoose?.(w.id)
    } else if (e.buttons) {
      const r = box.getBoundingClientRect()
      // Ortaya yaklaşınca ortaya oturur.
      const snap = (v: number) => (Math.abs(v - 0.5) < 0.012 ? 0.5 : Math.min(0.98, Math.max(0.02, v)))
      onmove(w.id, snap((e.clientX - r.left) / r.width), snap((e.clientY - r.top) / r.height))
    }
  }
  function key(e: KeyboardEvent, w: Widget) {
    const d = { ArrowLeft: [-0.01, 0], ArrowRight: [0.01, 0], ArrowUp: [0, -0.01], ArrowDown: [0, 0.01] }[e.key]
    if (!d || !onmove) return
    e.preventDefault()
    onmove(w.id, w.x + d[0], w.y + d[1])
  }
</script>

{#snippet body(w: Widget, x: WidgetText)}
  {#if w.kind === 'analog'}
    {const h = $derived(now.getHours() * 30 + now.getMinutes() / 2)}
    <svg class="dial" viewBox="-50 -50 100 100" aria-hidden="true">
      <circle r="47" fill="none" stroke="currentColor" stroke-width="1.4" opacity="0.5" />
      {#each { length: 12 } as _, i}<line y1={i % 3 ? -42 : -40} y2="-44.5" stroke="currentColor" stroke-width={i % 3 ? 1 : 2.4} stroke-linecap="round" transform="rotate({i * 30})" />{/each}
      <line y1="5" y2="-25" stroke="currentColor" stroke-width="3.6" stroke-linecap="round" transform="rotate({h})" />
      <line y1="6" y2="-37" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" transform="rotate({now.getMinutes() * 6 + now.getSeconds() / 10})" />
      {#if w.seconds}<line y1="9" y2="-40" stroke="var(--accent)" stroke-width="1" stroke-linecap="round" transform="rotate({now.getSeconds() * 6})" />{/if}
      <circle r="2.4" fill="currentColor" />
    </svg>
  {:else if w.kind === 'calendar'}
    <div class="month">{x.big}</div>
    <div class="days">
      {#each x.week as d}<i>{d}</i>{/each}
      {#each { length: x.lead } as _}<b></b>{/each}
      {#each { length: x.count } as _, i}<b class={{ today: i + 1 === now.getDate() }}>{i + 1}</b>{/each}
    </div>
  {:else if w.kind === 'weather'}
    {const Icon = $derived(weather ? icon(weather) : Cloud)}
    <div class="weather"><span class="sky"><Icon size="100%" strokeWidth={1.4} /></span><span><span class="temp">{x.big}</span><span class="small">{x.small}</span></span></div>
  {:else}
    <div class={['big', w.kind]}>{x.big}</div>
    {#if x.small}<div class="small">{x.small}</div>{/if}
  {/if}
{/snippet}

<div class="all" bind:this={box}>
  {#each widgets as w (w.id)}
    {const x = $derived(tell(w, now, weather))}
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_no_noninteractive_tabindex -->
    <div
      class={['w', w.style, { edit: onmove, chosen: chosen === w.id }]}
      style:left="{w.x * 100}%"
      style:top="{w.y * 100}%"
      style:--k={w.size}
      style:color={ink(w)}
      style:font-family={fonts[w.font]}
      data-ink={ink(w) === '#14161c' ? 'dark' : 'light'}
      tabindex={onmove ? 0 : undefined}
      aria-label={onmove ? t('Move with the mouse or arrow keys', 'Fareyle ya da ok tuşlarıyla taşı') : undefined}
      onpointerdown={(e) => drag(e, w)}
      onpointermove={(e) => drag(e, w)}
      onkeydown={(e) => key(e, w)}
    >
      {@render body(w, x)}
    </div>
  {/each}
</div>

<style>
  .all { position: absolute; inset: 0; container-type: size; overflow: hidden; pointer-events: none; }
  .w { position: absolute; transform: translate(-50%, -50%); font-size: calc(var(--k) * 2.4cqh); line-height: 1.15; text-align: center; white-space: pre; font-variant-numeric: tabular-nums; }
  .w[data-ink='light'].plain { text-shadow: 0 0.05em 0.5em rgb(0 0 0 / 0.35); }
  .edit { pointer-events: auto; cursor: grab; touch-action: none; border-radius: 0.4em; }
  .edit:hover { outline: 1px dashed currentColor; outline-offset: 6px; }
  .chosen { outline: 2px solid var(--accent) !important; outline-offset: 6px; }
  .card, .glass { padding: 0.9em 1.3em; border-radius: 1em; }
  .card { background: rgb(12 14 20 / 0.62); }
  .card[data-ink='dark'] { background: rgb(250 250 252 / 0.78); }
  .glass { background: rgb(255 255 255 / 0.14); backdrop-filter: blur(1.1cqh) saturate(1.3); box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.18); }
  .big { font-size: 1.7em; font-weight: 560; letter-spacing: -0.01em; }
  .big.clock { font-size: 5em; font-weight: 600; letter-spacing: -0.035em; line-height: 1; }
  .big.countdown { font-size: 3em; font-weight: 600; letter-spacing: -0.02em; }
  .small { display: block; opacity: 0.8; margin-top: 0.15em; }
  .dial { display: block; width: 9em; height: 9em; }
  .month { font-weight: 600; margin-bottom: 0.6em; text-align: left; padding-left: 0.5em; }
  .days { display: grid; grid-template-columns: repeat(7, 1.9em); gap: 0.15em; font-size: 0.85em; }
  .days i { font-style: normal; opacity: 0.6; font-size: 0.85em; }
  .days b { font-weight: 500; line-height: 1.9em; border-radius: 50%; }
  .days .today { background: var(--accent); color: var(--on-accent); font-weight: 650; }
  .weather { display: flex; align-items: center; gap: 0.7em; text-align: left; }
  .sky { width: 3.1em; height: 3.1em; }
  .temp { display: block; font-size: 2em; font-weight: 580; letter-spacing: -0.02em; line-height: 1.05; }
</style>
