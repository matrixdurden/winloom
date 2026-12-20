<!-- Haftalık düzen: günlerin modu, saat kuralları, özel tarihler, ağ ve uygulama kuralları. -->
<script lang="ts">
  import { ArrowUp, Plus, Trash2 } from '@lucide/svelte'
  import { run, t } from '$lib/app.svelte'
  import { Button, Dialog, Empty, Field, Note, Row, Section, Seg, Select, Toggle } from '$kit'
  import Weave from './Weave.svelte'
  import { dayNames, daysText, fromInput, hoursText, modeName, modes, toInput, type Exception, type Match, type Mode, type Rule, type Schedule, type TunnelState } from './types'

  let { s }: { s: TunnelState } = $props()
  const sch = $derived(s.config.schedule)

  const save = (patch: Partial<Schedule>) => run('tunnel', 'config', { schedule: { ...($state.snapshot(sch) as Schedule), ...patch } })
  /** İlk kural ya da gün seçildiğinde düzen kendiliğinden açılır. */
  const empty = $derived(!sch.rules.length && !sch.exceptions.length && !sch.networks.length && !sch.apps.length && sch.days.every((d) => d === null))
  const add = (patch: Partial<Schedule>) => save(empty ? { on: true, ...patch } : patch)
  const newId = (list: { id: number }[]) => Math.max(0, ...list.map((x) => x.id)) + 1
  const put = <T extends { id: number }>(list: T[], x: T) => (list.some((y) => y.id === x.id) ? list.map((y) => (y.id === x.id ? x : y)) : [...list, x])
  const drop = <T extends { id: number }>(list: T[], id: number) => list.filter((x) => x.id !== id)

  // --- Saat kuralı ---
  let rule = $state<Rule | null>(null)
  const draftRule = (days: boolean[], start: number, end: number): Rule => ({ id: newId(sch.rules), name: '', on: true, days, start, end, mode: 'vpn' })
  const openRule = (id: number) => (rule = $state.snapshot(sch.rules.find((r) => r.id === id)!) as Rule)
  async function saveRule() {
    if (!rule) return
    // Yeni kural üste eklenir: az önce çizilen aralık öncekilerin altında kalmasın.
    const known = sch.rules.some((r) => r.id === rule!.id)
    await add({ rules: known ? put(sch.rules, rule) : [rule, ...sch.rules] })
    rule = null
  }
  const up = (i: number) => {
    const r = [...sch.rules]
    ;[r[i - 1], r[i]] = [r[i], r[i - 1]]
    save({ rules: r })
  }

  // --- Özel tarih ---
  let ex = $state<Exception | null>(null)
  const today = $derived(s.plan.days[s.plan.now.day].date)
  async function saveEx() {
    if (!ex) return
    await add({ exceptions: put(sch.exceptions, { ...ex, to: ex.to < ex.from ? ex.from : ex.to }) })
    ex = null
  }
  const date = (d: string) => new Date(d + 'T12:00').toLocaleDateString(t('en-GB', 'tr-TR'), { day: 'numeric', month: 'long', year: 'numeric' })

  // --- Ağ ve uygulama ---
  let match = $state<{ kind: 'networks' | 'apps'; m: Match } | null>(null)
  let apps = $state<string[]>([])
  async function openMatch(kind: 'networks' | 'apps', m?: Match) {
    match = { kind, m: m ? ($state.snapshot(m) as Match) : { id: newId(sch[kind]), target: kind === 'networks' ? (s.networks[0] ?? '') : '', on: true, mode: kind === 'networks' ? 'dpi' : 'off' } }
    if (kind === 'apps') apps = (await run<string[]>('tunnel', 'apps')) ?? []
  }
  async function saveMatch() {
    if (!match?.m.target.trim()) return
    await add({ [match.kind]: put(sch[match.kind], match.m) })
    match = null
  }

  // --- Hazır düzenler ---
  const week = (a: Mode | null, b: Mode | null) => [a, a, a, a, a, b, b]
  const templates = $derived([
    { name: t('Fill the days…', 'Günleri doldur…'), days: null },
    { name: t('Weekdays VPN, weekend DPI', 'Hafta içi VPN, hafta sonu DPI'), days: week('vpn', 'dpi') },
    { name: t('Weekdays DPI, weekend VPN', 'Hafta içi DPI, hafta sonu VPN'), days: week('dpi', 'vpn') },
    { name: t('VPN every day', 'Her gün VPN'), days: week('vpn', 'vpn') },
    { name: t('DPI every day', 'Her gün DPI'), days: week('dpi', 'dpi') },
    { name: t('Leave every day as it is', 'Hiçbir güne dokunma'), days: week(null, null) },
  ])
  let template = $state(0)
  async function fill(i: number) {
    template = i
    const d = templates[i].days
    if (d) await add({ days: d })
    template = 0
  }
  const needVpn = $derived(!s.status?.server && [...sch.days, ...sch.rules.map((r) => r.mode), ...sch.exceptions.map((r) => r.mode)].includes('vpn'))
</script>

{#if sch.on && !s.granted && s.status?.installed}
  <Note tone="warn">
    {t('Windows asks for administrator permission on every change of mode. Give it once, and the plan can switch on its own.', 'Windows her mod değişiminde yönetici izni ister. Bir kez izin verirsen düzen kendi başına değiştirebilir.')}
    {#snippet end()}<Button kind="primary" onclick={() => run('tunnel', 'grant')}>{t('Give permission', 'İzin ver')}</Button>{/snippet}
  </Note>
{/if}
{#if needVpn}
  <Note tone="warn">{t('The plan uses VPN but there is no server yet. Add its link in the Connection tab.', 'Düzende VPN var ama henüz sunucu yok. Bağlantısını Bağlantı sekmesinden ekle.')}</Note>
{/if}

<Section title={t('Week', 'Hafta')} hint={t('Choose each day’s mode. Drag over the hours to give them a mode of their own.', 'Her günün modunu seç. Bazı saatler farklı olsun istersen üstünde sürükle.')}>
  {#snippet end()}
    <Select label={t('Fill the days', 'Günleri doldur')} value={template} options={templates.map((x, i) => ({ value: i, name: x.name }))} onchange={fill} />
  {/snippet}
  <Row title={t('Weekly plan', 'Haftalık düzen')} sub={sch.on ? t('Modes change by themselves', 'Modlar kendiliğinden değişir') : t('Off: the mode stays as you leave it', 'Kapalı: mod bıraktığın gibi kalır')}>
    <Toggle label={t('Weekly plan', 'Haftalık düzen')} on={sch.on} onchange={(on) => save({ on })} />
  </Row>
  <div class={{ dim: !sch.on && !empty }}>
    <Weave
      plan={s.plan}
      days={sch.days}
      onday={(i, m) => add({ days: sch.days.map((d, n) => (n === i ? m : d)) })}
      onrange={(rows, a, b) => (rule = draftRule(Array.from({ length: 7 }, (_, i) => rows.includes(i)), a, b))}
      onrule={openRule}
    />
  </div>
</Section>

<Section title={t('Hours', 'Saatler')}>
  {#snippet end()}<Button icon={Plus} onclick={() => (rule = draftRule([true, true, true, true, true, false, false], 540, 1020))}>{t('Add hours', 'Saat ekle')}</Button>{/snippet}
  {#each sch.rules as r, i (r.id)}
    <Row title={r.name || `${daysText(r.days)} · ${hoursText(r)}`} sub={r.name ? `${daysText(r.days)} · ${hoursText(r)}` : undefined} onclick={() => openRule(r.id)}>
      <span class="tag {r.mode}">{modeName(r.mode)}</span>
      {#if i}<Button kind="ghost" icon={ArrowUp} label={t('Move up: upper rules win', 'Yukarı al: üstteki kural geçerlidir')} onclick={() => up(i)} />{/if}
      <Toggle label={r.name || daysText(r.days)} on={r.on} onchange={(on) => save({ rules: put(sch.rules, { ...r, on }) })} />
    </Row>
  {:else}
    <Empty>{t('No hours set: each day keeps one mode.', 'Saat kuralı yok: her gün tek modda geçer.')}</Empty>
  {/each}
</Section>

<Section title={t('Special dates', 'Özel tarihler')}>
  {#snippet end()}<Button icon={Plus} onclick={() => (ex = { id: newId(sch.exceptions), name: '', on: true, from: today, to: today, mode: 'off' })}>{t('Add a date', 'Tarih ekle')}</Button>{/snippet}
  {#each sch.exceptions as e (e.id)}
    <Row title={e.name || date(e.from)} sub={e.from === e.to ? (e.name ? date(e.from) : undefined) : `${date(e.from)} – ${date(e.to)}`} onclick={() => (ex = $state.snapshot(e))}>
      <span class="tag {e.mode}">{modeName(e.mode)}</span>
      <Toggle label={e.name || e.from} on={e.on} onchange={(on) => save({ exceptions: put(sch.exceptions, { ...e, on }) })} />
    </Row>
  {:else}
    <Empty>{t('Holidays, trips, exam weeks: days that go their own way.', 'Tatil, yolculuk, sınav haftası: düzenin dışında kalan günler.')}</Empty>
  {/each}
</Section>

<Section title={t('Network and apps', 'Ağ ve uygulamalar')} hint={t('These come before the week: an open app first, then the network you are on.', 'Bunlar haftadan önce gelir: önce açık uygulama, sonra bağlı olduğun ağ.')}>
  {#snippet end()}
    <Button icon={Plus} onclick={() => openMatch('networks')}>{t('Network', 'Ağ')}</Button>
    <Button icon={Plus} onclick={() => openMatch('apps')}>{t('App', 'Uygulama')}</Button>
  {/snippet}
  {#each ['apps', 'networks'] as const as kind}
    {#each sch[kind] as m (m.id)}
      <Row title={kind === 'apps' ? t(`While ${m.target} is open`, `${m.target} açıkken`) : t(`On ${m.target}`, `${m.target} ağında`)} onclick={() => openMatch(kind, m)}>
        <span class="tag {m.mode}">{modeName(m.mode)}</span>
        <Toggle label={m.target} on={m.on} onchange={(on) => save({ [kind]: put(sch[kind], { ...m, on }) })} />
      </Row>
    {/each}
  {/each}
  {#if !sch.apps.length && !sch.networks.length}
    <Empty>{t('For example: DPI on the school network, off while a game is open.', 'Örneğin: okul ağında DPI, oyun açıkken kapalı.')}</Empty>
  {/if}
</Section>

<Section title={t('Behavior', 'Davranış')}>
  <Row title={t('When I choose a mode by hand', 'Elle mod seçersem')} sub={t('How long the plan waits', 'Düzen ne kadar beklesin')}>
    <Select label={t('When I choose a mode by hand', 'Elle mod seçersem')} value={s.config.hold_for} onchange={(hold_for) => run('tunnel', 'config', { hold_for })}
      options={[{ value: 'next', name: t('Until the next change', 'Sıradaki değişime kadar') }, { value: 'hour', name: t('For an hour', 'Bir saat') }, { value: 'day', name: t('Until midnight', 'Gece yarısına kadar') }, { value: 'forever', name: t('Until I go back', 'Ben dönene kadar') }]} />
  </Row>
  <Row title={t('If the VPN server does not answer, use DPI', 'VPN sunucusu cevap vermezse DPI aç')} sub={t('VPN is tried again in the background', 'VPN arka planda yeniden denenir')}>
    <Toggle label={t('Fall back to DPI', 'DPI’a geç')} on={s.config.fallback} onchange={(fallback) => run('tunnel', 'config', { fallback })} />
  </Row>
  <Row title={t('Notify when the plan changes the mode', 'Düzen modu değiştirince bildir')}>
    <Toggle label={t('Notify', 'Bildir')} on={s.config.notify} onchange={(notify) => run('tunnel', 'config', { notify })} />
  </Row>
</Section>

{#if rule}
  <Dialog title={sch.rules.some((r) => r.id === rule!.id) ? t('Edit hours', 'Saatleri düzenle') : t('New hours', 'Yeni saatler')} onclose={() => (rule = null)}>
    <div class="f"><span>{t('Mode', 'Mod')}</span><Seg label={t('Mode', 'Mod')} options={modes()} value={rule.mode} onchange={(m) => (rule!.mode = m)} /></div>
    <div class="f">
      <span>{t('Days', 'Günler')}</span>
      <div class="days">{#each dayNames() as d, i}<button aria-pressed={rule.days[i]} onclick={() => (rule!.days[i] = !rule!.days[i])}>{d}</button>{/each}</div>
    </div>
    <div class="f">
      <span>{t('Hours', 'Saatler')}</span>
      <div class="times">
        <Field type="time" label={t('From', 'Başlangıç')} value={toInput(rule.start)} onchange={(v) => v && (rule!.start = fromInput(v))} />
        <span>–</span>
        <Field type="time" label={t('To', 'Bitiş')} value={toInput(rule.end)} onchange={(v) => v && (rule!.end = fromInput(v))} />
        <small>{hoursText(rule)}</small>
      </div>
    </div>
    <div class="f"><span>{t('Name', 'Ad')}</span><Field wide label={t('Name', 'Ad')} placeholder={t('Optional: School, Work…', 'İsteğe bağlı: Okul, İş…')} bind:value={rule.name} /></div>
    {#snippet foot()}
      {#if sch.rules.some((r) => r.id === rule!.id)}
        <Button kind="danger" icon={Trash2} onclick={async () => { await save({ rules: drop(sch.rules, rule!.id) }); rule = null }}>{t('Delete', 'Sil')}</Button>
      {/if}
      <Button onclick={() => (rule = null)}>{t('Cancel', 'Vazgeç')}</Button>
      <Button kind="primary" disabled={!rule!.days.some(Boolean)} onclick={saveRule}>{t('Save', 'Kaydet')}</Button>
    {/snippet}
  </Dialog>
{/if}

{#if ex}
  <Dialog title={t('Special date', 'Özel tarih')} onclose={() => (ex = null)}>
    <div class="f"><span>{t('Mode', 'Mod')}</span><Seg label={t('Mode', 'Mod')} options={modes()} value={ex.mode} onchange={(m) => (ex!.mode = m)} /></div>
    <div class="f">
      <span>{t('Dates', 'Tarihler')}</span>
      <div class="times">
        <Field type="date" label={t('First day', 'İlk gün')} value={ex.from} onchange={(v) => v && (ex!.from = v)} />
        <span>–</span>
        <Field type="date" label={t('Last day', 'Son gün')} value={ex.to} onchange={(v) => v && (ex!.to = v)} />
      </div>
    </div>
    <div class="f"><span>{t('Name', 'Ad')}</span><Field wide label={t('Name', 'Ad')} placeholder={t('Optional: Holiday…', 'İsteğe bağlı: Tatil…')} bind:value={ex.name} /></div>
    {#snippet foot()}
      {#if sch.exceptions.some((r) => r.id === ex!.id)}
        <Button kind="danger" icon={Trash2} onclick={async () => { await save({ exceptions: drop(sch.exceptions, ex!.id) }); ex = null }}>{t('Delete', 'Sil')}</Button>
      {/if}
      <Button onclick={() => (ex = null)}>{t('Cancel', 'Vazgeç')}</Button>
      <Button kind="primary" onclick={saveEx}>{t('Save', 'Kaydet')}</Button>
    {/snippet}
  </Dialog>
{/if}

{#if match}
  <Dialog title={match.kind === 'apps' ? t('App rule', 'Uygulama kuralı') : t('Network rule', 'Ağ kuralı')} onclose={() => (match = null)}>
    <div class="f"><span>{t('Mode', 'Mod')}</span><Seg label={t('Mode', 'Mod')} options={modes()} value={match.m.mode} onchange={(m) => (match!.m.mode = m)} /></div>
    <div class="f">
      <span>{match.kind === 'apps' ? t('App', 'Uygulama') : t('Network', 'Ağ')}</span>
      <Field wide label={t('Name', 'Ad')} list={match.kind === 'apps' ? apps : s.networks} placeholder={match.kind === 'apps' ? 'VALORANT.exe' : t('The name of the network', 'Ağın adı')} bind:value={match.m.target} />
    </div>
    {#snippet foot()}
      {#if sch[match!.kind].some((r) => r.id === match!.m.id)}
        <Button kind="danger" icon={Trash2} onclick={async () => { await save({ [match!.kind]: drop(sch[match!.kind], match!.m.id) }); match = null }}>{t('Delete', 'Sil')}</Button>
      {/if}
      <Button onclick={() => (match = null)}>{t('Cancel', 'Vazgeç')}</Button>
      <Button kind="primary" disabled={!match!.m.target.trim()} onclick={saveMatch}>{t('Save', 'Kaydet')}</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .dim { opacity: 0.55; }
  .tag { padding: 2px 10px; border-radius: 99px; font-size: 0.85rem; font-weight: 560; background: var(--mode); color: var(--on-mode); }
  .tag.off { background: var(--raised); color: var(--muted); }
  .f { display: grid; grid-template-columns: 84px 1fr; align-items: center; justify-items: start; gap: 12px; }
  .f > span { color: var(--muted); }
  .f > :global(input) { justify-self: stretch; }
  .times { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  small { color: var(--muted); font-size: 0.89rem; }
  .days { display: flex; gap: 5px; flex-wrap: wrap; }
  .days button { min-width: 48px; height: 2.15rem; text-align: center; border-radius: var(--r-s); border: 1px solid var(--line); color: var(--muted); }
  .days button:hover { background: var(--hover); }
  .days button[aria-pressed='true'] { background: var(--text); color: var(--solid); font-weight: 560; }
</style>
