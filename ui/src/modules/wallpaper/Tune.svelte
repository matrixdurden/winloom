<!-- Seçili duvar kâğıdının canlı önizlemesi ve ayarları. -->
<script lang="ts">
  import { FolderOpen, RotateCcw, SkipForward } from '@lucide/svelte'
  import { call, command, run, t } from '$lib/app.svelte'
  import { Button, Empty, Note, Row, Section, Select, Slider, Toggle } from '$kit'
  import Layer from './Layer.svelte'
  import Params from './Params.svelte'
  import Widgets from './Widgets.svelte'
  import { demoFeed } from './feed'
  import { filled, parse, type Param, type Value, type Values } from './format'
  import { builtin, codeOf, videoCode, type WallpaperState } from './list'

  let { s, id, edit }: { s: WallpaperState; id: string; edit: (id: string | null, code: string) => void } = $props()

  const media = $derived(s.media.find((m) => m.id === id))
  const slides = $derived(id === 'photos' || media?.video === false)
  let code = $state('')
  let params = $state.raw<Param[]>([])
  let error = $state('')
  $effect(() => {
    const want = id
    const at = s.own.find((x) => x.id === id)?.at
    void at
    error = ''
    const text = media?.video ? videoCode : slides ? codeOf('photos') : codeOf(id)
    Promise.resolve(text ?? (id ? call<string>('wallpaper', 'shader', { id }) : ''))
      .then((c) => {
        if (want !== id) return
        code = c
        params = c ? parse(c).params : []
      })
      .catch((e) => (params = [], (error = String(e.message ?? e))))
  })

  // Sürüklerken yerelde; kaydetmek seyrek.
  let draft = $state<{ id: string; v: Values } | null>(null)
  const values = $derived({ ...s.values[id], ...(draft?.id === id ? draft.v : {}) })
  let timer: ReturnType<typeof setTimeout> | undefined
  function set(key: string, v: Value) {
    draft = { id, v: { ...(draft?.id === id ? draft.v : {}), [key]: v } }
    clearTimeout(timer)
    timer = setTimeout(async () => {
      await run('wallpaper', 'values', { id, values: $state.snapshot(values) })
      draft = null
    }, 120)
  }
  const reset = () => ((draft = null), run('wallpaper', 'values', { id, values: {} }))

  let box = $state<HTMLElement>()
  let at = $state<[number, number] | null>(null)
  let down = $state(false)
  const feed = demoFeed(() => ({ mouse: at, down }))
  const move = (e: PointerEvent) => {
    const r = box!.getBoundingClientRect()
    at = [e.clientX - r.left, e.clientY - r.top]
  }
  let grid = $state<number[]>([])
  const big = $derived(s.screens.find((x) => x.primary) ?? s.screens[0])
  const photos = (patch: Partial<WallpaperState['photos']>) => run('wallpaper', 'config', { photos: { ...$state.snapshot(s.photos), ...patch } })
  const holds = () => [[10, t('10 seconds', '10 saniye')], [30, t('30 seconds', '30 saniye')], [60, t('1 minute', '1 dakika')], [300, t('5 minutes', '5 dakika')], [900, t('15 minutes', '15 dakika')], [1800, t('30 minutes', '30 dakika')], [3600, t('1 hour', '1 saat')], [21600, t('6 hours', '6 saat')], [86400, t('1 day', '1 gün')]].map(([value, name]) => ({ value: value as number, name: name as string }))
</script>

{#if !id}
  <Section><Empty>{t('Windows shows its own wallpaper here. Pick another one in the gallery.', 'Burada Windows’un kendi duvar kâğıdı görünüyor. Galeriden başka birini seç.')}</Empty></Section>
{:else}
  <div class="preview" bind:this={box} role="presentation" onpointermove={move} onpointerdown={() => (down = true)} onpointerup={() => (down = false)} onpointerleave={() => ((at = null), (down = false))} style:--a={big ? big.w / big.h : 1.6}>
    {#key id}<Layer {id} {s} {values} fps={30} scale={0.9} inputs={feed} onlight={(g) => (grid = g)} onfail={(e) => (error = e.message)} />{/key}
    <Widgets widgets={s.widgets} weather={s.weather} {grid} />
  </div>
  {#if error}<Note tone="bad">{error}</Note>{/if}

  {#if id === 'photos'}
    <Section title={t('Folder', 'Klasör')}>
      <Row title={s.photos.folder || t('No folder yet', 'Henüz klasör yok')} sub={s.photos.folder ? (s.show.count ? t(`${s.show.count} photos`, `${s.show.count} fotoğraf`) : t('No photo in it', 'İçinde fotoğraf yok')) : undefined}>
        {#if s.photos.folder}<Button kind="ghost" icon={FolderOpen} label={t('Open the folder', 'Klasörü aç')} onclick={() => command('open', { target: s.photos.folder })} />{/if}
        <Button kind={s.photos.folder ? 'normal' : 'primary'} onclick={() => run('wallpaper', 'folder')}>{t('Choose folder', 'Klasör seç')}</Button>
      </Row>
      <Row title={t('Folders inside it too', 'İçindeki klasörler de')}><Toggle label={t('Folders inside it too', 'İçindeki klasörler de')} on={s.photos.deep} onchange={(deep) => photos({ deep })} /></Row>
      <Row title={t('New photo every', 'Yeni fotoğraf')}>
        <Button kind="ghost" icon={SkipForward} label={t('Next photo', 'Sonraki fotoğraf')} disabled={!s.show.next} onclick={() => run('wallpaper', 'photo_next')} />
        <Select label={t('New photo every', 'Yeni fotoğraf')} options={holds()} value={s.photos.hold} onchange={(hold) => photos({ hold })} />
      </Row>
      <Row title={t('Mixed order', 'Karışık sırayla')}><Toggle label={t('Mixed order', 'Karışık sırayla')} on={s.photos.shuffle} onchange={(shuffle) => photos({ shuffle })} /></Row>
      <Row title={t('Transition length', 'Geçiş süresi')}><Slider label={t('Transition length', 'Geçiş süresi')} min={0.2} max={6} step={0.1} value={s.photos.fade} text={t(`${s.photos.fade.toFixed(1)} s`, `${s.photos.fade.toFixed(1)} sn`)} oninput={(fade) => photos({ fade })} /></Row>
    </Section>
  {/if}

  {#if params.length}
    <Section title={t('Look', 'Görünüş')}>
      {#snippet end()}
        {#if !media && !slides}<Button onclick={() => (builtin.includes(id) ? edit(null, code) : edit(id, code))}>{builtin.includes(id) ? t('Make my own copy', 'Kendime kopyala') : t('Edit the code', 'Kodu düzenle')}</Button>{/if}
        <Button icon={RotateCcw} disabled={!Object.keys(s.values[id] ?? {}).length} onclick={reset}>{t('Back to default', 'Varsayılana dön')}</Button>
      {/snippet}
      <Params params={media && slides ? params.filter((p) => p.id !== 'change') : params} values={filled(params, values)} onset={set} />
    </Section>
  {/if}
{/if}

<style>
  .preview { position: relative; width: min(100%, calc(52vh * var(--a))); aspect-ratio: var(--a); margin-inline: auto; border-radius: var(--r); overflow: hidden; background: #000; }
</style>
