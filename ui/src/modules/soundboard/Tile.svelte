<script lang="ts">
  import { Pencil, Repeat } from '@lucide/svelte'
  import { t } from '$lib/app.svelte'
  import { pretty } from '$lib/keys'
  import { clock, length, type Sound } from './types'
  interface Props { sound: Sound; progress: number | null; error?: string; open: boolean; dragged: boolean; target: boolean; onpointerdown: (e: PointerEvent) => void; onplay: () => void; onedit: () => void }
  let { sound: x, progress, error, open, dragged, target, onpointerdown, onplay, onedit }: Props = $props()
</script>

<div class={['tile', { playing: progress !== null, open, dragged, target }]} data-sound={x.id}>
  <button class="play" {onpointerdown} onclick={onplay}>
    <span class="name">{x.name}</span>
    <span class="foot">
      {#if x.key}<kbd class={{ bad: error }} title={error}>{pretty(x.key).join(' ')}</kbd>{/if}
      <span class="num">{#if x.looped}<Repeat size={12} />{/if}{clock(length(x))}</span>
    </span>
    {#if progress !== null}<i style:transform="scaleX({progress})"></i>{/if}
  </button>
  <button class="edit" aria-label={t(`Edit ${x.name}`, `${x.name}: düzenle`)} title={t('Edit', 'Düzenle')} aria-expanded={open} onclick={onedit}><Pencil size={14} /></button>
</div>

<style>
  .tile { position: relative; border-radius: var(--r-s); background: var(--surface); border: 1px solid var(--line); transition: background var(--fast), border-color var(--fast); }
  .tile:hover { background: var(--raised); }
  .playing, .open { border-color: var(--accent); }
  .dragged { opacity: 0.35; }
  .target::before { content: ''; position: absolute; inset: 0 auto 0 -7px; width: 3px; border-radius: 2px; background: var(--accent); }
  .play { position: relative; width: 100%; height: 84px; padding: 11px 12px 12px; display: flex; flex-direction: column; justify-content: space-between; border-radius: inherit; overflow: hidden; touch-action: none; }
  .play:active { background: var(--hover); }
  .name { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; font-weight: 520; line-height: 1.3; padding-right: 14px; }
  .foot { display: flex; align-items: center; justify-content: space-between; gap: 8px; font-size: 0.8rem; color: var(--muted); }
  .num { display: flex; align-items: center; gap: 4px; margin-left: auto; }
  kbd { font: 500 0.76rem var(--font); padding: 1px 6px; border-radius: 5px; border: 1px solid var(--line); background: var(--raised); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  kbd.bad { border-color: var(--bad); color: var(--bad); }
  i { position: absolute; inset: auto 0 0; height: 4px; background: var(--accent); transform-origin: left; }
  .edit { position: absolute; top: 5px; right: 5px; width: 26px; height: 26px; display: grid; place-items: center; border-radius: 7px; color: var(--muted); opacity: 0; transition: opacity var(--fast); }
  .tile:hover .edit, .edit:focus-visible, .open .edit { opacity: 1; }
  .edit:hover { background: var(--hover); color: var(--text); }
</style>
