<script lang="ts">
  import { Circle, MousePointerClick, Plus, Trash2 } from '@lucide/svelte'
  import { run, t } from '$lib/app.svelte'
  import { pretty } from '$lib/keys'
  import type { ModuleInfo } from '$lib/types'
  import { Button, Dialog, Empty, Field, KeyInput, Note, Page, Row, Section, Seg, Slider, Toggle } from '$kit'

  type Kind = 'click' | 'wheel' | 'key' | 'record'
  interface Trigger {
    id: number
    name: string
    on: boolean
    key: string
    mode: 'hold' | 'toggle'
    kind: Kind
    button: 'left' | 'right' | 'middle'
    double: boolean
    up: boolean
    send: string
    steps: { wait: number }[]
    rate: number
    jitter: number
    press: number
    limit: number
    place: [number, number] | null
    app: string
  }
  interface State {
    config: { on: boolean; triggers: Trigger[] }
    errors: Record<number, string>
    running: Record<number, number>
    recording: boolean
  }
  let { m }: { m: ModuleInfo } = $props()
  const s = $derived(m.state as State)

  const blank: Trigger = { id: 0, name: '', on: true, key: '', mode: 'hold', kind: 'click', button: 'left', double: false, up: false, send: '', steps: [], rate: 10, jitter: 0, press: 0, limit: 0, place: null, app: '' }
  let x = $state<Trigger | null>(null)
  let apps = $state<string[]>([])
  function open(tr: Trigger) {
    x = $state.snapshot(tr) as Trigger
    run<string[]>('clicker', 'apps').then((a) => (apps = a ?? []))
  }
  async function save() {
    if ((await run('clicker', 'save', $state.snapshot(x))) !== undefined) x = null
  }

  const what = (c: Trigger) => {
    if (c.kind === 'wheel') return c.up ? t('wheel up', 'tekerlek yukarı') : t('wheel down', 'tekerlek aşağı')
    if (c.kind === 'key') return pretty(c.send).join(' + ')
    if (c.kind === 'record') return t('recording', 'kayıt')
    const b = { left: t('left click', 'sol tık'), right: t('right click', 'sağ tık'), middle: t('middle click', 'orta tık') }[c.button]
    return c.double ? t(`double ${b}`, `çift ${b}`) : b
  }
  const speed = (c: Trigger) => (c.kind === 'record' ? `${num(c.rate)}×` : t(`${num(c.rate)} per second`, `saniyede ${num(c.rate)}`))
  const num = (v: number) => String(Math.round(v * 10) / 10).replace('.', t('.', ','))
  const line = (c: Trigger) =>
    [what(c), speed(c), c.mode === 'hold' ? t('while held', 'basılı tuttukça') : t('press to start and stop', 'basınca başlar, basınca durur'), c.limit && t(`${c.limit} times`, `${c.limit} kez`), c.app].filter(Boolean).join(' · ')

  // Hız kaydırıcısı logaritmik: 0,5 ile 100 arası, yuvarlak değerlerle.
  const LOG = Math.log(200)
  const toRate = (v: number) => {
    const r = 0.5 * Math.exp(v * LOG)
    return r >= 10 ? Math.round(r) : Math.round(r * 2) / 2
  }
  const fromRate = (r: number) => Math.log(r / 0.5) / LOG

  async function record() {
    const steps = await run<Trigger['steps']>('clicker', 'record')
    if (x && steps?.length) x.steps = steps
  }
  async function pick() {
    const p = await run<[number, number] | null>('clicker', 'pick')
    if (x && p) x.place = p
  }
  const length = (st: Trigger['steps']) => num(st.reduce((a, b) => a + b.wait, 0) / 1000)
  const ready = $derived(!!x?.key && (x.kind !== 'key' || !!x.send) && (x.kind !== 'record' || !!x.steps.length))
</script>

<Page icon={MousePointerClick} name={t('Clicker', 'Tıklayıcı')}>
  <Section>
    <Row title={t('Triggers are live', 'Tetikler çalışsın')} sub={t('Off: the keys go back to what they normally do', 'Kapalıyken tuşlar eski işine döner')}>
      <Toggle label={t('Triggers are live', 'Tetikler çalışsın')} on={s.config.on} onchange={(on) => run('clicker', 'on', { on })} />
    </Row>
  </Section>
  <Section title={t('Triggers', 'Tetikler')}>
    {#snippet end()}<Button icon={Plus} onclick={() => open(blank)}>{t('Add a trigger', 'Tetik ekle')}</Button>{/snippet}
    {#each s.config.triggers as c (c.id)}
      <Row title={c.name || (c.key ? pretty(c.key).join(' + ') : t('No key', 'Tuş yok'))} sub={s.errors[c.id] ?? (c.name ? `${pretty(c.key).join(' + ')} · ${line(c)}` : line(c))} bad={!!s.errors[c.id]} active={c.id in s.running} onclick={() => open(c)}>
        {#if c.id in s.running}<span class="count num">{s.running[c.id]}</span>{/if}
        <Toggle label={c.name || c.key} on={c.on} onchange={(on) => run('clicker', 'save', { ...$state.snapshot(c), on })} />
      </Row>
    {:else}
      <Empty>{t('Add a key, and choose what it repeats.', 'Bir tuş ekle, neyi yineleyeceğini seç.')}</Empty>
    {/each}
  </Section>
</Page>

{#if x}
  <Dialog title={x.id ? t('Edit trigger', 'Tetiği düzenle') : t('New trigger', 'Yeni tetik')} onclose={() => (x = null)}>
    <div class="f"><span>{t('Key', 'Tuş')}</span><KeyInput mouse label={t('Trigger key', 'Tetik tuşu')} value={x.key} onchange={(v) => (x!.key = v)} /></div>
    {#if x.key.includes('Mouse')}<Note>{t('The mouse button keeps doing its own job too.', 'Fare düğmesi kendi işini de yapmaya devam eder.')}</Note>{/if}
    <div class="f">
      <span>{t('When', 'Nasıl')}</span>
      <Seg label={t('When', 'Nasıl')} value={x.mode} onchange={(v) => (x!.mode = v)} options={[{ value: 'hold', name: t('While held', 'Basılı tuttukça') }, { value: 'toggle', name: t('Press to start and stop', 'Basınca başlat, durdur') }]} />
    </div>
    <div class="f">
      <span>{t('Repeats', 'Yinelenen')}</span>
      <Seg label={t('Repeats', 'Yinelenen')} value={x.kind} onchange={(v) => { x!.kind = v; x!.rate = v === 'record' ? 1 : 10 }} options={[{ value: 'click', name: t('Click', 'Tıklama') }, { value: 'wheel', name: t('Wheel', 'Tekerlek') }, { value: 'key', name: t('Key', 'Tuş') }, { value: 'record', name: t('Recording', 'Kayıt') }]} />
    </div>
    {#if x.kind === 'click'}
      <div class="f">
        <span>{t('Button', 'Düğme')}</span>
        <div class="line">
          <Seg label={t('Button', 'Düğme')} value={x.button} onchange={(v) => (x!.button = v)} options={[{ value: 'left', name: t('Left', 'Sol') }, { value: 'middle', name: t('Middle', 'Orta') }, { value: 'right', name: t('Right', 'Sağ') }]} />
          <Seg label={t('Clicks', 'Tıklama')} value={x.double} onchange={(v) => (x!.double = v)} options={[{ value: false, name: t('Single', 'Tek') }, { value: true, name: t('Double', 'Çift') }]} />
        </div>
      </div>
    {:else if x.kind === 'wheel'}
      <div class="f"><span>{t('Direction', 'Yön')}</span><Seg label={t('Direction', 'Yön')} value={x.up} onchange={(v) => (x!.up = v)} options={[{ value: true, name: t('Up', 'Yukarı') }, { value: false, name: t('Down', 'Aşağı') }]} /></div>
    {:else if x.kind === 'key'}
      <div class="f"><span>{t('Presses', 'Bastığı')}</span><KeyInput label={t('Key to press', 'Basılacak tuş')} value={x.send} onchange={(v) => (x!.send = v)} /></div>
    {:else}
      <div class="f">
        <span>{t('Recording', 'Kayıt')}</span>
        <div class="line">
          <Button icon={Circle} disabled={s.recording} onclick={record}>{s.recording ? t('Press Esc to finish', 'Bitirmek için Esc') : x.steps.length ? t('Record again', 'Yeniden kaydet') : t('Record', 'Kaydet')}</Button>
          {#if x.steps.length}<small>{t(`${x.steps.length} steps, ${length(x.steps)} s`, `${x.steps.length} adım, ${length(x.steps)} sn`)}</small>{/if}
        </div>
      </div>
      <Note>{t('Every key and click is recorded until you press Esc. Do not type passwords meanwhile; the recording stays on this computer.', 'Esc’e basana kadar her tuş ve tıklama kaydedilir. Bu sırada parola yazma; kayıt bu bilgisayarda kalır.')}</Note>
    {/if}
    <div class="f">
      <span>{t('Speed', 'Hız')}</span>
      {#if x.kind === 'record'}
        <Slider label={t('Speed', 'Hız')} min={0.5} max={5} step={0.5} value={x.rate} text="{num(x.rate)}×" oninput={(v) => (x!.rate = v)} />
      {:else}
        <Slider label={t('Speed', 'Hız')} value={fromRate(x.rate)} text={t(`${num(x.rate)} / s`, `${num(x.rate)} / sn`)} oninput={(v) => (x!.rate = toRate(v))} />
      {/if}
    </div>
    {#if x.kind !== 'record'}
      <div class="f"><span>{t('Uneven', 'Düzensizlik')}</span><Slider label={t('Uneven', 'Düzensizlik')} max={0.8} step={0.05} value={x.jitter} text={x.jitter ? `±${t('', '%')}${Math.round(x.jitter * 100)}${t('%', '')}` : t('None', 'Yok')} oninput={(v) => (x!.jitter = v)} /></div>
    {/if}
    {#if x.kind === 'click' || x.kind === 'key'}
      <div class="f"><span>{t('Hold down', 'Basılı kal')}</span><Slider label={t('Hold down', 'Basılı kal')} max={500} step={10} value={x.press} text={x.press ? `${x.press} ms` : t('No', 'Hayır')} oninput={(v) => (x!.press = v)} /></div>
    {/if}
    <div class="f">
      <span>{t('Stops after', 'Durur')}</span>
      <div class="line"><Field type="number" label={t('How many times', 'Kaç kez')} placeholder={t('never', 'hiç')} value={x.limit ? String(x.limit) : ''} onchange={(v) => (x!.limit = Math.max(0, Math.round(Number(v) || 0)))} /><small>{t('times', 'kez sonra')}</small></div>
    </div>
    {#if x.kind === 'click'}
      <div class="f">
        <span>{t('Where', 'Yer')}</span>
        <div class="line">
          <Button disabled={s.recording} onclick={pick}>{s.recording ? t('Click the spot', 'Yere tıkla') : t('Pick a spot', 'Yer seç')}</Button>
          {#if x.place}<small class="num">{x.place[0]}, {x.place[1]}</small><Button kind="ghost" onclick={() => (x!.place = null)}>{t('Use the pointer', 'İmleci kullan')}</Button>{:else}<small>{t('where the pointer is', 'imlecin olduğu yer')}</small>{/if}
        </div>
      </div>
    {/if}
    <div class="f"><span>{t('Only in', 'Yalnızca')}</span><Field wide list={apps} label={t('App', 'Uygulama')} placeholder={t('every app', 'her uygulamada')} bind:value={x.app} /></div>
    <div class="f"><span>{t('Name', 'Ad')}</span><Field wide label={t('Name', 'Ad')} placeholder={t('Optional', 'İsteğe bağlı')} bind:value={x.name} /></div>
    {#snippet foot()}
      {#if x!.id}<Button kind="danger" icon={Trash2} onclick={async () => { await run('clicker', 'remove', { id: x!.id }); x = null }}>{t('Delete', 'Sil')}</Button>{/if}
      <Button onclick={() => (x = null)}>{t('Cancel', 'Vazgeç')}</Button>
      <Button kind="primary" disabled={!ready} onclick={save}>{t('Save', 'Kaydet')}</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .count { color: var(--good); font-weight: 600; }
  .f { display: grid; grid-template-columns: 96px 1fr; align-items: center; justify-items: start; gap: 12px; }
  .f > span { color: var(--muted); }
  .f > :global(input) { justify-self: stretch; }
  .line { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  small { color: var(--muted); font-size: 0.89rem; }
</style>
