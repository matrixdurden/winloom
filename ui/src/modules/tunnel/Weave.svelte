<!-- Haftalık düzen, dokuma gibi: her gün bir atkı ipliği, rengi o saatin modu.
     `onrange` verilirse üstünde sürükleyerek aralık (birkaç güne birden) seçilir. -->
<script lang="ts">
  import { t } from '$lib/app.svelte'
  import { Seg } from '$kit'
  import { clock, dayNames, modeName, type Decision, type Mode, type Plan } from './types'

  interface Props {
    plan: Plan
    days?: (Mode | null)[]
    onday?: (day: number, mode: Mode | null) => void
    onrange?: (days: number[], start: number, end: number) => void
    onrule?: (id: number) => void
  }
  let { plan, days, onday, onrange, onrule }: Props = $props()

  const STEP = 30
  const DAY = 1440
  let tracks: HTMLElement[] = $state([])
  let drag = $state<{ from: number; to: number; row: number; row2: number; moved: boolean } | null>(null)
  const area = $derived(drag && { a: Math.min(drag.from, drag.to), b: Math.max(drag.from, drag.to) + STEP, r1: Math.min(drag.row, drag.row2), r2: Math.max(drag.row, drag.row2) })

  function at(e: PointerEvent) {
    const box = tracks[0].getBoundingClientRect()
    const m = Math.floor((((e.clientX - box.left) / box.width) * DAY) / STEP) * STEP
    let row = tracks.findIndex((x) => e.clientY < x.getBoundingClientRect().bottom + 4)
    if (row < 0) row = 6
    return { m: Math.min(DAY - STEP, Math.max(0, m)), row }
  }
  function down(e: PointerEvent) {
    if (!onrange || e.button) return
    const p = at(e)
    drag = { from: p.m, to: p.m, row: p.row, row2: p.row, moved: false }
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  }
  function move(e: PointerEvent) {
    if (!drag) return
    const p = at(e)
    if (p.m !== drag.to || p.row !== drag.row2) drag = { ...drag, to: p.m, row2: p.row, moved: true }
  }
  function up() {
    if (!drag || !area) return
    const { moved, row, from } = drag
    const range = area
    drag = null
    const hit = plan.days[row].slices.find((s) => from >= s.from && from < s.to)?.decision
    if (!moved && hit?.why === 'rule') return onrule?.(hit.id)
    const rows = Array.from({ length: range.r2 - range.r1 + 1 }, (_, i) => range.r1 + i)
    onrange?.(rows, range.a, moved ? range.b % DAY : Math.min(DAY, range.a + 120) % DAY)
  }
  const tip = (d: Decision | null, a: number, b: number) => `${clock(a)}–${clock(b)} · ${d ? modeName(d.mode) : t('left as it is', 'dokunulmaz')}${d?.name ? ` · ${d.name}` : ''}`
  const choices = $derived([
    { value: 'vpn' as Mode | null, name: 'VPN', tone: 'vpn' },
    { value: 'dpi' as Mode | null, name: 'DPI', tone: 'dpi' },
    { value: 'off' as Mode | null, name: t('Off', 'Kapalı') },
    { value: null, name: t('Free', 'Serbest') },
  ])
</script>

<div class={['weave', { edit: onrange, pick: onday }]}>
  <div class="hours num" aria-hidden="true">{#each [0, 6, 12, 18, 24] as h}<span style:left="{(h / 24) * 100}%">{String(h).padStart(2, '0')}</span>{/each}</div>
  {#each plan.days as d, i (i)}
    {const today = $derived(plan.now.day === i)}
    <div class={['day', { today }]}>
      <span class="name">{dayNames()[i]}</span>
      {#if onday && days}
        <span class="pick"><Seg small label={dayNames(true)[i]} options={choices} value={days[i]} onchange={(m) => onday(i, m)} /></span>
      {/if}
      <div class="track" role="presentation" bind:this={tracks[i]} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={() => (drag = null)}>
        {#each d.slices as s}
          <i class={[`${s.decision?.mode ?? 'none'} by-${s.decision?.why ?? 'none'}`, { odd: i % 2 }]} style:left="{(s.from / DAY) * 100}%" style:width="{((s.to - s.from) / DAY) * 100}%" title={tip(s.decision, s.from, s.to)}></i>
        {/each}
        {#if today}<b style:left="{(plan.now.minute / DAY) * 100}%"></b>{/if}
        {#if drag && area && i >= area.r1 && i <= area.r2}<em style:left="{(area.a / DAY) * 100}%" style:width="{((area.b - area.a) / DAY) * 100}%">{#if i === area.r1}<span class="num">{clock(area.a)}–{clock(area.b)}</span>{/if}</em>{/if}
      </div>
    </div>
  {/each}
</div>

<style>
  .weave { container-type: inline-size; display: flex; flex-direction: column; padding: 12px 18px 14px; }
  .hours { position: relative; height: 18px; margin-left: 58px; font-size: 0.78rem; color: var(--faint); }
  .pick .hours { margin-left: 318px; }
  .hours span { position: absolute; transform: translateX(-50%); }
  .hours span:first-child { transform: none; }
  .hours span:last-child { transform: translateX(-100%); }
  .day { display: grid; grid-template-columns: 58px 1fr; align-items: center; min-height: 36px; }
  .pick .day { grid-template-columns: 58px 260px 1fr; }
  .name { color: var(--muted); font-size: 0.93rem; }
  .today .name { color: var(--text); font-weight: 600; }
  .track { position: relative; height: 34px; touch-action: none; }
  .edit .track { cursor: crosshair; }
  i { position: absolute; top: 50%; height: 14px; transform: translateY(-50%); padding: 0 1px; }
  i::before { content: ''; display: block; height: 100%; border-radius: 4px; background-color: var(--mode);
    /* Atkının çözgünün altından geçtiği saatler biraz koyulaşır; komşu günlerde sıra kayar. */
    background-image: linear-gradient(to right, transparent 50%, color-mix(in oklab, var(--solid) calc(var(--weave) * 42%), transparent) 50%); }
  i::before { background-size: 14px 100%; }
  i.odd::before { background-position-x: 7px; }
  i.off { height: 4px; }
  i.off::before { background-image: none; }
  i.none { height: 2px; }
  i.none::before { background: repeating-linear-gradient(to right, var(--line) 0 5px, transparent 5px 10px); border-radius: 0; }
  i.by-exception::before { outline: 1.5px solid var(--text); outline-offset: 1px; }
  .edit i.by-rule { cursor: pointer; }
  b { position: absolute; top: 1px; bottom: 1px; width: 2px; margin-left: -1px; border-radius: 1px; background: var(--text); box-shadow: 0 0 0 2px var(--solid); }
  em { position: absolute; inset-block: 3px; border-radius: 5px; border: 1.5px solid var(--text); background: color-mix(in oklab, var(--text) 18%, transparent); font-style: normal; pointer-events: none; z-index: 2; }
  em span { position: absolute; bottom: calc(100% + 4px); left: 0; padding: 2px 8px; border-radius: 6px; background: var(--text); color: var(--solid); font-size: 0.82rem; white-space: nowrap; }
  @container (max-width: 700px) {
    .pick .hours { margin-left: 0; }
    .pick .day { grid-template-columns: 58px 1fr; row-gap: 2px; padding-bottom: 4px; }
    .pick .track { grid-column: 1 / -1; }
  }
</style>
