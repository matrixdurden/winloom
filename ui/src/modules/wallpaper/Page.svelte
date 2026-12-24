<script lang="ts">
  import { TriangleAlert, Wallpaper } from '@lucide/svelte'
  import { run, t, toast } from '$lib/app.svelte'
  import { listen } from '$lib/bridge'
  import type { ModuleInfo } from '$lib/types'
  import { Note, Page, Row, Section, Select } from '$kit'
  import Behaviour from './Behaviour.svelte'
  import Extras from './Extras.svelte'
  import Gallery from './Gallery.svelte'
  import Studio from './Studio.svelte'
  import Tune from './Tune.svelte'
  import { builtin, builtinName, type Plan, type WallpaperState } from './list'

  let { m }: { m: ModuleInfo } = $props()
  const s = $derived(m.state as WallpaperState)
  let tab = $state('gallery')
  let draft = $state.raw<{ id: string | null; code: string } | null>(null)

  const days = () => t('Monday Tuesday Wednesday Thursday Friday Saturday Sunday', 'Pazartesi Salı Çarşamba Perşembe Cuma Cumartesi Pazar').split(' ')
  const slots = $derived.by((): { value: string; name: string }[] => {
    if (s.plan === 'screens') return s.screens.map((x, i) => ({ value: x.id, name: t(`Screen ${i + 1} · ${x.w}×${x.h}`, `Ekran ${i + 1} · ${x.w}×${x.h}`) }))
    if (s.plan === 'daynight') return [{ value: 'day', name: t('Day', 'Gündüz') }, { value: 'night', name: t('Night', 'Gece') }]
    if (s.plan === 'week') return days().map((name, i) => ({ value: String(i), name }))
    return [{ value: 'all', name: '' }]
  })
  /** Şu an masaüstünde geçerli olan yer. */
  const current = $derived.by(() => {
    const now = new Date()
    const minute = now.getHours() * 60 + now.getMinutes()
    const [rise, set] = s.sun ?? [420, 1140]
    return { one: 'all', screens: s.screens[0]?.id ?? '', daynight: minute >= rise && minute < set ? 'day' : 'night', week: String((now.getDay() + 6) % 7) }[s.plan]
  })
  let asked = $state('')
  const slot = $derived(slots.some((x) => x.value === asked) ? asked : current)
  const pick = (x: string) => s.picks[x] ?? s.picks.all ?? ''
  const id = $derived(pick(slot))
  const nameOf = (id: string) => (!id ? t('Windows’ own', 'Windows’un kendisi') : id === 'photos' ? t('Photos', 'Fotoğraflar') : builtin.includes(id) ? t(builtinName(id).en, builtinName(id).tr) : (s.own.find((x) => x.id === id)?.name ?? s.media.find((x) => x.id === id)?.name ?? ''))

  const choose = (x: string) => run('wallpaper', 'pick', { slot, id: x })
  const failed = $derived(s.windows.find((w) => w.error))

  // Pencereye bırakılan fotoğraf ve videolar.
  $effect(() => {
    const off = listen<{ paths: string[] }>('tauri://drag-drop', async ({ paths }) => {
      if (tab === 'studio') {
        const name = await run<string | null>('wallpaper', 'file_drop', { paths })
        if (name) toast(t(`${name} is ready; click a channel box and choose it`, `${name} hazır; bir kanal kutusuna tıklayıp seç`))
        return
      }
      const x = await run<string | null>('wallpaper', 'add_files', { paths })
      if (x) choose(x)
    })
    return () => void Promise.resolve(off).then((f) => f())
  })
</script>

<Page
  icon={Wallpaper}
  name={t('Wallpaper', 'Duvar kâğıdı')}
  bind:tab
  tabs={[
    { id: 'gallery', name: t('Gallery', 'Galeri') },
    { id: 'tune', name: t('Its settings', 'Ayarları') },
    { id: 'extras', name: t('Widgets', 'Parçacıklar') },
    { id: 'behaviour', name: t('Behaviour', 'Davranış') },
    { id: 'studio', name: 'Shader' },
  ]}
>
  {#if s.error || failed}<Note tone="bad" icon={TriangleAlert}>{s.error ?? t(`${nameOf(failed!.wallpaper)} could not be drawn: ${failed!.error}`, `${nameOf(failed!.wallpaper)} çizilemedi: ${failed!.error}`)}</Note>{/if}

  {#if tab === 'gallery' || tab === 'tune'}
    <Section>
      <Row title={t('Wallpaper', 'Duvar kâğıdı')} sub={s.plan === 'one' ? nameOf(id) : undefined}>
        <Select
          label={t('How it is chosen', 'Nasıl seçilsin')}
          value={s.plan}
          options={[{ value: 'one' as Plan, name: t('Always the same', 'Hep aynı') }, ...(s.screens.length > 1 || s.plan === 'screens' ? [{ value: 'screens' as Plan, name: t('By screen', 'Ekrana göre') }] : []), { value: 'daynight' as Plan, name: t('Day and night', 'Gündüz ve gece') }, { value: 'week' as Plan, name: t('By weekday', 'Güne göre') }]}
          onchange={(plan) => run('wallpaper', 'config', { plan })}
        />
      </Row>
      {#if s.plan !== 'one'}
        <div class="slots" role="radiogroup" aria-label={t('Which one to set', 'Hangisi ayarlansın')}>
          {#each slots as x (x.value)}
            <button role="radio" aria-checked={slot === x.value} onclick={() => (asked = x.value)}><span>{x.name}{#if x.value === current && s.plan !== 'screens'}<i title={t('Now', 'Şu an')}></i>{/if}</span><small>{nameOf(pick(x.value))}</small></button>
          {/each}
        </div>
      {/if}
    </Section>
  {/if}

  {#if tab === 'gallery'}
    <Gallery {s} chosen={id} {choose} write={() => (tab = 'studio')} />
  {:else if tab === 'tune'}
    <Tune {s} {id} edit={(x, code) => ((draft = { id: x, code }), (tab = 'studio'))} />
  {:else if tab === 'extras'}
    <Extras {s} {id} />
  {:else if tab === 'behaviour'}
    <Behaviour {s} />
  {:else}
    <Studio {s} open={draft} {choose} />
  {/if}
</Page>

<style>
  .slots { display: grid; grid-template-columns: repeat(auto-fit, minmax(120px, 1fr)); gap: 8px; padding: 12px 16px; }
  .slots button { display: flex; flex-direction: column; min-width: 0; padding: 8px 12px; border-radius: var(--r-s); background: var(--raised); border: 1px solid var(--line); }
  .slots button[aria-checked='true'] { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
  .slots span { display: flex; align-items: center; gap: 7px; font-weight: 540; }
  .slots i { width: 7px; height: 7px; border-radius: 50%; background: var(--good); }
  .slots small { color: var(--muted); font-size: 0.85rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
