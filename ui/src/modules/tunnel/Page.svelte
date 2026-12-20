<script lang="ts">
  import { Check, CircleAlert, Copy, Hand, Minus, ShieldCheck, TriangleAlert, Waypoints, X } from '@lucide/svelte'
  import { app, command, run, t, toast } from '$lib/app.svelte'
  import type { ModuleInfo } from '$lib/types'
  import { Button, Field, Note, Page, Row, Section, Toggle } from '$kit'
  import Planner from './Planner.svelte'
  import Status from './Status.svelte'
  import Usage from './Usage.svelte'
  import { clock, modeName, type Step, type TunnelState } from './types'

  let { m }: { m: ModuleInfo } = $props()
  const s = $derived(m.state as TunnelState)
  const st = $derived(s.status)
  let tab = $state('link')

  let link = $state('')
  async function useLink() {
    if ((await run('tunnel', 'link', { link })) === undefined) return
    link = ''
    toast(t('Connected through the new server', 'Yeni sunucu üzerinden bağlandı'))
  }

  let ping = $state<number | null>(null)
  $effect(() => {
    if (tab !== 'link' || !st?.server) return
    const look = () => import('$lib/app.svelte').then((a) => a.call<number>('tunnel', 'ping')).then((v) => (ping = v)).catch(() => (ping = null))
    look()
    const timer = setInterval(look, 15000)
    return () => clearInterval(timer)
  })

  const steps: { id: Step['id']; name: () => string }[] = [
    { id: 'internet', name: () => t('Internet', 'İnternet') },
    { id: 'dns', name: () => t('Site names (DNS)', 'Site adları (DNS)') },
    { id: 'site', name: () => t(`Opening ${s.config.test_site}`, `${s.config.test_site} açılıyor mu`) },
    { id: 'server', name: () => t('Your server', 'Sunucun') },
  ]
  const verdict = $derived.by(() => {
    if (s.testing || s.test.length < 4) return null
    const ok = (id: string) => s.test.find((x) => x.id === id)?.verdict
    if (ok('internet') === 'bad') return t('There is no internet here: no mode can help.', 'Burada internet yok: hiçbir mod işe yaramaz.')
    if (ok('site') === 'ok') return st?.mode === 'off' ? t('Nothing is blocked here; the tunnel can stay off.', 'Burada engel yok; tünel kapalı kalabilir.') : t(`${modeName(st!.mode)} gets past the block here.`, `${modeName(st!.mode)} buradaki engeli aşıyor.`)
    if (st?.mode === 'off') return t('This network blocks the site. Try DPI first; it needs no server.', 'Bu ağ siteyi engelliyor. Önce DPI’ı dene; sunucu istemez.')
    if (st?.mode === 'dpi') return ok('server') === 'ok' ? t('DPI is not enough here, but your server answers: use VPN.', 'Burada DPI yetmiyor ama sunucun cevap veriyor: VPN’i aç.') : t('DPI is not enough here. A server is needed.', 'Burada DPI yetmiyor. Bir sunucu gerekiyor.')
    return t('The site does not open through the server either.', 'Site sunucu üzerinden de açılmıyor.')
  })

  let address = $state('')
  let lines = $state<string[] | null>(null)
  async function copy(text: string) {
    await navigator.clipboard.writeText(text)
    toast(t('Copied', 'Kopyalandı'))
  }
  async function report() {
    const said = await run<string>('tunnel', 'report')
    if (said) toast(said.split('\n')[0])
  }
  async function check() {
    const r = await run<{ latest: string }>('tunnel', 'check_update')
    if (r && !s.latest) toast(t('tunnel is up to date', 'tunnel güncel'))
  }
</script>

<Page
  icon={Waypoints}
  name="VPN"
  bind:tab
  tabs={[{ id: 'link', name: t('Connection', 'Bağlantı') }, { id: 'plan', name: t('Weekly plan', 'Haftalık düzen') }, { id: 'usage', name: t('Usage', 'Kullanım') }, { id: 'program', name: t('Program', 'Program') }]}
>
  {#if st && !st.installed}
    <Note tone="warn" icon={TriangleAlert}>
      {t('The tunnel program is not on this computer. It is installed from its own GitHub page; Windows asks for permission once.', 'Bu bilgisayarda tunnel programı yok. Kendi GitHub sayfasından kurulur; Windows bir kez izin ister.')}
      {#snippet end()}<Button kind="primary" onclick={() => run('tunnel', 'grant', { install: true })}>{t('Install', 'Kur')}</Button>{/snippet}
    </Note>
  {/if}
  {#if s.error}<Note tone="bad" icon={CircleAlert}>{s.error}{s.retry ? t(` · trying again in ${s.retry.in} s`, ` · ${s.retry.in} sn sonra yeniden denenecek`) : ''}</Note>{/if}
  {#if s.config.hold && s.config.schedule.on}
    <Note icon={Hand}>
      {t(`You chose ${modeName(s.config.hold.mode)} by hand. The plan waits`, `${modeName(s.config.hold.mode)} modunu elle seçtin. Düzen bekliyor`)}{s.config.hold.until ? t(` until ${clock(s.config.hold.until.minute)}.`, `: ${clock(s.config.hold.until.minute)}’e kadar.`) : '.'}
      {#snippet end()}<Button onclick={() => run('tunnel', 'resume')}>{t('Back to the plan', 'Düzene dön')}</Button>{/snippet}
    </Note>
  {/if}

  {#if tab === 'link'}
    <Section><Status {s} /></Section>

    <Section title={t('Server', 'Sunucu')}>
      <Row title={st?.server ?? t('No server yet', 'Henüz sunucu yok')} sub={st?.server ? (ping !== null ? t(`Answers in ${ping} ms`, `${ping} ms’de cevap veriyor`) : t('Does not answer now', 'Şu an cevap vermiyor')) : t('VPN needs one; DPI does not', 'VPN için gerekir; DPI için gerekmez')} />
      <Row title={t('Use a new link', 'Yeni bağlantı kullan')} sub={t('What “tunnel server” printed; it is tried before anything changes', '“tunnel server” komutunun verdiği; bir şey değişmeden önce denenir')}>
        <Field label={t('Link', 'Bağlantı')} placeholder="tunnel:…" type="password" bind:value={link} onenter={useLink} />
        <Button kind="primary" disabled={!link.trim() || !!s.busy} onclick={useLink}>{t('Connect', 'Bağlan')}</Button>
      </Row>
    </Section>

    <Section title={t('Network test', 'Ağ testi')}>
      {#snippet end()}<Button disabled={s.testing} onclick={() => run('tunnel', 'test')}>{s.testing ? t('Testing…', 'Deneniyor…') : t('Test', 'Dene')}</Button>{/snippet}
      <Row title={t('Site to try', 'Denenecek site')} sub={t('One that this network blocks', 'Bu ağın engellediği bir site')}>
        <Field label={t('Site to try', 'Denenecek site')} value={s.config.test_site} onchange={(v) => v.trim() && run('tunnel', 'config', { test_site: v.trim().replace(/^https?:\/\//, '').replace(/\/.*$/, '') })} />
      </Row>
      {#if s.testing || s.test.length}
        {#each steps as x (x.id)}
          {const r = $derived(s.test.find((y) => y.id === x.id))}
          <Row title={x.name()} sub={r?.detail || undefined} bad={r?.verdict === 'bad'}>
            {#if !r}<span class="wait">…</span>
            {:else if r.verdict === 'ok'}<span class="ok num">{r.ms} ms <Check size={17} /></span>
            {:else if r.verdict === 'bad'}<span class="no"><X size={17} /></span>
            {:else}<span class="wait"><Minus size={17} /></span>{/if}
          </Row>
        {/each}
      {/if}
      {#if verdict}<Row title={verdict} />{/if}
    </Section>
  {:else if tab === 'plan'}
    <Planner {s} />
  {:else if tab === 'usage'}
    <Usage />
  {:else}
    <Section title="tunnel">
      <Row title={s.version ? `tunnel ${s.version}` : t('Not installed', 'Kurulu değil')} sub={s.latest ? t(`${s.latest} is out`, `${s.latest} çıktı`) : 'github.com/matrixdurden/tunnel'}>
        {#if s.latest}<Button kind="primary" onclick={() => run('tunnel', 'update')}>{t('Update', 'Güncelle')}</Button>{:else}<Button onclick={check}>{t('Check for updates', 'Güncelleme ara')}</Button>{/if}
        <Button onclick={() => command('open', { target: 'https://github.com/matrixdurden/tunnel' })}>GitHub</Button>
      </Row>
      <Row icon={ShieldCheck} title={t('Change modes without asking', 'Sormadan mod değiştir')} sub={t('Four Windows tasks that run only tunnel’s own commands; the weekly plan needs them', 'Yalnızca tunnel’ın kendi komutlarını çalıştıran dört Windows görevi; haftalık düzene gerekir')}>
        <Toggle label={t('Change modes without asking', 'Sormadan mod değiştir')} on={s.granted} disabled={!st?.installed} onchange={(on) => run('tunnel', on ? 'grant' : 'revoke')} />
      </Row>
      <Row title={t('Report', 'Rapor')} sub={t('When something does not work: checks of this network and the last log lines, without keys', 'Bir şey çalışmadığında: ağ denetimleri ve günlüğün sonu, anahtarlar olmadan')}><Button onclick={report}>{t('Write', 'Yaz')}</Button></Row>
      <Row title={t('Log', 'Günlük')}>
        <Button onclick={async () => (lines = lines ? null : ((await run<string[]>('tunnel', 'log')) ?? []))}>{lines ? t('Hide', 'Gizle') : t('Show', 'Göster')}</Button>
        {#snippet below()}{#if lines}<pre class="mono select">{lines.join('\n')}</pre>{/if}{/snippet}
      </Row>
    </Section>

    <Section title={t('This computer as a server', 'Bu bilgisayar sunucu olsun')} hint={t('Other computers then go out through this one. Turning the tunnel off stops the server too.', 'Öbür bilgisayarlar internete bunun üzerinden çıkar. Tüneli kapatmak sunucuyu da durdurur.')}>
      {#if st?.serving}
        <Row title={t('The server is running', 'Sunucu çalışıyor')}>
          <Button onclick={() => run('tunnel', 'serve', { address: null })}>{t('Show the link', 'Bağlantıyı göster')}</Button>
          <Button kind="danger" onclick={() => run('tunnel', 'serve_off')}>{t('Stop', 'Durdur')}</Button>
        </Row>
      {:else}
        <Row title={t('Address', 'Adres')} sub={t('Left empty, it is found by itself', 'Boş bırakılırsa kendisi bulur')}>
          <Field label={t('Address', 'Adres')} placeholder="vpn.example.com" bind:value={address} />
          <Button disabled={!st?.installed} onclick={() => run('tunnel', 'serve', { address })}>{t('Start', 'Başlat')}</Button>
        </Row>
      {/if}
      {#if s.server_link}
        <Row title={t('Link', 'Bağlantı')} sub={t('Whoever has it can use this server', 'Elinde olan herkes bu sunucuyu kullanabilir')}>
          <Button icon={Copy} onclick={() => copy(s.server_link!)}>{t('Copy', 'Kopyala')}</Button>
        </Row>
      {/if}
    </Section>
    {#if !app.snap.prefs.autostart}
      <Note tone="warn">{t('winloom does not start with Windows: the weekly plan works only after you open it.', 'winloom Windows ile başlamıyor: haftalık düzen ancak sen açtıktan sonra işler.')}
        {#snippet end()}<Button onclick={() => command('prefs', { patch: { autostart: true } })}>{t('Start with Windows', 'Windows ile başlat')}</Button>{/snippet}
      </Note>
    {/if}
  {/if}
</Page>

<style>
  .ok { color: var(--good); display: flex; align-items: center; gap: 7px; }
  .no { color: var(--bad); display: flex; }
  .wait { color: var(--faint); display: flex; }
  pre { margin: 0; max-height: 320px; overflow: auto; padding: 12px 14px; border-radius: var(--r-s); background: var(--raised); color: var(--muted); font-size: 0.82rem; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
