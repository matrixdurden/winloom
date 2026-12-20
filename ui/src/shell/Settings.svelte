<script lang="ts">
  import { Download, FolderOpen, Plus, RefreshCw, RotateCw, Settings, Trash2 } from '@lucide/svelte'
  import { app, command, module, ordered, setPrefs, t, toast } from '$lib/app.svelte'
  import type { Shortcut } from '$lib/types'
  import { Button, Dialog, Empty, KeyInput, Page, Row, Section, Seg, Select, Toggle } from '$kit'

  let tab = $state('general')
  const p = $derived(app.snap.prefs)

  // Kısayollar: açık modüllerin işlerine.
  const actions = $derived(ordered().filter((m) => m.on).flatMap((m) => m.actions.map((a) => ({ module: m.id, ...a }))))
  const title = (s: Shortcut) => {
    const a = module(s.module)?.actions.find((a) => a.method === s.method && JSON.stringify(a.args) === JSON.stringify(s.args))
    return a ? t(a.title.en, a.title.tr) : `${s.module} · ${s.method}`
  }
  const put = (shortcuts: Shortcut[]) => setPrefs({ shortcuts: $state.snapshot(shortcuts) as Shortcut[] })
  let adding = $state(0)
  function add() {
    const a = actions[adding] ?? actions[0]
    return put([...p.shortcuts, { module: a.module, method: a.method, args: a.args, keys: '' }])
  }

  let lines = $state<string[]>([])
  $effect(() => {
    if (tab === 'log') command<string[]>('logs').then((l) => (lines = l ?? []))
  })

  // Güncelleme.
  const u = $derived(app.snap.update)
  const ago = (at: number) => {
    const min = Math.round((Date.now() / 1000 - at) / 60)
    if (min < 1) return t('just now', 'az önce')
    if (min < 60) return t(`${min} min ago`, `${min} dk önce`)
    const h = Math.round(min / 60)
    return h < 24 ? t(`${h} h ago`, `${h} sa önce`) : new Date(at * 1000).toLocaleDateString(t('en-GB', 'tr-TR'))
  }
  const updateTitle = $derived.by(() => {
    if (!u.enabled) return t('Updates', 'Güncellemeler')
    switch (u.phase) {
      case 'checking': return t('Looking for a new version…', 'Yeni sürüme bakılıyor…')
      case 'downloading': return t(`Downloading winloom ${u.latest}…`, `winloom ${u.latest} indiriliyor…`)
      case 'ready': return t(`winloom ${u.latest} is ready`, `winloom ${u.latest} hazır`)
      case 'available': return t(`winloom ${u.latest} is out`, `winloom ${u.latest} çıktı`)
      case 'error': return t('Could not look for updates', 'Güncellemeye bakılamadı')
      case 'latest': return t(`winloom ${app.snap.version} is up to date`, `winloom ${app.snap.version} güncel`)
      default: return `winloom ${app.snap.version}`
    }
  })
  const updateSub = $derived.by(() => {
    if (!u.enabled) return t('Only the installed winloom updates itself', 'Yalnızca kurulu winloom kendini günceller')
    if (u.phase === 'error') return u.error ?? undefined
    if (u.phase === 'ready') return t('It installs the next time winloom starts', 'winloom bir sonraki açılışta kurar')
    return u.checked ? t(`Checked ${ago(u.checked)}`, `Son bakış ${ago(u.checked)}`) : t('Looks for a new version a little after it starts', 'Açıldıktan biraz sonra yeni sürüme bakar')
  })
  /** Yayın notlarının madde satırları. */
  const notes = $derived((u.notes ?? '').split('\n').map((l) => l.replace(/^\s*[-*]\s+/, '').replace(/\*\*/g, '').trim()).filter((l) => l && !l.startsWith('#')).slice(0, 6))
  const busy = $derived(u.phase === 'checking' || u.phase === 'downloading')

  let removing = $state(false)
  let picker = $state<HTMLInputElement>()
  async function backup() {
    const text = await command<string>('backup')
    if (!text) return
    const a = document.createElement('a')
    a.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }))
    a.download = `winloom-yedek-${new Date().toISOString().slice(0, 10)}.json`
    a.click()
    toast(t('Saved to Downloads', 'İndirilenler klasörüne kaydedildi'))
  }
  async function restore(e: Event & { currentTarget: HTMLInputElement }) {
    const file = e.currentTarget.files?.[0]
    if (file) await command('restore', { text: await file.text() })
  }
</script>

<Page
  icon={Settings}
  name={t('Settings', 'Ayarlar')}
  bind:tab
  tabs={[{ id: 'general', name: t('General', 'Genel') }, { id: 'keys', name: t('Shortcuts', 'Kısayollar') }, { id: 'log', name: t('Log', 'Günlük') }]}
>
  {#if tab === 'general'}
    <Section title="winloom">
      <Row title={t('Language', 'Dil')}>
        <Seg label={t('Language', 'Dil')} value={p.language} onchange={(language) => setPrefs({ language })} options={[{ value: 'system', name: 'Windows' }, { value: 'tr', name: 'Türkçe' }, { value: 'en', name: 'English' }]} />
      </Row>
      <Row title={t('Start with Windows', 'Windows ile başla')} sub={t('Waits in the tray; the weekly plan needs winloom to be running', 'Tepside bekler; haftalık düzen winloom çalışırken işler')}>
        <Toggle label={t('Start with Windows', 'Windows ile başla')} on={p.autostart} onchange={(autostart) => setPrefs({ autostart })} />
      </Row>
    </Section>
    <Section title={t('Updates', 'Güncellemeler')}>
      <Row title={updateTitle} sub={updateSub} bad={u.phase === 'error'}>
        {#if u.phase === 'ready'}
          <Button kind="primary" icon={RotateCw} onclick={() => command('update_restart')}>{t('Restart and install', 'Yeniden başlat ve kur')}</Button>
        {:else if u.phase === 'available'}
          <Button kind="primary" icon={Download} onclick={() => command('update_check', { download: true })}>{t('Download', 'İndir')}</Button>
        {:else if u.enabled}
          <Button icon={RefreshCw} disabled={busy} onclick={() => command('update_check', { download: p.auto_update })}>{t('Check now', 'Şimdi bak')}</Button>
        {/if}
      </Row>
      {#if (u.phase === 'ready' || u.phase === 'available') && notes.length}
        <Row title={t('What is new', 'Neler yeni')}>
          {#snippet below()}<ul>{#each notes as n}<li>{n}</li>{/each}</ul>{/snippet}
          {#if u.url}<Button kind="ghost" onclick={() => command('open', { target: u.url })}>GitHub</Button>{/if}
        </Row>
      {/if}
      <Row title={t('Download new versions by themselves', 'Yeni sürümleri kendiliğinden indir')} sub={t('From GitHub, checked against their SHA-256', 'GitHub’dan, SHA-256 özetiyle doğrulanarak')}>
        <Toggle label={t('Download new versions by themselves', 'Yeni sürümleri kendiliğinden indir')} on={p.auto_update} disabled={!u.enabled} onchange={(auto_update) => setPrefs({ auto_update })} />
      </Row>
    </Section>
    <Section title={t('Your settings', 'Ayarların')}>
      <Row title={t('Backup', 'Yedek')} sub={t('The settings of winloom and every module, in one file', 'winloom’ın ve bütün modüllerin ayarları tek dosyada')}>
        <Button onclick={backup}>{t('Save', 'Kaydet')}</Button>
        <Button onclick={() => picker?.click()}>{t('Restore', 'Geri yükle')}</Button>
        <input bind:this={picker} type="file" accept=".json" hidden onchange={restore} />
      </Row>
      <Row title={t('Data folder', 'Veri klasörü')} sub={app.snap.dir}>
        <Button icon={FolderOpen} onclick={() => command('open', { target: app.snap.dir })}>{t('Open', 'Aç')}</Button>
      </Row>
    </Section>
    <Section title={t('About', 'Hakkında')}>
      <Row title="winloom {app.snap.version}" sub="github.com/matrixdurden/winloom">
        <Button onclick={() => command('open', { target: 'https://github.com/matrixdurden/winloom' })}>GitHub</Button>
      </Row>
      <Row title={t('Uninstall', 'Kaldır')} sub={t('Takes back everything winloom and its modules added', 'winloom’ın ve modüllerin eklediği her şeyi geri alır')}>
        <Button kind="danger" icon={Trash2} onclick={() => (removing = true)}>{t('Uninstall', 'Kaldır')}</Button>
      </Row>
    </Section>
  {:else if tab === 'keys'}
    <Section title={t('Global shortcuts', 'Genel kısayollar')} hint={t('They work in every program, even when the winloom window is closed.', 'Her programda çalışır, winloom’ın penceresi kapalıyken de.')}>
      {#each p.shortcuts as s, i}
        <Row title={title(s)} sub={app.snap.shortcut_errors[i] ?? undefined} bad>
          <KeyInput label={title(s)} value={s.keys} error={app.snap.shortcut_errors[i]} onchange={(keys) => put(p.shortcuts.map((x, n) => (n === i ? { ...x, keys } : x)))} />
          <Button kind="ghost" icon={Trash2} label={t('Remove', 'Sil')} onclick={() => put(p.shortcuts.filter((_, n) => n !== i))} />
        </Row>
      {:else}
        <Empty>{t('No shortcuts yet.', 'Henüz kısayol yok.')}</Empty>
      {/each}
      {#if actions.length}
        <Row title={t('New shortcut', 'Yeni kısayol')}>
          <Select label={t('Action', 'İş')} value={adding} onchange={(v) => (adding = v)} options={actions.map((a, i) => ({ value: i, name: t(a.title.en, a.title.tr) }))} />
          <Button icon={Plus} onclick={add}>{t('Add', 'Ekle')}</Button>
        </Row>
      {/if}
    </Section>
  {:else}
    <pre class="mono select">{lines.join('\n')}</pre>
  {/if}
</Page>

{#if removing}
  <Dialog title={t('Uninstall winloom?', 'winloom kaldırılsın mı?')} onclose={() => (removing = false)}>
    <p>{t('winloom, its modules and all their settings are deleted. The tunnel program stays; “tunnel remove” removes it.', 'winloom, modülleri ve bütün ayarları silinir. tunnel programı kalır; onu “tunnel remove” kaldırır.')}</p>
    {#snippet foot()}
      <Button onclick={() => (removing = false)}>{t('Cancel', 'Vazgeç')}</Button>
      <Button kind="danger" onclick={() => command('uninstall')}>{t('Uninstall', 'Kaldır')}</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  ul { margin: 0 16px 12px; padding-left: 18px; color: var(--muted); font-size: 0.92rem; line-height: 1.6; }
  pre { margin: 0; font-size: 0.82rem; line-height: 1.6; color: var(--muted); white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
