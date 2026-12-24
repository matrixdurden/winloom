<!-- Ne zaman durur, ne kadar güç harcar. -->
<script lang="ts">
  import { Pause, Play } from '@lucide/svelte'
  import { call, run, t } from '$lib/app.svelte'
  import { Button, Field, Row, Section, Select, Slider, Toggle } from '$kit'
  import { needs } from './format'
  import { codeOf, type WallpaperState } from './list'
  let { s }: { s: WallpaperState } = $props()

  let speed = $state<Record<string, number>>({})
  $effect(() => {
    const look = () => call<Record<string, number>>('wallpaper', 'speed').then((v) => (speed = v)).catch(() => {})
    look()
    const timer = setInterval(look, 2000)
    return () => clearInterval(timer)
  })
  const why = (w: WallpaperState['windows'][0]) => {
    if (w.error) return t(`Could not draw: ${w.error}`, `Çizilemedi: ${w.error}`)
    if (w.trouble) return w.trouble
    if (!w.shown) return t('Getting ready…', 'Hazırlanıyor…')
    if (w.why === 'covered') return t('Resting: a window covers the desktop', 'Duruyor: bir pencere masaüstünü kaplıyor')
    if (w.why === 'battery') return t('Resting: on battery', 'Duruyor: pildesin')
    if (w.why === 'paused') return t('Resting: you paused it', 'Duruyor: sen durdurdun')
    if (w.why) return t('Resting: the screen is off or locked', 'Duruyor: ekran kapalı ya da kilitli')
    return t(`Drawing, ${Math.round(speed[w.screen] ?? 0)} pictures a second`, `Çiziliyor, saniyede ${Math.round(speed[w.screen] ?? 0)} kare`)
  }
  const set = (patch: Partial<WallpaperState>) => run('wallpaper', 'config', patch)
  const place = $derived(s.plan === 'daynight' || s.widgets.some((w) => w.kind === 'weather') || Object.values(s.picks).some((id) => needs(codeOf(id) ?? '', s.values[id] ?? {}).weather))
</script>

<Section title={t('Now', 'Şu an')}>
  {#each s.windows as w, i (w.label)}
    <Row title={s.windows.length > 1 ? t(`Screen ${i + 1}`, `Ekran ${i + 1}`) : t('Desktop', 'Masaüstü')} sub={why(w)} bad={!!(w.error || w.trouble)} />
  {:else}
    <Row title={t('Desktop', 'Masaüstü')} sub={s.error ?? t('Windows’ own wallpaper is showing', 'Windows’un kendi duvar kâğıdı görünüyor')} bad={!!s.error} />
  {/each}
  <Row title={t('Pause', 'Durdur')} sub={t('The picture stays as it is; the clock keeps going', 'Görüntü olduğu gibi kalır, saat işlemeyi sürdürür')}>
    <Button icon={s.paused ? Play : Pause} onclick={() => run('wallpaper', 'pause')}>{s.paused ? t('Continue', 'Sürdür') : t('Pause', 'Durdur')}</Button>
  </Row>
</Section>

<Section title={t('Rests by itself', 'Kendiliğinden durur')}>
  <Row title={t('When a window covers the screen', 'Bir pencere ekranı kaplayınca')} sub={t('Games, full-screen video, enlarged windows', 'Oyun, tam ekran video, büyütülmüş pencere')}><Toggle label={t('When a window covers the screen', 'Bir pencere ekranı kaplayınca')} on={s.covered} onchange={(covered) => set({ covered })} /></Row>
  <Row title={t('On battery', 'Pilde')}><Toggle label={t('On battery', 'Pilde')} on={s.battery} onchange={(battery) => set({ battery })} /></Row>
  <Row title={t('When the screen is locked or off', 'Ekran kilitliyken ya da kapalıyken')} sub={t('Always', 'Her zaman')} />
</Section>

<Section title={t('Power', 'Güç')} hint={t('Lower values heat the computer less. Slow wallpapers look the same at 30; sharpness is a share of the screen’s own resolution.', 'Düşük değerler bilgisayarı daha az ısıtır. Ağır akan duvar kâğıtları 30’da da aynı görünür; netlik, ekranın kendi çözünürlüğüne oranıdır.')}>
  <Row title={t('Pictures a second, at most', 'Saniyede en çok kare')}>
    <Select label={t('Pictures a second, at most', 'Saniyede en çok kare')} value={s.fps} options={[15, 24, 30, 60, 120].map((value) => ({ value, name: String(value) }))} onchange={(fps) => set({ fps })} />
  </Row>
  <Row title={t('Sharpness', 'Netlik')}>
    <Slider label={t('Sharpness', 'Netlik')} min={0.25} max={1} step={0.05} value={s.scale} text={`${Math.round(s.scale * 100)}%`} oninput={(scale) => set({ scale })} />
  </Row>
</Section>

{#if place}
  <Section title={t('Place', 'Yer')}>
    <Row title={t('For the weather and sunset', 'Hava ve gün batımı için')} sub={t('Left empty, it is found from your internet connection', 'Boş bırakırsan internet bağlantından bulunur')}>
      <Field label={t('Place', 'Yer')} placeholder="41.01, 28.97" value={s.place} onchange={(v) => set({ place: v.trim() })} />
    </Row>
  </Section>
{/if}
