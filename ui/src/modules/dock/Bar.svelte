<!-- Dock'un görünüşü: simgeler ve durum alanı. Fareyi dinlemez; hangi parçanın neresi olduğunu `data-id` ve
     `data-part` söyler. Dock penceresi ve ayar sayfasındaki önizleme aynı parçayı kullanır. -->
<script lang="ts">
  import { BatteryCharging, BatteryFull, BatteryLow, BatteryMedium, BatteryWarning, ChevronUp, EthernetPort, Folder, Volume1, Volume2, VolumeX, Wifi, WifiOff } from '@lucide/svelte'
  import { flip } from 'svelte/animate'
  import { app, t } from '$lib/app.svelte'
  import type { Summary } from '$lib/types'
  import { INSET, batteryText, netText, percent, thickness, volumeText, type DockState, type Item, type Part } from './types'

  interface Props {
    s: DockState
    items: Item[]
    size: number
    scales?: number[]
    /** Adı gösterilen öğe ya da parça. */
    hover?: string | null
    lifted?: string | null
    vpn?: Summary | null
    /** Kımıltısız. */
    still?: boolean
    el?: HTMLElement
    list?: HTMLElement
  }
  let { s, items, size, scales = [], hover = null, lifted = null, vpn = null, still = false, el = $bindable(), list = $bindable() }: Props = $props()
  const c = $derived(s.config)
  const st = $derived(s.status)

  let now = $state(new Date())
  $effect(() => {
    let timer: ReturnType<typeof setTimeout>
    const tick = () => {
      now = new Date()
      timer = setTimeout(tick, 60050 - (Date.now() % 60000))
    }
    tick()
    return () => clearTimeout(timer)
  })
  const locale = $derived(app.snap?.turkish ? 'tr' : 'en-GB')
  const time = $derived(now.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' }))
  const date = $derived(now.toLocaleDateString(locale, { day: 'numeric', month: 'short' }))
  const day = $derived(now.toLocaleDateString(locale, { day: 'numeric', month: 'long', weekday: 'long' }))

  const parts = $derived(
    (
      [
        ['tray', c.tray && c.replace, t('Hidden icons', 'Gizli simgeler')],
        ['vpn', c.vpn && !!vpn, `VPN: ${vpn?.value}`],
        ['net', c.net, netText(st)],
        ['volume', c.volume, volumeText(st)],
        ['battery', c.battery && st.battery !== null, batteryText(st)],
        ['clock', c.clock, day],
      ] as [Part, boolean, string][]
    ).filter((p) => p[1]),
  )
  const low = $derived(st.battery !== null && st.battery <= 15 && !st.plugged)
  const Battery = $derived(st.plugged ? BatteryCharging : low ? BatteryWarning : (st.battery ?? 0) < 35 ? BatteryLow : (st.battery ?? 0) < 75 ? BatteryMedium : BatteryFull)
  const Volume = $derived(st.volume === null || st.muted || st.volume < 0.005 ? VolumeX : st.volume < 0.5 ? Volume1 : Volume2)
</script>

{#snippet name(id: string, text: string)}
  {#if c.labels && hover === id}<span class="name">{text}</span>{/if}
{/snippet}

<div
  class={['bar', c.edge, `mark-${c.indicator}`, { still }]}
  style:--size="{size}px"
  style:--gap="{c.gap}px"
  style:--thick="{thickness(size)}px"
  style:--radius="{c.radius}px"
  style:--solidity="{c.opacity * 100}%"
  style:--in-edge="{INSET.edge}px"
  style:--in-side="{INSET.side}px"
  bind:this={el}
>
  {#if c.start}
    <button class={['part', 'start', { on: hover === 'start' }]} data-part="start" aria-label={t('Start', 'Başlat')}>
      <svg viewBox="0 0 20 20" width="20" height="20" aria-hidden="true"><path d="M2 3.5A1.5 1.5 0 0 1 3.5 2h5.7v7.2H2zM10.8 2h5.7A1.5 1.5 0 0 1 18 3.5v5.7h-7.2zM2 10.8h7.2V18H3.5A1.5 1.5 0 0 1 2 16.5zM10.8 10.8H18v5.7a1.5 1.5 0 0 1-1.5 1.5h-5.7z" /></svg>
      {@render name('start', t('Start', 'Başlat'))}
    </button>
  {/if}
  <div class="items" bind:this={list}>
    {#each items as it, i (it.id)}
      <button
        class={['item', { open: it.windows.length, front: it.front, flash: it.flash || it.badge, launching: it.launching, lifted: lifted === it.id }]}
        style:--s={scales[i] ?? 1}
        data-id={it.id}
        aria-label={it.name}
        animate:flip={{ duration: lifted && !still ? 160 : 0 }}
      >
        <span class="icon">
          {#if it.icon}<img src={it.icon} alt="" draggable="false" />{:else if it.folder}<Folder size="70%" strokeWidth={1.5} />{:else}<i></i>{/if}
          {#if it.badge}<b class="num">{it.badge > 99 ? '99+' : it.badge}</b>{/if}
        </span>
        <span class="marks">{#each { length: c.indicator === 'dots' ? Math.min(3, it.windows.length) : 1 } as _}<span></span>{/each}</span>
        {@render name(it.id, it.name)}
      </button>
    {/each}
  </div>
  {#if parts.length}
    {#if items.length}<span class="sep"></span>{/if}
    <div class="parts">
      {#each parts as [id, , text] (id)}
        <button class={['part', id, { on: hover === id }]} data-part={id} aria-label={text}>
          {#if id === 'tray'}<ChevronUp size={18} strokeWidth={2} />
          {:else if id === 'vpn'}<span class={['dot', vpn?.tone, { dpi: vpn?.value === 'DPI' }]}></span>
          {:else if id === 'net'}{#if st.net === 'none'}<WifiOff size={18} />{:else if st.net === 'ethernet'}<EthernetPort size={18} />{:else}<Wifi size={18} />{/if}
          {:else if id === 'volume'}<Volume size={18} />
          {:else if id === 'battery'}<span class={['battery', { low }]}><Battery size={20} /><small class="num">{percent((st.battery ?? 0) / 100)}</small></span>
          {:else}<span class="clock num"><span>{time}</span>{#if c.date}<small>{date}</small>{/if}</span>{/if}
          {@render name(id, text)}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  /* --ox, --oy: ekranın içine doğru yön. */
  .bar { --ox: 0; --oy: -1; position: relative; display: flex; align-items: flex-end; width: max-content; height: var(--thick); padding: 0 var(--in-side); border-radius: min(var(--radius), calc(var(--thick) / 2)); color: var(--text); }
  .bar::before { content: ''; position: absolute; inset: 0; border-radius: inherit; background: color-mix(in oklab, var(--solid) var(--solidity), transparent); border: 1px solid var(--line); box-shadow: 0 2px 8px rgb(0 0 0 / 0.28); }
  .left, .right { --oy: 0; flex-direction: column; align-items: flex-start; width: var(--thick); height: max-content; padding: var(--in-side) 0; }
  .left { --ox: 1; }
  .right { --ox: -1; align-items: flex-end; }
  .items { display: flex; align-items: inherit; }
  .left .items, .right .items { flex-direction: column; }

  button { position: relative; display: flex; flex: none; outline: none; }
  .item { width: calc(var(--size) * var(--s) + var(--gap)); height: calc(var(--size) * var(--s) + var(--in-edge)); padding-bottom: var(--in-edge); justify-content: center; }
  .left .item, .right .item { height: calc(var(--size) * var(--s) + var(--gap)); width: calc(var(--size) * var(--s) + var(--in-edge)); padding: 0; align-items: center; }
  .left .item { padding-left: var(--in-edge); }
  .right .item { padding-right: var(--in-edge); }
  /* Fare ekranın kenarına dayanınca da simge tutulur. */
  .item::after, .part::after { content: ''; position: absolute; inset: 0 0 -40px; }
  .left .item::after, .left .part::after { inset: 0 0 0 -40px; }
  .right .item::after, .right .part::after { inset: 0 -40px 0 0; }
  .icon { position: relative; width: calc(var(--size) * var(--s)); height: calc(var(--size) * var(--s)); flex: none; display: grid; place-items: center; }
  .icon img { width: 100%; height: 100%; }
  .icon i { width: 76%; height: 76%; border-radius: 24%; background: var(--hover); }
  .item:active .icon { opacity: 0.65; }
  .lifted { visibility: hidden; }
  .bar:not(.still) .item { animation: appear 180ms; }
  @keyframes appear { from { opacity: 0; scale: 0.7; } }
  .icon b { position: absolute; top: 2%; right: 2%; min-width: 17px; height: 17px; padding: 0 4px; border-radius: 9px; background: var(--bad); color: var(--solid); font: 650 11px/17px var(--font); text-align: center; box-shadow: 0 0 0 2px var(--solid); }

  .marks { position: absolute; bottom: 4px; left: 0; right: 0; display: flex; justify-content: center; gap: 3px; }
  .marks span { width: 6px; height: 3px; border-radius: 2px; background: var(--faint); opacity: 0; transition: width var(--slow), height var(--slow), background var(--slow), opacity var(--slow); }
  .left .marks, .right .marks { inset: 0 auto 0 4px; flex-direction: column; align-items: center; }
  .right .marks { inset: 0 4px 0 auto; }
  .left .marks span, .right .marks span { width: 3px; height: 6px; }
  .open .marks span, .launching .marks span, .flash .marks span { opacity: 1; }
  .front .marks span { width: 18px; background: var(--accent); }
  .left .front .marks span, .right .front .marks span { width: 3px; height: 18px; }
  .flash .marks span { background: var(--warn); }
  .launching .marks span { animation: pulse 0.9s infinite alternate; }
  .bar:is(.mark-dot, .mark-dots) .marks span { width: 5px; height: 5px; border-radius: 3px; }
  .bar:is(.mark-dot, .mark-dots) .marks { bottom: 3px; }
  .bar.mark-dots .front .marks span + span { background: color-mix(in oklab, var(--accent) 55%, var(--faint)); }
  .bar:is(.mark-none, .mark-tile) .item:not(.flash) .marks { display: none; }
  .mark-tile .icon::before { content: ''; position: absolute; inset: -2px calc(1px - var(--gap) / 2); border-radius: max(6px, calc(var(--radius) - 8px)); transition: background var(--slow); z-index: -1; }
  .left.mark-tile .icon::before, .right.mark-tile .icon::before { inset: calc(1px - var(--gap) / 2) -2px; }
  .mark-tile .open .icon::before { background: var(--hover); }
  .mark-tile .front .icon::before { background: color-mix(in oklab, var(--accent) 26%, transparent); }
  .mark-tile .icon { z-index: 0; }

  .launching .icon { animation: jump 0.55s 3; }
  .flash .icon { animation: jump 0.55s 2; }
  @keyframes jump { 0%, 100% { translate: 0 0; animation-timing-function: cubic-bezier(0.2, 0.7, 0.4, 1); } 50% { translate: calc(var(--ox) * 30%) calc(var(--oy) * 30%); animation-timing-function: cubic-bezier(0.6, 0, 0.8, 0.3); } }
  @keyframes pulse { from { opacity: 0.25; } }

  .sep { position: relative; flex: none; align-self: center; width: 1px; height: 55%; margin: 0 8px 0 6px; background: color-mix(in oklab, var(--text) 18%, transparent); }
  .left .sep, .right .sep { width: 55%; height: 1px; margin: 6px 0 8px; }
  .parts { position: relative; align-self: stretch; display: flex; align-items: center; gap: 1px; }
  .left .parts, .right .parts { flex-direction: column; }
  .part { align-items: center; justify-content: center; min-width: 30px; height: 34px; padding: 0 6px; border-radius: 8px; transition: background var(--fast); }
  .part.on { background: var(--hover); }
  .start { align-self: center; width: 40px; height: 40px; margin-right: 4px; }
  .left .start, .right .start { margin: 0 0 4px; }
  .start svg { fill: var(--accent); }
  .dot { width: 9px; height: 9px; border-radius: 5px; background: var(--off); }
  .dot.good { background: var(--vpn); }
  .dot.good.dpi { background: var(--dpi); }
  .dot.warn { background: var(--warn); animation: pulse 0.9s infinite alternate; }
  .battery { display: flex; align-items: center; gap: 4px; }
  .left .battery, .right .battery { flex-direction: column; gap: 0; }
  .left .part.battery, .right .part.battery { height: 44px; }
  .battery small { font-size: 12.5px; font-weight: 560; }
  .low { color: var(--bad); }
  .clock { display: flex; flex-direction: column; align-items: center; font-size: 14px; font-weight: 600; line-height: 1.2; white-space: nowrap; }
  .clock small { font-size: 11.5px; font-weight: 480; color: var(--muted); }

  .name { position: absolute; z-index: 3; bottom: calc(100% + 10px); left: 50%; translate: -50% 0; max-width: 260px; overflow: hidden; text-overflow: ellipsis; padding: 4px 10px; border-radius: var(--r-s); background: var(--float); border: 1px solid var(--line); font: 520 13px/18px var(--font); white-space: nowrap; pointer-events: none; animation: show 90ms; }
  .part .name { bottom: calc(100% + (var(--thick) - 34px) / 2 + 10px); }
  .left .name { inset: 50% auto auto calc(100% + 10px); translate: 0 -50%; }
  .right .name { inset: 50% calc(100% + 10px) auto auto; translate: 0 -50%; }
  @keyframes show { from { opacity: 0; } }
  .still .item, .still .part { pointer-events: none; }
  @media (prefers-reduced-motion: reduce) { .item, .icon, .marks span, .dot, .name { animation: none !important; } }
</style>
