<!-- Işığın kendi içinde çalan hazır efektleri. -->
<script lang="ts">
  import { Star } from '@lucide/svelte'
  import { call, run, t } from '$lib/app.svelte'
  import { Button, Empty, Field, Row, Section, Slider, Toggle } from '$kit'
  import type { Effect, LightsState, Look } from './types'
  let { s, look, set }: { s: LightsState; look: Look; set: (p: Partial<Look>) => void } = $props()

  let all = $state<Effect[]>([])
  call<Effect[]>('lights', 'effects').then((v) => (all = v))
  let q = $state('')
  const flat = (x: string) => x.toLocaleLowerCase('tr')
  const list = $derived(all.filter((e) => flat(t(e.name.en, e.name.tr)).includes(flat(q.trim()))).sort((a, b) => Number(s.stars.includes(b.id)) - Number(s.stars.includes(a.id))))
  const now = $derived(s.mode === 'plain' && look.on ? look.effect : 0)
  const playing = $derived(all.find((e) => e.id === now))
  const star = (id: number) => run('lights', 'config', { stars: s.stars.includes(id) ? s.stars.filter((x) => x !== id) : [...s.stars, id] })
</script>

<Section>
  <Row title={playing ? t(playing.name.en, playing.name.tr) : t('No effect is playing', 'Çalan efekt yok')} sub={playing ? t('The light plays it by itself', 'Işık bunu kendi başına çalar') : t('Pick one below', 'Aşağıdan birini seç')}>
    {#if playing}<Button onclick={() => set({ effect: 0 })}>{t('Back to plain colour', 'Düz renge dön')}</Button>{/if}
  </Row>
  <Row title={t('Speed', 'Hız')}><Slider label={t('Speed', 'Hız')} value={look.speed} disabled={!now} text={`${Math.round(look.speed * 100)}%`} oninput={(speed) => set({ speed })} /></Row>
  <Row title={t('Reverse direction', 'Ters yönde aksın')}><Toggle label={t('Reverse direction', 'Ters yönde aksın')} on={look.reverse} disabled={!now} onchange={(reverse) => set({ reverse })} /></Row>
</Section>

<Section title={t('All effects', 'Bütün efektler')} plain>
  {#snippet end()}<Field type="search" label={t('Search effects', 'Efekt ara')} placeholder={t('Search: wave, red…', 'Ara: dalga, kırmızı…')} bind:value={q} />{/snippet}
  {#if all.length && !list.length}<Empty>{t('No effect has that name.', 'Bu adda efekt yok.')}</Empty>{/if}
  <div class="grid">
    {#each list as e (e.id)}
      <div class={{ now: e.id === now }}>
        <button class="name" onclick={() => set({ effect: e.id, on: true })}>{t(e.name.en, e.name.tr)}</button>
        <button class={['star', { kept: s.stars.includes(e.id) }]} aria-pressed={s.stars.includes(e.id)} aria-label={t('Keep at the top', 'En üstte tut')} title={t('Keep at the top', 'En üstte tut')} onclick={() => star(e.id)}><Star size={15} fill={s.stars.includes(e.id) ? 'currentColor' : 'none'} /></button>
      </div>
    {/each}
  </div>
</Section>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 8px; }
  .grid div { display: flex; min-width: 0; border-radius: var(--r-s); background: var(--surface); border: 1px solid var(--line); }
  .grid div:hover { border-color: var(--faint); }
  .grid div.now { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
  .name { flex: 1; min-width: 0; padding: 10px 0 10px 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .star { width: 38px; display: grid; place-items: center; color: var(--faint); }
  .star:hover, .star.kept { color: var(--accent); }
</style>
