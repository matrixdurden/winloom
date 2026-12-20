<script lang="ts">
  import { BatteryMedium, Plus, Trash2, Zap } from '@lucide/svelte'
  import { run, t } from '$lib/app.svelte'
  import type { ModuleInfo } from '$lib/types'
  import { Button, Dialog, Empty, Page, Row, Section, Seg, Select, Slider, Toggle } from '$kit'

  type Overlay = 'efficiency' | 'balanced' | 'performance'
  interface Gear {
    overlay: Overlay | null
    hz: number | null
    brightness: number | null
    cpu: number | null
    lid: number | null
  }
  interface State {
    status: { ac: boolean; percent: number }
    watts: number | null
    left: number | null
    to_full: number | null
    full_minutes: (number | null)[]
    health: { full: number | null; design: number | null; cycles: number | null }
    rates: number[]
    hz: number | null
    heavy_now: string[]
    top: [string, number][]
    config: { gear: number; gears: Gear[]; auto: boolean; low: number; high: number; heavy: string[]; gpu: { exe: string }[] }
  }
  let { m }: { m: ModuleInfo } = $props()
  const s = $derived(m.state as State)
  const c = $derived(s.config)
  const set = (patch: Partial<State['config']>) => run('battery', 'config', patch)
  let tab = $state('now')

  const gears = $derived([
    { name: t('Plugged in', 'Prizde'), about: t('Everything as Windows has it', 'Her şey Windows’taki gibi') },
    { name: t('Out', 'Dışarıda'), about: t('Comfortable, without the waste', 'Rahat, ama israfsız') },
    { name: t('Survival', 'Hayatta kalma'), about: t('As long as it can last', 'Ne kadar dayanırsa') },
  ])
  const span = (min: number) => `${Math.floor(min / 60)} ${t('h', 'sa')} ${min % 60} ${t('min', 'dk')}`
  const pct = (v: number) => t(`${v}%`, `%${v}`)
  const num = (v: number, d = 1) => v.toFixed(d).replace('.', t('.', ','))

  const line = $derived.by(() => {
    if (s.status.ac) return s.to_full ? t(`Full in ${span(s.to_full)}`, `${span(s.to_full)} sonra dolar`) : s.status.percent >= 99 ? t('Full', 'Dolu') : t('Plugged in', 'Prizde')
    return s.left !== null ? t(`About ${span(s.left)} left`, `Yaklaşık ${span(s.left)} kaldı`) : t('Learning your use; give it a few minutes', 'Kullanımını öğreniyor, birkaç dakika sürer')
  })
  const wear = $derived(s.health.full && s.health.design ? Math.min(100, Math.round((s.health.full / s.health.design) * 100)) : null)

  // Vites ayarları.
  let editing = $state(1)
  const g = $derived(c.gears[editing])
  const edit = (patch: Partial<Gear>) => set({ gears: c.gears.map((x, i) => (i === editing ? { ...x, ...patch } : x)) })
  const same = $derived({ value: -1, name: t('As in Windows', 'Windows’taki gibi') })
  const orNull = (v: number) => (v < 0 ? null : v)

  // Son iki günün çizgisi.
  let samples = $state<[number, number, boolean][]>([])
  run<typeof samples>('battery', 'samples').then((v) => (samples = v ?? []))
  const HOURS = 24
  const now = Math.floor(Date.now() / 60000)
  const x = (min: number) => ((min - (now - HOURS * 60)) / (HOURS * 60)) * 100
  /** Aralıksız ölçümler birer çizgi; bilgisayar kapalıyken boşluk kalır. */
  const lines = $derived.by(() => {
    const out: { ac: boolean; d: string }[] = []
    let last: (typeof samples)[0] | null = null
    for (const p of samples.filter((p) => p[0] > now - HOURS * 60)) {
      const at = `${x(p[0]).toFixed(2)},${(40 - p[1] * 0.38).toFixed(2)}`
      if (last && p[0] - last[0] <= 12) {
        if (out.at(-1)!.ac !== p[2]) out.push({ ac: p[2], d: `M${x(last[0]).toFixed(2)},${(40 - last[1] * 0.38).toFixed(2)}` })
        out.at(-1)!.d += `L${at}`
      } else out.push({ ac: p[2], d: `M${at}L${at}` })
      last = p
    }
    return out
  })
  const hours = $derived(Array.from({ length: HOURS / 6 + 1 }, (_, i) => now - HOURS * 60 + i * 360))

  // Uygulama seçme.
  let picking = $state<'heavy' | 'gpu' | null>(null)
  let apps = $state<[string, string][]>([])
  async function choose(kind: 'heavy' | 'gpu') {
    apps = (await run<typeof apps>('battery', 'apps')) ?? []
    picking = kind
  }
  async function take(name: string, path: string) {
    if (picking === 'gpu') await run('battery', 'gpu', { exe: path })
    else await set({ heavy: [...new Set([...c.heavy, name])] })
    picking = null
  }
  const file = (p: string) => p.split('\\').at(-1)!
</script>

<Page icon={BatteryMedium} name={t('Battery', 'Pil')} bind:tab tabs={[{ id: 'now', name: t('Now', 'Şimdi') }, { id: 'gears', name: t('Gears', 'Vitesler') }, { id: 'apps', name: t('Apps', 'Uygulamalar') }]}>
  {#if tab === 'now'}
    <Section>
      <div class="now">
        <div class="big num">{pct(s.status.percent)}{#if s.status.ac}<Zap size={22} />{/if}</div>
        <p>{line}{s.watts ? ` · ${num(s.watts)} W` : ''}</p>
        <div class="level" role="img" aria-label={pct(s.status.percent)}><i class={{ ac: s.status.ac, low: !s.status.ac && s.status.percent <= 20 }} style:width="{s.status.percent}%"></i></div>
      </div>
    </Section>
    <Section title={t('Gear', 'Vites')}>
      <div class="gears" role="radiogroup" aria-label={t('Gear', 'Vites')}>
        {#each gears as x, i}
          <button role="radio" aria-checked={c.gear === i} onclick={() => run('battery', 'gear', { gear: i })}>
            <b>{x.name}</b><span>{x.about}</span>
            <span class="num">{i && s.full_minutes[i] ? t(`A full charge lasts about ${span(s.full_minutes[i]!)}`, `Dolu pil yaklaşık ${span(s.full_minutes[i]!)} gider`) : ' '}</span>
          </button>
        {/each}
      </div>
      <Row title={t('Shift by itself', 'Kendiliğinden değişsin')} sub={t('Out when unplugged, Plugged in when charging', 'Fişten çekince Dışarıda, şarja takınca Prizde')}><Toggle label={t('Shift by itself', 'Kendiliğinden değişsin')} on={c.auto} onchange={(auto) => set({ auto })} /></Row>
      <Row title={t('Warn when low', 'Azalınca uyar')}><Select label={t('Warn when low', 'Azalınca uyar')} value={c.low} onchange={(low) => set({ low })} options={[0, 15, 20, 30, 40].map((v) => ({ value: v, name: v ? pct(v) : t('No', 'Uyarma') }))} /></Row>
      <Row title={t('Tell me to unplug', 'Fişi çekmemi hatırlat')} sub={t('A battery kept full all day wears faster', 'Bütün gün dolu duran pil daha çabuk yıpranır')}><Select label={t('Tell me to unplug', 'Fişi çekmemi hatırlat')} value={c.high} onchange={(high) => set({ high })} options={[0, 80, 90, 100].map((v) => ({ value: v, name: v ? pct(v) : t('No', 'Hatırlatma') }))} /></Row>
    </Section>
    <Section title={t('Last 24 hours', 'Son 24 saat')}>
      <div class="chart">
        <svg viewBox="0 0 100 40" preserveAspectRatio="none" role="img" aria-label={t('Battery level over the last day', 'Son bir günün pil düzeyi')}>
          {#each [2, 21, 40] as y}<line x1="0" x2="100" y1={y} y2={y} />{/each}
          {#each lines as l}<path class={{ ac: l.ac }} d={l.d} />{/each}
        </svg>
        <p class="num">{#each hours as h}<span>{new Date(h * 60000).toLocaleTimeString(t('en-GB', 'tr-TR'), { hour: '2-digit', minute: '2-digit' })}</span>{/each}</p>
      </div>
      {#if wear !== null}
        <Row title={t(`The battery holds ${pct(wear)} of what it did when new`, `Pil, yeniyken tuttuğunun ${pct(wear)}’ini tutuyor`)} sub={`${num(s.health.full! / 1000)} / ${num(s.health.design! / 1000)} Wh${s.health.cycles ? t(` · ${s.health.cycles} cycles`, ` · ${s.health.cycles} döngü`) : ''}`} />
      {/if}
    </Section>
  {:else if tab === 'gears'}
    <Section title={t('Settings of the gear', 'Vitesin ayarları')} hint={t('winloom puts Windows’ own settings back when the module is turned off.', 'Modül kapanınca winloom Windows’un kendi ayarlarını geri koyar.')}>
      {#snippet end()}<Seg label={t('Gear', 'Vites')} value={editing} onchange={(v) => (editing = v)} options={gears.map((x, i) => ({ value: i, name: x.name }))} />{/snippet}
      <Row title={t('Power mode', 'Güç modu')}>
        <Select label={t('Power mode', 'Güç modu')} value={g.overlay ?? ''} onchange={(v) => edit({ overlay: (v || null) as Overlay | null })} options={[{ value: '', name: same.name }, { value: 'efficiency', name: t('Best efficiency', 'En iyi verimlilik') }, { value: 'balanced', name: t('Balanced', 'Dengeli') }, { value: 'performance', name: t('Best performance', 'En iyi performans') }]} />
      </Row>
      <Row title={t('Screen refresh rate', 'Ekran yenileme hızı')} sub={s.hz ? t(`Now ${s.hz} Hz`, `Şu an ${s.hz} Hz`) : undefined}>
        <Select label={t('Screen refresh rate', 'Ekran yenileme hızı')} value={g.hz ?? -1} onchange={(v) => edit({ hz: orNull(v) })} options={[same, ...s.rates.map((v) => ({ value: v, name: `${v} Hz` }))]} />
      </Row>
      <Row title={t('Brightness', 'Parlaklık')}>
        {#if g.brightness !== null}<Slider label={t('Brightness', 'Parlaklık')} max={100} step={5} value={g.brightness} text={pct(g.brightness)} oninput={(brightness) => edit({ brightness })} />{/if}
        <Toggle label={t('Change the brightness', 'Parlaklığı değiştir')} on={g.brightness !== null} onchange={(on) => edit({ brightness: on ? 50 : null })} />
      </Row>
      {#if editing}
        <Row title={t('Processor limit', 'İşlemci sınırı')} sub={t('On battery only', 'Yalnızca pildeyken')}>
          <Select label={t('Processor limit', 'İşlemci sınırı')} value={g.cpu ?? -1} onchange={(v) => edit({ cpu: orNull(v) })} options={[same, ...[30, 40, 50, 60, 80, 99, 100].map((v) => ({ value: v, name: pct(v) }))]} />
        </Row>
        <Row title={t('When the lid closes', 'Kapak kapanınca')} sub={t('On battery only', 'Yalnızca pildeyken')}>
          <Select label={t('When the lid closes', 'Kapak kapanınca')} value={g.lid ?? -1} onchange={(v) => edit({ lid: orNull(v) })} options={[same, { value: 0, name: t('Nothing', 'Hiçbir şey') }, { value: 1, name: t('Sleep', 'Uyu') }, { value: 2, name: t('Hibernate', 'Hazırda beklet') }, { value: 3, name: t('Shut down', 'Kapat') }]} />
        </Row>
      {/if}
    </Section>
    <Section title={t('Learned from your use', 'Kullanımından öğrenilen')}>
      {#each [1, 2] as i}
        <Row title={gears[i].name} sub={s.full_minutes[i] ? t(`A full charge lasts about ${span(s.full_minutes[i]!)}`, `Dolu pil yaklaşık ${span(s.full_minutes[i]!)} gider`) : t('Needs ten minutes on battery in this gear', 'Bu viteste pille on dakika gerekiyor')} />
      {/each}
      <Row title={t('Start measuring again', 'Ölçümü baştan başlat')}><Button onclick={() => run('battery', 'forget')}>{t('Reset', 'Sıfırla')}</Button></Row>
    </Section>
  {:else}
    <Section title={t('Using the processor most', 'İşlemciyi en çok kullananlar')}>
      {#each s.top as [name, p]}
        <Row title={name}><span class="bar"><i style:width="{Math.min(100, p * 2)}%"></i></span><span class="value num">{pct(Math.round(p * 10) / 10).replace('.', t('.', ','))}</span></Row>
      {:else}
        <Empty>{t('Measuring…', 'Ölçülüyor…')}</Empty>
      {/each}
    </Section>
    <Section title={t('Worth closing on battery', 'Pildeyken kapatmaya değer')} hint={t('winloom never closes an app; it names the ones still running when you unplug.', 'winloom uygulama kapatmaz; fişten çekince hâlâ açık olanları söyler.')}>
      {#snippet end()}<Button icon={Plus} onclick={() => choose('heavy')}>{t('Add', 'Ekle')}</Button>{/snippet}
      {#each c.heavy as h}
        <Row title={h.replace(/\.exe$/i, '')} sub={s.heavy_now.includes(h.replace(/\.exe$/i, '')) ? t('Running now', 'Şu an açık') : undefined}><Button kind="ghost" icon={Trash2} label={t('Remove', 'Çıkar')} onclick={() => set({ heavy: c.heavy.filter((x) => x !== h) })} /></Row>
      {:else}
        <Empty>{t('Games, launchers, recorders…', 'Oyunlar, başlatıcılar, kayıt programları…')}</Empty>
      {/each}
    </Section>
    <Section title={t('On the integrated graphics', 'Tümleşik ekran kartında')} hint={t('These open on the efficient graphics chip, so the powerful one can sleep. It takes effect when the app next starts.', 'Bunlar tasarruflu ekran kartında açılır, güçlü olan uyuyabilir. Uygulama bir sonraki açılışında geçer.')}>
      {#snippet end()}<Button icon={Plus} onclick={() => choose('gpu')}>{t('Add', 'Ekle')}</Button>{/snippet}
      {#each c.gpu as a}
        <Row title={file(a.exe).replace(/\.exe$/i, '')} sub={a.exe}><Button kind="ghost" icon={Trash2} label={t('Put it back', 'Geri al')} onclick={() => run('battery', 'gpu', { exe: a.exe })} /></Row>
      {:else}
        <Empty>{t('Browsers and chat apps are good candidates.', 'Tarayıcılar ve sohbet uygulamaları iyi adaylardır.')}</Empty>
      {/each}
    </Section>
  {/if}
</Page>

{#if picking}
  <Dialog title={t('Choose an app', 'Uygulama seç')} onclose={() => (picking = null)}>
    <div class="list">{#each apps as [name, path]}<button onclick={() => take(name, path)}><b>{name.replace(/\.exe$/i, '')}</b><span>{path}</span></button>{/each}</div>
  </Dialog>
{/if}

<style>
  .now { padding: 20px; }
  .big { display: flex; align-items: center; gap: 10px; font-size: 2.6rem; font-weight: 610; letter-spacing: -0.03em; line-height: 1.1; }
  .now p { color: var(--muted); margin: 4px 0 16px; }
  .level { height: 12px; border-radius: 6px; background: var(--raised); overflow: hidden; }
  .level i { display: block; height: 100%; border-radius: 6px; background: var(--text); transition: width 0.4s; }
  .level i.ac { background: var(--good); }
  .level i.low { background: var(--bad); }
  .gears { display: grid; grid-template-columns: repeat(auto-fit, minmax(148px, 1fr)); gap: 10px; padding: 14px 18px; }
  .gears button { display: flex; flex-direction: column; gap: 3px; padding: 13px 15px; border: 1px solid var(--line); border-radius: var(--r-s); text-align: left; }
  .gears button:hover { background: var(--hover); }
  .gears button[aria-checked='true'] { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
  .gears b { font-weight: 580; }
  .gears span { color: var(--muted); font-size: 0.88rem; min-height: 1.3em; }
  .chart { padding: 16px 18px 10px; }
  svg { display: block; width: 100%; height: 130px; }
  line { stroke: var(--line); vector-effect: non-scaling-stroke; }
  path { fill: none; stroke: var(--text); stroke-width: 2; stroke-linecap: round; vector-effect: non-scaling-stroke; }
  path.ac { stroke: var(--good); }
  .chart p { display: flex; justify-content: space-between; color: var(--faint); font-size: 0.82rem; padding-top: 6px; }
  .bar { width: 160px; height: 6px; border-radius: 3px; background: var(--raised); overflow: hidden; }
  .bar i { display: block; height: 100%; border-radius: 3px; background: var(--accent); }
  .value { min-width: 52px; text-align: right; color: var(--muted); }
  .list { display: flex; flex-direction: column; max-height: 50vh; overflow: auto; margin: 0 -10px; }
  .list button { display: flex; flex-direction: column; padding: 8px 10px; border-radius: var(--r-s); text-align: left; min-width: 0; }
  .list button:hover { background: var(--hover); }
  .list b { font-weight: 560; }
  .list span { color: var(--muted); font-size: 0.84rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 100%; }
</style>
