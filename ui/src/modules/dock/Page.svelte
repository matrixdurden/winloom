<script lang="ts">
  import { ArrowDown, ArrowUp, PanelBottom, Plus, X } from '@lucide/svelte'
  import { run, t } from '$lib/app.svelte'
  import type { ModuleInfo } from '$lib/types'
  import { Button, Empty, Field, Page, Row, Section, Seg, Select, Slider, Toggle } from '$kit'
  import Screen from './Screen.svelte'
  import type { Config, DockState, Item } from './types'

  let { m }: { m: ModuleInfo } = $props()
  const s = $derived(m.state as DockState)
  const c = $derived(s.config)
  let tab = $state('look')

  const set = (patch: Partial<Config>) => run('dock', 'config', patch)
  const marks = () => [
    { value: 'line' as const, name: t('Line', 'Çizgi') },
    { value: 'dot' as const, name: t('Dot', 'Nokta') },
    { value: 'dots' as const, name: t('One dot per window', 'Pencere başına nokta') },
    { value: 'tile' as const, name: t('Tile behind the icon', 'Simgenin arkasında zemin') },
    { value: 'none' as const, name: t('None', 'Yok') },
  ]

  // --- Uygulamalar ---
  const pins = $derived(s.items.filter((i) => i.pinned))
  const move = (i: number, by: number) => {
    const v = pins.map((p) => p.target!)
    v.splice(i + by, 0, ...v.splice(i, 1))
    run('dock', 'order', { pins: v })
  }
  let query = $state('')
  let apps = $state.raw<{ name: string; target: string }[]>([])
  $effect(() => {
    if (tab === 'apps') run<typeof apps>('dock', 'installed').then((v) => (apps = v ?? []))
  })
  const low = (x: string) => x.toLocaleLowerCase('tr')
  /** Yazılan bir yol da sabitlenebilir (klasör, dosya). */
  const isPath = $derived(/^"?([a-z]:\\|\\\\|shell:)/i.test(query.trim()))
  const found = $derived(query.trim() && !isPath ? apps.filter((a) => low(a.name).includes(low(query.trim())) && !pins.some((p) => p.target === a.target)).slice(0, 8) : [])
  async function pin(target: string) {
    if ((await run('dock', 'pin', { target })) !== undefined) query = ''
  }
  const kind = (i: Item) => (i.folder ? t('Folder: opens as a stack', 'Klasör: yığın olarak açılır') : undefined)

  const parts: { id: 'start' | 'tray' | 'vpn' | 'net' | 'volume' | 'battery' | 'clock' | 'date'; name: () => string; sub?: () => string }[] = [
    { id: 'start', name: () => t('Start button', 'Başlat düğmesi') },
    { id: 'tray', name: () => t('Hidden icons', 'Gizli simgeler'), sub: () => t('Opens Windows’ own hidden icons next to the dock', 'Windows’un kendi gizli simgelerini dock’un yanında açar') },
    { id: 'vpn', name: () => t('VPN dot', 'VPN noktası'), sub: () => t('Shows while the VPN module is on; a click opens its page', 'VPN modülü açıkken görünür; tıklayınca sayfası açılır') },
    { id: 'net', name: () => t('Network', 'Ağ') },
    { id: 'volume', name: () => t('Volume', 'Ses'), sub: () => t('The wheel changes it, the middle button mutes', 'Tekerlek değiştirir, orta tuş susturur') },
    { id: 'battery', name: () => t('Battery', 'Pil') },
    { id: 'clock', name: () => t('Clock', 'Saat'), sub: () => t('A click opens notifications and the calendar', 'Tıklayınca bildirimler ve takvim açılır') },
    { id: 'date', name: () => t('Date under the clock', 'Saatin altında tarih') },
  ]
</script>

{#snippet toggle(key: keyof Config, title: string, sub?: string, disabled = false)}
  <Row {title} {sub}><Toggle label={title} on={!!c[key]} {disabled} onchange={(on) => set({ [key]: on })} /></Row>
{/snippet}

<!-- Kaydırıcı başlığın altında, satır boyunca: dar pencerede başlığı sıkıştırmasın. -->
{#snippet slider(title: string, sub: string | undefined, value: number, min: number, max: number, step: number, text: string, oninput: (v: number) => void)}
  <Row {title} {sub}>
    {#snippet below()}<Slider label={title} {min} {max} {step} {value} {text} wide {oninput} />{/snippet}
  </Row>
{/snippet}

{#snippet slide(key: 'size' | 'gap' | 'margin' | 'radius', title: string, min: number, max: number, step = 1)}
  {@render slider(title, undefined, c[key], min, max, step, `${c[key]} px`, (v) => set({ [key]: v }))}
{/snippet}

<Page
  icon={PanelBottom}
  name="Dock"
  bind:tab
  tabs={[{ id: 'look', name: t('Look', 'Görünüm') }, { id: 'behavior', name: t('Behavior', 'Davranış') }, { id: 'apps', name: t('Apps', 'Uygulamalar') }, { id: 'status', name: t('Status', 'Durum') }]}
>
  {#if tab !== 'behavior' && tab !== 'apps'}<Screen {s} />{/if}

  {#if tab === 'look'}
    <Section title={t('Place', 'Yer')}>
      <Row title={t('Edge of the screen', 'Ekranın kenarı')}>
        <Seg label={t('Edge of the screen', 'Ekranın kenarı')} value={c.edge} options={[{ value: 'left', name: t('Left', 'Sol') }, { value: 'bottom', name: t('Bottom', 'Alt') }, { value: 'right', name: t('Right', 'Sağ') }]} onchange={(edge) => set({ edge })} />
      </Row>
      {@render slide('margin', t('Distance to the edge', 'Kenara uzaklık'), 0, 24)}
      {#if s.screens > 1 || c.all_screens}
        {@render toggle('all_screens', t('A dock on every screen', 'Her ekranda dock'))}
        {#if c.all_screens}{@render toggle('own_windows', t('Each dock shows only its own screen’s windows', 'Her dock yalnızca kendi ekranının pencerelerini gösterir'))}{/if}
      {/if}
    </Section>

    <Section title={t('Icons', 'Simgeler')}>
      {@render slide('size', t('Size', 'Boyut'), 28, 80, 2)}
      {@render slide('gap', t('Space between icons', 'Simgelerin arası'), 0, 20)}
      {@render slider(t('Magnifier', 'Büyüteç'), t('Icons near the pointer grow', 'İmlecin yanındaki simgeler büyür'), c.zoom, 1, 2, 0.05, c.zoom > 1 ? `${c.zoom.toFixed(2).replace(/0$/, '')}×` : t('Off', 'Kapalı'), (zoom) => set({ zoom }))}
      <Row title={t('Open app mark', 'Açık uygulama göstergesi')}><Select label={t('Open app mark', 'Açık uygulama göstergesi')} options={marks()} value={c.indicator} onchange={(indicator) => set({ indicator })} /></Row>
      {@render toggle('labels', t('Show names on hover', 'Üstüne gelince adını göster'))}
    </Section>

    <Section title={t('Background', 'Zemin')}>
      {@render slider(t('Opacity', 'Opaklık'), undefined, c.opacity, 0.3, 1, 0.01, t(`${Math.round(c.opacity * 100)}%`, `%${Math.round(c.opacity * 100)}`), (opacity) => set({ opacity }))}
      {@render slide('radius', t('Corners', 'Köşeler'), 0, 40)}
    </Section>
  {:else if tab === 'behavior'}
    <Section title={t('On the screen', 'Ekranda')}>
      <Row title={t('The dock', 'Dock')} sub={{ never: t('Keeps its own space; windows stop beside it', 'Kendine yer ayırır; pencereler yanında durur'), dodge: t('Steps aside when a window covers it', 'Bir pencere üstüne gelince çekilir'), always: t('Comes when the pointer touches the edge', 'İmleç kenara değince gelir') }[c.hide]}>
        <Seg label={t('The dock', 'Dock')} value={c.hide} options={[{ value: 'never', name: t('Always visible', 'Hep görünür') }, { value: 'dodge', name: t('Makes room', 'Yer açar') }, { value: 'always', name: t('Always hidden', 'Hep gizli') }]} onchange={(hide) => set({ hide })} />
      </Row>
      {@render toggle('replace', t('Hide the Windows taskbar', 'Windows görev çubuğunu sakla'), t('It comes back when the dock or winloom closes, even if winloom crashes', 'Dock ya da winloom kapanınca, winloom çökse bile geri gelir'))}
    </Section>

    <Section title={t('Clicks', 'Tıklama')}>
      <Row title={t('Middle button', 'Orta tuş')}>
        <Seg label={t('Middle button', 'Orta tuş')} value={c.middle} options={[{ value: 'new', name: t('Opens a new window', 'Yeni pencere açar') }, { value: 'close', name: t('Closes the app’s windows', 'Pencereleri kapatır') }]} onchange={(middle) => set({ middle })} />
      </Row>
      {@render toggle('wheel', t('Switch an app’s windows with the wheel', 'Tekerlekle uygulamanın pencereleri arasında geç'))}
      {@render toggle('previews', t('Window previews', 'Pencere önizlemeleri'), t('Rest on an open app to see its windows', 'Açık bir uygulamanın üstünde durunca pencereleri görünür'))}
      {@render toggle('locked', t('Lock icons', 'Simgeleri kilitle'), t('When unlocked, hold an icon for a moment to move it; drop it away from the dock to remove it', 'Kilitli değilken simgeyi bir an basılı tutup taşırsın; dock’tan uzağa bırakırsan çıkar'))}
      <Row title={t('Files in a folder stack', 'Klasör yığınında sıra')}>
        <Seg label={t('Files in a folder stack', 'Klasör yığınında sıra')} value={c.stack_sort} options={[{ value: 'date', name: t('Newest first', 'Önce yeniler') }, { value: 'name', name: t('By name', 'Ada göre') }]} onchange={(stack_sort) => set({ stack_sort })} />
      </Row>
    </Section>

    <Section title={t('Keyboard and corners', 'Klavye ve köşeler')}>
      {@render toggle('digits', t('Win+1 … Win+9 open the apps in the dock’s order', 'Win+1 … Win+9 dock’taki sırayla uygulamaları açar'))}
      {@render toggle('corner_tl', t('Top-left corner: all windows', 'Sol üst köşe: bütün pencereler'), t('Push the pointer into the corner (Win+Tab)', 'İmleci köşeye it (Win+Tab)'))}
      {@render toggle('corner_br', t('Bottom-right corner: desktop', 'Sağ alt köşe: masaüstü'), t('Push again to come back (Win+D)', 'Yeniden itince geri döner (Win+D)'))}
    </Section>

    <Section title={t('Windows', 'Windows')}>
      {@render toggle('badges', t('Count notifications on the icons', 'Bildirimleri simgede say'), t('Only which app sent it is read, never the content', 'Yalnızca gönderen uygulama okunur, içeriğine bakılmaz'))}
      {@render toggle('verb', t('“Pin to dock” in the right-click menu of files', 'Dosyaların sağ tık menüsünde “Dock’a sabitle”'), t('Windows 11 shows it under “Show more options”', 'Windows 11’de “Daha fazla seçenek göster”in altında'))}
    </Section>
  {:else if tab === 'apps'}
    <Section title={t('Add', 'Ekle')}>
      <Row title={t('App or folder', 'Uygulama ya da klasör')} sub={t('An app’s name, or the path of a folder or file. You can also drop files on the dock.', 'Uygulamanın adı ya da bir klasörün, dosyanın yolu. Dosyaları dock’un üstüne de bırakabilirsin.')}>
        <Field label={t('App or folder', 'Uygulama ya da klasör')} type="search" placeholder={t('Search…', 'Ara…')} bind:value={query} onenter={() => (isPath ? pin(query.trim().replaceAll('"', '')) : found[0] && pin(found[0].target))} />
        {#if isPath}<Button kind="primary" onclick={() => pin(query.trim().replaceAll('"', ''))}>{t('Pin', 'Sabitle')}</Button>{/if}
      </Row>
      {#each found as a (a.target)}
        <Row title={a.name}><Button icon={Plus} label={t(`Pin ${a.name}`, `${a.name} uygulamasını sabitle`)} onclick={() => pin(a.target)} /></Row>
      {/each}
    </Section>

    <Section title={t('Pinned', 'Sabitlenenler')}>
      {#each pins as p, i (p.id)}
        <Row title={p.name} sub={kind(p)}>
          <Button kind="ghost" icon={ArrowUp} label={t('Move earlier', 'Öne al')} disabled={i === 0} onclick={() => move(i, -1)} />
          <Button kind="ghost" icon={ArrowDown} label={t('Move later', 'Arkaya al')} disabled={i === pins.length - 1} onclick={() => move(i, 1)} />
          <Button kind="ghost" icon={X} label={t('Remove from dock', 'Dock’tan kaldır')} onclick={() => run('dock', 'unpin', { id: p.id })} />
        </Row>
      {:else}
        <Empty>{t('Nothing is pinned. Search for an app above, or right-click an open app on the dock.', 'Sabitlenen bir şey yok. Yukarıdan uygulama ara ya da dock’taki açık bir uygulamaya sağ tıkla.')}</Empty>
      {/each}
    </Section>

    <Section title={t('Open apps', 'Açık uygulamalar')}>
      {@render toggle('running', t('Show open apps that are not pinned', 'Sabitlenmemiş açık uygulamaları göster'))}
    </Section>
  {:else}
    <Section title={t('What is shown', 'Görünenler')}>
      {#each parts as p (p.id)}
        {@render toggle(p.id, p.name(), p.sub?.(), (p.id === 'date' && !c.clock) || (p.id === 'tray' && !c.replace))}
      {/each}
    </Section>
  {/if}
</Page>
