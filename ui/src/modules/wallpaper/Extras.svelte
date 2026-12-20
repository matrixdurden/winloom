<!-- Duvar kâğıdının üstündeki parçacıklar: sürükleyerek yerleştirilir. -->
<script lang="ts">
  import { Plus, Trash2 } from '@lucide/svelte'
  import { run, t } from '$lib/app.svelte'
  import { Button, Color, Empty, Field, Row, Section, Seg, Select, Slider, Toggle } from '$kit'
  import Layer from './Layer.svelte'
  import Widgets from './Widgets.svelte'
  import { demoFeed } from './feed'
  import type { WallpaperState, Widget } from './list'
  let { s, id }: { s: WallpaperState; id: string } = $props()

  const kinds = (): { kind: Widget['kind']; name: string; x: number; y: number; size: number }[] => [
    { kind: 'clock', name: t('Clock', 'Saat'), x: 0.5, y: 0.38, size: 1.2 },
    { kind: 'analog', name: t('Clock with hands', 'Kollu saat'), x: 0.5, y: 0.4, size: 1.2 },
    { kind: 'date', name: t('Date', 'Tarih'), x: 0.5, y: 0.52, size: 1 },
    { kind: 'calendar', name: t('Calendar', 'Takvim'), x: 0.86, y: 0.7, size: 0.8 },
    { kind: 'weather', name: t('Weather', 'Hava'), x: 0.88, y: 0.12, size: 0.9 },
    { kind: 'text', name: t('Text', 'Yazı'), x: 0.5, y: 0.62, size: 1 },
    { kind: 'countdown', name: t('Countdown', 'Geri sayım'), x: 0.14, y: 0.14, size: 0.8 },
  ]
  const nameOf = (w: Widget) => kinds().find((k) => k.kind === w.kind)!.name

  // Sürüklerken liste yerelde tutulur.
  let draft = $state.raw<Widget[] | null>(null)
  const list = $derived(draft ?? s.widgets)
  let chosen = $state<number | null>(null)
  const w = $derived(list.find((x) => x.id === chosen))
  let timer: ReturnType<typeof setTimeout> | undefined
  function save(next: Widget[]) {
    draft = next
    clearTimeout(timer)
    timer = setTimeout(async () => {
      await run('wallpaper', 'config', { widgets: next })
      if (draft === next) draft = null
    }, 150)
  }
  const set = (patch: Partial<Widget>, which = chosen) => save(list.map((x) => (x.id === which ? { ...x, ...patch } : x)))
  function add(k: ReturnType<typeof kinds>[0]) {
    const n = Math.max(0, ...list.map((x) => x.id)) + 1
    const soon = new Date(Date.now() + 30 * 864e5).toISOString().slice(0, 10)
    save([...list, { id: n, kind: k.kind, x: k.x, y: k.y, size: k.size, style: 'plain', font: 'modern', color: '', seconds: false, twelve: false, text: '', turn: 'off', until: soon }])
    chosen = n
  }
  function remove() {
    save(list.filter((x) => x.id !== chosen))
    chosen = null
  }
  let grid = $state<number[]>([])
  const feed = demoFeed()
  const big = $derived(s.screens.find((x) => x.primary) ?? s.screens[0])
</script>

<div class="preview" style:--a={big ? big.w / big.h : 1.6}>
  {#if id}{#key id}<Layer {id} {s} values={s.values[id]} fps={30} scale={0.9} inputs={feed} onlight={(g) => (grid = g)} />{/key}{/if}
  <Widgets widgets={list} weather={s.weather} {grid} {chosen} onchoose={(n) => (chosen = n)} onmove={(n, x, y) => set({ x, y }, n)} />
</div>

<Section title={t('Add', 'Ekle')} plain>
  <div class="add">{#each kinds() as k (k.kind)}<Button icon={Plus} disabled={list.length >= 12} onclick={() => add(k)}>{k.name}</Button>{/each}</div>
</Section>

{#if w}
  <Section title={nameOf(w)}>
    {#snippet end()}<Button kind="danger" icon={Trash2} onclick={remove}>{t('Remove', 'Kaldır')}</Button>{/snippet}
    {#if w.kind === 'text'}
      <Row title={t('Text', 'Yazı')} sub={t('Each line can be a separate text', 'Her satır ayrı bir yazı olabilir')}>
        {#snippet below()}<textarea rows="3" aria-label={t('Text', 'Yazı')} placeholder={t('Keep going.', 'Devam et.')} value={w.text} oninput={(e) => set({ text: e.currentTarget.value })}></textarea>{/snippet}
      </Row>
      <Row title={t('Show the lines', 'Satırları göster')}>
        <Select label={t('Show the lines', 'Satırları göster')} value={w.turn} options={[{ value: 'off' as const, name: t('All together', 'Hepsi birlikte') }, { value: 'ten', name: t('In turn, every 10 minutes', 'Sırayla, 10 dakikada bir') }, { value: 'hour', name: t('In turn, every hour', 'Sırayla, saatte bir') }, { value: 'day', name: t('In turn, every day', 'Sırayla, günde bir') }]} onchange={(turn) => set({ turn })} />
      </Row>
    {:else if w.kind === 'countdown'}
      <Row title={t('What', 'Ne')}><Field label={t('What', 'Ne')} placeholder={t('Holiday', 'Tatil')} value={w.text} oninput={(text) => set({ text })} /></Row>
      <Row title={t('When', 'Ne zaman')}><Field type="date" label={t('When', 'Ne zaman')} value={w.until} onchange={(until) => set({ until })} /></Row>
    {/if}
    {#if w.kind === 'clock'}<Row title={t('12-hour clock', '12 saatlik')}><Toggle label={t('12-hour clock', '12 saatlik')} on={w.twelve} onchange={(twelve) => set({ twelve })} /></Row>{/if}
    {#if w.kind === 'clock' || w.kind === 'analog'}<Row title={t('Seconds', 'Saniye')}><Toggle label={t('Seconds', 'Saniye')} on={w.seconds} onchange={(seconds) => set({ seconds })} /></Row>{/if}
    <Row title={t('Size', 'Boyut')}><Slider label={t('Size', 'Boyut')} min={0.4} max={3} step={0.05} value={w.size} text={`${Math.round(w.size * 100)}%`} oninput={(size) => set({ size })} /></Row>
    <Row title={t('Ground', 'Zemin')}>
      <Seg label={t('Ground', 'Zemin')} value={w.style} options={[{ value: 'plain' as const, name: t('None', 'Yok') }, { value: 'glass', name: t('Glass', 'Cam') }, { value: 'card', name: t('Card', 'Kart') }]} onchange={(style) => set({ style })} />
    </Row>
    {#if w.kind !== 'analog'}
      <Row title={t('Typeface', 'Yazı tipi')}>
        <Seg label={t('Typeface', 'Yazı tipi')} value={w.font} options={[{ value: 'modern' as const, name: 'Segoe' }, { value: 'wide', name: 'Bahnschrift' }, { value: 'serif', name: 'Georgia' }, { value: 'mono', name: t('Mono', 'Daktilo') }]} onchange={(font) => set({ font })} />
      </Row>
    {/if}
    <Row title={t('Colour', 'Renk')} sub={w.color ? undefined : t('Light or dark by what is behind it', 'Arkasındakine göre açık ya da koyu')}>
      <Seg label={t('Colour', 'Renk')} value={!w.color} options={[{ value: true, name: t('By itself', 'Kendiliğinden') }, { value: false, name: t('Mine', 'Ben seçeyim') }]} onchange={(auto) => set({ color: auto ? '' : '#ffffff' })} />
      {#if w.color}<Color label={t('Colour', 'Renk')} value={w.color} oninput={(color) => set({ color })} />{/if}
    </Row>
  </Section>
{:else}
  <Section><Empty>{list.length ? t('Click one above to change it; drag to move it.', 'Değiştirmek için yukarıdakilerden birine tıkla; taşımak için sürükle.') : t('Nothing on the wallpaper yet. Add a clock, then drag it where you want.', 'Duvar kâğıdının üstünde henüz bir şey yok. Bir saat ekle, sonra istediğin yere sürükle.')}</Empty></Section>
{/if}

<style>
  .preview { position: relative; width: min(100%, calc(52vh * var(--a))); aspect-ratio: var(--a); margin-inline: auto; border-radius: var(--r); overflow: hidden; background: var(--raised); }
  .add { display: flex; flex-wrap: wrap; gap: 8px; }
  textarea { width: 100%; resize: vertical; padding: 9px 12px; border-radius: var(--r-s); background: var(--raised); border: 1px solid var(--line); user-select: text; cursor: text; }
</style>
