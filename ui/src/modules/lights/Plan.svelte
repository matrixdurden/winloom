<!-- Zamanlama: yavaşça söndürme ve haftalık kurallar. -->
<script lang="ts">
  import { Moon, Plus, Sunrise, Trash2 } from '@lucide/svelte'
  import { run, t } from '$lib/app.svelte'
  import { Button, Dialog, Empty, Field, Row, Section, Seg, Select, Slider, Toggle } from '$kit'
  import { clock, dayNames, daysText, type Act, type LightsState, type Rule } from './types'
  let { s }: { s: LightsState } = $props()

  let rule = $state<Rule | null>(null)
  const save = (rules: Rule[]) => run('lights', 'config', { rules })
  const open = (r?: Rule) => (rule = r ? ($state.snapshot(r) as Rule) : { id: Math.max(0, ...s.rules.map((x) => x.id)) + 1, on: true, days: [true, true, true, true, true, true, true], when: 'time', minute: 1380, act: { kind: 'off' }, fade: 0 })
  async function keep() {
    if (!rule) return
    const r = $state.snapshot(rule) as Rule
    await save(s.rules.some((x) => x.id === r.id) ? s.rules.map((x) => (x.id === r.id ? r : x)) : [...s.rules, r])
    rule = null
  }
  async function remove() {
    await save(s.rules.filter((x) => x.id !== rule?.id))
    rule = null
  }

  // Yapılacak iş seçim kutusunda tek metin: "off", "scene:film".
  const acts = $derived([
    { value: 'on', name: t('Turn on', 'Işığı aç') },
    { value: 'off', name: t('Turn off', 'Işığı kapat') },
    ...s.scenes.map((x) => ({ value: `scene:${x.id}`, name: t(`Scene: ${x.name.en}`, `Sahne: ${x.name.tr}`) })),
    { value: 'music', name: t('Follow the music', 'Müzikle yan') },
    { value: 'screen', name: t('Follow the screen', 'Ekranı izle') },
  ])
  const actKey = (a: Act) => (a.kind === 'scene' ? `scene:${a.id}` : a.kind)
  const toAct = (v: string): Act => (v.startsWith('scene:') ? { kind: 'scene', id: v.slice(6) } : ({ kind: v } as Act))

  const whenText = (r: Rule) => {
    if (r.when === 'time') return clock(r.minute)
    const n = Math.abs(r.minute)
    if (!n) return r.when === 'sunset' ? t('At sunset', 'Gün batarken') : t('At sunrise', 'Gün doğarken')
    if (r.when === 'sunset') return r.minute < 0 ? t(`${n} min before sunset`, `Gün batımından ${n} dk önce`) : t(`${n} min after sunset`, `Gün batımından ${n} dk sonra`)
    return r.minute < 0 ? t(`${n} min before sunrise`, `Gün doğumundan ${n} dk önce`) : t(`${n} min after sunrise`, `Gün doğumundan ${n} dk sonra`)
  }
  const title = (r: Rule) => `${whenText(r)} · ${acts.find((a) => a.value === actKey(r.act))?.name ?? ''}`
  const fadeText = (r: Rule) => (r.fade ? t(`, over ${r.fade} min`, `, ${r.fade} dakikada yavaşça`) : '')
  const soon = $derived.by(() => {
    if (!s.next) return null
    const h = Math.floor(s.next.in / 60)
    const left = h >= 24 ? `${dayNames()[s.next.day]} ${clock(s.next.minute)}` : h ? t(`in ${h} h ${s.next.in % 60} min`, `${h} sa ${s.next.in % 60} dk sonra`) : t(`in ${s.next.in} min`, `${s.next.in} dk sonra`)
    return left
  })
  const sunny = $derived(s.rules.some((r) => r.when !== 'time') || (rule !== null && rule.when !== 'time'))
  const canFade = $derived(rule !== null && rule.act.kind !== 'music' && rule.act.kind !== 'screen')
  const days = (i: number) => rule && (rule.days = rule.days.map((d, j) => (j === i ? !d : d)))
</script>

<Section title={t('Sleep', 'Uyku')}>
  {#if s.fade}
    <Row icon={s.fade.up ? Sunrise : Moon} title={s.fade.up ? t('Brightening slowly', 'Yavaşça yanıyor') : t('Fading out', 'Yavaşça sönüyor')} sub={t(`About ${Math.ceil(s.fade.left / 60)} minutes left`, `Yaklaşık ${Math.ceil(s.fade.left / 60)} dakika kaldı`)}>
      <Button onclick={() => run('lights', 'sleep_stop')}>{t('Stop', 'Durdur')}</Button>
    </Row>
  {:else}
    <Row icon={Moon} title={t('Fade out, then turn off', 'Yavaşça söndür')} sub={t('The light dims bit by bit and goes off at the end', 'Işık azar azar kısılır, sonunda kapanır')}>
      {#each [15, 30, 60] as n (n)}<Button disabled={!s.lights.length} onclick={() => run('lights', 'sleep', { minutes: n })}>{t(`${n} min`, `${n} dk`)}</Button>{/each}
    </Row>
  {/if}
</Section>

<Section title={t('Weekly', 'Haftalık')}>
  {#snippet end()}<Button icon={Plus} onclick={() => open()}>{t('Add a time', 'Saat ekle')}</Button>{/snippet}
  {#if s.rules.length}
    <Row title={t('Schedule is on', 'Zamanlama açık')} sub={soon ? t(`Next: ${soon}`, `Sıradaki: ${soon}`) : undefined}><Toggle label={t('Schedule is on', 'Zamanlama açık')} on={s.plan} onchange={(plan) => run('lights', 'config', { plan })} /></Row>
    {#each [...s.rules].sort((a, b) => a.minute - b.minute) as r (r.id)}
      <Row title={title(r)} sub={daysText(r.days) + fadeText(r)} onclick={() => open(r)} active={s.plan && s.next?.rule === r.id}>
        <Toggle label={title(r)} on={r.on} disabled={!s.plan} onchange={(on) => save(s.rules.map((x) => (x.id === r.id ? { ...x, on } : x)))} />
      </Row>
    {/each}
  {:else}
    <Empty>{t('Nothing yet. For example: a warm light at sunset, off at 23:00 on weekdays.', 'Henüz bir şey yok. Örneğin: gün batarken sıcak ışık, hafta içi 23:00’te kapansın.')}</Empty>
  {/if}
</Section>

{#if sunny}
  <Section title={t('Sun', 'Güneş')}>
    <Row title={s.sun ? t(`Today: sunrise ${clock(s.sun[0])}, sunset ${clock(s.sun[1])}`, `Bugün: doğuş ${clock(s.sun[0])}, batış ${clock(s.sun[1])}`) : t('Place not known yet', 'Yer henüz bilinmiyor')} sub={t('Left empty, the place is found from your internet connection', 'Boş bırakırsan yer internet bağlantından bulunur')}>
      <Field label={t('Place', 'Yer')} placeholder="41.01, 28.97" value={s.place} onchange={(place) => run('lights', 'config', { place: place.trim() })} />
    </Row>
  </Section>
{/if}

{#if rule}
  <Dialog title={t('When and what', 'Ne zaman, ne olsun')} onclose={() => (rule = null)}>
    <Select label={t('What to do', 'Ne olsun')} options={acts} value={actKey(rule.act)} onchange={(v) => rule && (rule.act = toAct(v))} />
    <div class="line">
      <Seg label={t('When', 'Ne zaman')} value={rule.when} options={[{ value: 'time' as const, name: t('At a time', 'Saatte') }, { value: 'sunset', name: t('Sunset', 'Gün batımı') }, { value: 'sunrise', name: t('Sunrise', 'Gün doğumu') }]} onchange={(when) => rule && ((rule.when = when), (rule.minute = when === 'time' ? 1380 : 0))} />
      {#if rule.when === 'time'}
        <Field type="time" label={t('Time', 'Saat')} value={clock(rule.minute)} onchange={(v) => { const [h, m] = v.split(':').map(Number); if (rule && Number.isFinite(h + m)) rule.minute = h * 60 + m }} />
      {/if}
    </div>
    {#if rule.when !== 'time'}<Slider wide label={t('Shift', 'Kaydır')} min={-120} max={120} step={5} value={rule.minute} text={rule.minute ? t(`${rule.minute} min`, `${rule.minute} dk`) : t('exactly', 'tam o an')} oninput={(v) => rule && (rule.minute = v)} />{/if}
    <div class="days">
      {#each dayNames() as d, i (d)}<button aria-pressed={rule.days[i]} onclick={() => days(i)}>{d}</button>{/each}
    </div>
    {#if canFade}
      <label>{t('Slowly', 'Yavaşça')}<Slider wide label={t('Slowly', 'Yavaşça')} min={0} max={60} step={5} value={rule.fade} text={rule.fade ? t(`${rule.fade} min`, `${rule.fade} dk`) : t('at once', 'hemen')} oninput={(v) => rule && (rule.fade = v)} /></label>
    {/if}
    {#snippet foot()}
      {#if s.rules.some((x) => x.id === rule?.id)}<Button kind="danger" icon={Trash2} onclick={remove}>{t('Delete', 'Sil')}</Button>{/if}
      <Button kind="primary" disabled={!rule?.days.some(Boolean)} onclick={keep}>{t('Save', 'Kaydet')}</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .line { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; }
  .days { display: grid; grid-template-columns: repeat(7, 1fr); gap: 6px; }
  .days button { height: 2.2rem; border-radius: var(--r-s); text-align: center; background: var(--raised); border: 1px solid var(--line); color: var(--muted); font-size: 0.9rem; }
  .days button[aria-pressed='true'] { background: var(--accent); color: var(--on-accent); border-color: transparent; font-weight: 560; }
  label { display: flex; align-items: center; gap: 16px; color: var(--muted); }
</style>
