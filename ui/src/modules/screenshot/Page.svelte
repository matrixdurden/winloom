<script lang="ts">
  import { Copy, FolderOpen, Scan } from '@lucide/svelte'
  import { command, run, t, toast } from '$lib/app.svelte'
  import type { ModuleInfo } from '$lib/types'
  import { Button, Empty, Page, Row, Section, Select, Shortcut, Toggle } from '$kit'

  interface State {
    config: { always_save: boolean; always_copy: boolean; cursor: boolean; notify: boolean; delay: number }
    folder: string
    again: boolean
    pins: number
  }
  let { m }: { m: ModuleInfo } = $props()
  const s = $derived(m.state as State)
  const set = (patch: Partial<State['config']>) => run('screenshot', 'config', patch)

  let recent = $state<{ path: string; name: string; url: string }[]>([])
  // Her çekimde durum yenilenir; liste de onunla.
  $effect(() => {
    void m.state
    run<typeof recent>('screenshot', 'recent').then((r) => (recent = r ?? []))
  })
  async function copy(path: string) {
    if ((await run('screenshot', 'copy_file', { path })) !== undefined) toast(t('Copied', 'Kopyalandı'))
  }
</script>

<Page icon={Scan} name={t('Screenshot', 'Ekran görüntüsü')}>
  <Section title={t('Take one', 'Çek')}>
    <Row title={t('Select an area', 'Alan seç')} sub={t('The screen freezes: click a window or drag an area, draw on it, then Ctrl+C copies and Ctrl+S saves', 'Ekran donar: pencereye tıkla ya da alan sürükle, üstüne çiz; Ctrl+C kopyalar, Ctrl+S kaydeder')}>
      <Shortcut module="screenshot" method="area" label={t('Select an area', 'Alan seç')} />
      <Button kind="primary" onclick={() => run('screenshot', 'area')}>{t('Select', 'Seç')}</Button>
    </Row>
    <Row title={t('This screen', 'Bu ekran')} sub={t('The whole screen the pointer is on, straight to the clipboard', 'İmlecin bulunduğu ekranın tamamı, doğrudan panoya')}>
      <Shortcut module="screenshot" method="screen" label={t('This screen', 'Bu ekran')} />
    </Row>
    <Row title={t('Same area again', 'Aynı alan')} sub={t('Takes the last area once more without asking', 'Son seçtiğin alanı sormadan yeniden çeker')}>
      <Shortcut module="screenshot" method="again" label={t('Same area again', 'Aynı alan')} />
    </Row>
    <Row title={t('Wait first', 'Önce bekle')} sub={t('Time to open a menu', 'Bir menü açmaya vakit kalsın')}>
      <Select label={t('Wait first', 'Önce bekle')} value={s.config.delay} onchange={(delay) => set({ delay })} options={[{ value: 0, name: t('No', 'Bekleme') }, ...[2, 3, 5, 10].map((n) => ({ value: n, name: t(`${n} seconds`, `${n} saniye`) }))]} />
    </Row>
    <Row title={t('Show the pointer', 'İmleç de görünsün')}><Toggle label={t('Show the pointer', 'İmleç de görünsün')} on={s.config.cursor} onchange={(cursor) => set({ cursor })} /></Row>
  </Section>

  <Section title={t('Saving', 'Kaydetme')}>
    <Row title={t('Folder', 'Klasör')} sub={s.folder}>
      <Button onclick={() => run('screenshot', 'folder')}>{t('Change', 'Değiştir')}</Button>
      <Button icon={FolderOpen} onclick={() => command('open', { target: s.folder })}>{t('Open', 'Aç')}</Button>
    </Row>
    <Row title={t('Save what is copied too', 'Kopyalananı da kaydet')}><Toggle label={t('Save what is copied too', 'Kopyalananı da kaydet')} on={s.config.always_save} onchange={(always_save) => set({ always_save })} /></Row>
    <Row title={t('Copy what is saved too', 'Kaydedileni de kopyala')}><Toggle label={t('Copy what is saved too', 'Kaydedileni de kopyala')} on={s.config.always_copy} onchange={(always_copy) => set({ always_copy })} /></Row>
    <Row title={t('Notify when done', 'Bitince bildir')}><Toggle label={t('Notify when done', 'Bitince bildir')} on={s.config.notify} onchange={(notify) => set({ notify })} /></Row>
    {#if s.pins}
      <Row title={t(`${s.pins} pinned to the screen`, `Ekranda ${s.pins} iğneli görüntü var`)}><Button onclick={() => run('screenshot', 'unpin_all')}>{t('Close all', 'Hepsini kapat')}</Button></Row>
    {/if}
  </Section>

  <Section title={t('Recent', 'Son kaydedilenler')} plain={!!recent.length}>
    {#if recent.length}
      <div class="grid">
        {#each recent as r (r.path)}
          <div class="shot">
            <button class="open" onclick={() => command('open', { target: r.path })} title={r.name}><img src={r.url} alt={r.name} loading="lazy" /></button>
            <span class="num">{r.name}</span>
            <Button kind="ghost" icon={Copy} label={t('Copy', 'Kopyala')} onclick={() => copy(r.path)} />
          </div>
        {/each}
      </div>
    {:else}
      <Empty>{t('Saved screenshots show up here.', 'Kaydettiğin görüntüler burada durur.')}</Empty>
    {/if}
  </Section>
</Page>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 14px; }
  .shot { display: grid; grid-template-columns: 1fr auto; align-items: center; gap: 4px; min-width: 0; }
  .open { grid-column: 1 / -1; aspect-ratio: 16 / 10; border-radius: var(--r); overflow: hidden; border: 1px solid var(--line); background: var(--card); }
  .open:hover { border-color: var(--muted); }
  img { width: 100%; height: 100%; object-fit: contain; display: block; }
  span { color: var(--muted); font-size: 0.85rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; padding-left: 2px; }
</style>
