<script lang="ts">
  import { Lightbulb, MonitorPlay, Music, Plus, Power, TriangleAlert, X } from '@lucide/svelte'
  import { run, t } from '$lib/app.svelte'
  import type { ModuleInfo } from '$lib/types'
  import { Button, Dialog, Empty, Field, Note, Page, Row, Section, Seg, Slider } from '$kit'
  import Devices from './Devices.svelte'
  import Effects from './Effects.svelte'
  import Follow from './Follow.svelte'
  import Picker from './Picker.svelte'
  import Plan from './Plan.svelte'
  import { percent, type Look, type LightsState, type Scene } from './types'

  let { m }: { m: ModuleInfo } = $props()
  const s = $derived(m.state as LightsState)
  let tab = $state('light')

  /** Ayarlanan ışık; `null`: hepsi. */
  let target = $state<number | null>(null)
  const shown = $derived(s.lights.find((x) => x.address === target) ?? s.lights.find((x) => x.look.on) ?? s.lights[0])
  const down = $derived(s.lights.filter((x) => x.state !== 'connected'))

  // Sürüklerken değerler yerelde tutulur ve seyrek gönderilir; durum arkadan yetişir.
  let draft = $state<Partial<Look>>({})
  const look = $derived({ ...shown?.look, ...draft } as Look)
  let timer: ReturnType<typeof setTimeout> | undefined
  let clear: ReturnType<typeof setTimeout> | undefined
  let waiting: Partial<Look> = {}
  function set(patch: Partial<Look>) {
    draft = { ...draft, ...patch }
    waiting = { ...waiting, ...patch }
    clearTimeout(clear)
    timer ??= setTimeout(async () => {
      timer = undefined
      const look = waiting
      waiting = {}
      await run('lights', 'look', { address: target, look })
      clearTimeout(clear)
      clear = setTimeout(() => (draft = {}), 250)
    }, 60)
  }
  const color = (hex: string) => set({ color: hex, effect: 0, on: true })

  const basic = ['#ff2020', '#ff7a00', '#ffd000', '#20e040', '#00d8e0', '#1060ff', '#8a2bff', '#ff1a8c', '#ffb070', '#ffffff']
  const saveColor = () => run('lights', 'config', { colors: [...s.colors.filter((c) => c !== look.color), look.color] })
  const dropColor = (c: string) => run('lights', 'config', { colors: s.colors.filter((x) => x !== c) })

  let naming = $state<string | null>(null)
  async function saveScene() {
    if (!naming?.trim()) return
    await run('lights', 'scene_save', { address: target, name: naming })
    naming = null
  }
  const paint = (x: Scene) => (x.look.effect ? `linear-gradient(120deg, ${x.look.color}, color-mix(in oklab, ${x.look.color} 30%, #000) 55%, ${x.look.color})` : x.look.color)
  const current = (x: Scene) => s.mode === 'plain' && look.on && x.look.effect === look.effect && Math.abs(x.look.brightness - look.brightness) < 0.01 && (look.effect ? x.look.speed === look.speed : x.look.color === look.color)
</script>

<Page
  icon={Lightbulb}
  name={t('Lights', 'Işıklar')}
  bind:tab
  tabs={[
    { id: 'light', name: t('Light', 'Işık') },
    { id: 'effects', name: t('Effects', 'Efektler') },
    { id: 'follow', name: t('Follow', 'Takip') },
    { id: 'plan', name: t('Schedule', 'Zamanlama') },
    { id: 'devices', name: t('My lights', 'Işıklarım') },
  ]}
>
  {#if !s.lights.length && tab !== 'devices' && tab !== 'plan'}
    <Section>
      <Empty>
        {t('No light yet. Plug your light in and keep it near the computer; if its phone app is open, close it first.', 'Henüz ışık yok. Işığını prize tak ve bilgisayara yakın tut; telefondaki uygulaması açıksa önce kapat.')}
        {#snippet action()}<Button kind="primary" disabled={s.scanning} onclick={() => run('lights', 'find')}>{s.scanning ? t('Searching…', 'Aranıyor…') : t('Find my light', 'Işığımı bul')}</Button>{/snippet}
      </Empty>
    </Section>
  {:else}
    {#if down.length && tab !== 'devices' && tab !== 'plan'}
      <Note tone="warn" icon={TriangleAlert}>
        {down.map((x) => x.name).join(', ')}: {down.some((x) => x.state !== 'off') ? t('connecting…', 'bağlanılıyor…') : (down[0].error ?? t('not connected', 'bağlı değil'))}
        {#snippet end()}<Button disabled={down.every((x) => x.state !== 'off')} onclick={() => run('lights', 'connect')}>{t('Connect', 'Bağlan')}</Button>{/snippet}
      </Note>
    {/if}
    {#if s.lights.length > 1 && (tab === 'light' || tab === 'effects')}
      <div><Seg label={t('Which light', 'Hangi ışık')} value={target} options={[{ value: null, name: t('All', 'Hepsi') }, ...s.lights.map((x) => ({ value: x.address, name: x.name }))]} onchange={(v) => (target = v)} /></div>
    {/if}

    {#if tab === 'light'}
      <Section>
        {#if s.mode === 'plain'}
          <Picker value={look.color} dim={!look.on || !!look.effect} oninput={color} />
        {:else}
          <Row icon={s.mode === 'music' ? Music : MonitorPlay} title={s.mode === 'music' ? t('Following the music', 'Müzikle yanıyor') : t('Following the screen', 'Ekranı izliyor')} sub={t('Picking a colour or a scene ends it', 'Renk ya da sahne seçince biter')}>
            <Button onclick={() => run('lights', 'mode', { mode: 'plain' })}>{t('Back to plain colour', 'Düz renge dön')}</Button>
          </Row>
        {/if}
        <div class="swatches">
          {#each basic as c (c)}<button class={{ now: look.color === c && !look.effect && s.mode === 'plain' }} style:background={c} aria-label={c} onclick={() => color(c)}></button>{/each}
          {#if s.colors.length}<i></i>{/if}
          {#each s.colors as c (c)}
            <span class="own">
              <button class={{ now: look.color === c && !look.effect }} style:background={c} aria-label={c} onclick={() => color(c)}></button>
              <button class="x" aria-label={t(`Remove ${c}`, `${c} rengini sil`)} onclick={() => dropColor(c)}><X size={11} strokeWidth={2.5} /></button>
            </span>
          {/each}
          {#if !look.effect && !basic.includes(look.color) && !s.colors.includes(look.color)}<button class="add" title={t('Keep this colour', 'Bu rengi sakla')} aria-label={t('Keep this colour', 'Bu rengi sakla')} onclick={saveColor}><Plus size={16} /></button>{/if}
        </div>
        <div class="bar">
          <button class={['power', { on: look.on }]} aria-pressed={look.on} onclick={() => set({ on: !look.on })}><Power size={18} strokeWidth={2.2} />{look.on ? t('On', 'Açık') : t('Off', 'Kapalı')}</button>
          <Slider wide label={t('Brightness', 'Parlaklık')} min={0.01} value={look.brightness} text={percent(look.brightness)} oninput={(brightness) => set({ brightness, on: true })} />
        </div>
      </Section>

      <Section title={t('Scenes', 'Sahneler')} plain>
        {#snippet end()}<Button icon={Plus} onclick={() => (naming = '')}>{t('Save this look', 'Bu hâli sakla')}</Button>{/snippet}
        <div class="scenes">
          {#each s.scenes as x (x.id)}
            <div class={['scene', { now: current(x) }]}>
              <button onclick={() => run('lights', 'scene', { address: target, id: x.id })}>
                <b style:background={paint(x)} style:opacity={0.35 + 0.65 * x.look.brightness}></b>
                <span>{t(x.name.en, x.name.tr)}</span>
              </button>
              {#if x.own}<button class="x" aria-label={t(`Delete ${x.name.en}`, `${x.name.tr} sahnesini sil`)} onclick={() => run('lights', 'scene_remove', { id: x.id })}><X size={13} strokeWidth={2.2} /></button>{/if}
            </div>
          {/each}
        </div>
      </Section>
    {:else if tab === 'effects'}
      <Effects {s} {look} {set} />
    {:else if tab === 'follow'}
      <Follow {s} />
    {:else if tab === 'plan'}
      <Plan {s} />
    {:else}
      <Devices {s} />
    {/if}
  {/if}
</Page>

{#if naming !== null}
  <Dialog title={t('Save as a scene', 'Sahne olarak sakla')} onclose={() => (naming = null)}>
    <Field wide label={t('Name', 'Ad')} placeholder={t('Evening', 'Akşam')} bind:value={naming} onenter={saveScene} />
    {#snippet foot()}<Button kind="primary" disabled={!naming?.trim()} onclick={saveScene}>{t('Save', 'Sakla')}</Button>{/snippet}
  </Dialog>
{/if}

<style>
  .swatches { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; padding: 14px 16px; }
  .swatches button { width: 30px; height: 30px; border-radius: 50%; box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.15); display: grid; place-items: center; transition: transform var(--fast); }
  .swatches button:hover { transform: scale(1.1); }
  .swatches .now { outline: 2px solid var(--text); outline-offset: 2px; }
  .swatches i { width: 1px; height: 20px; background: var(--line); margin: 0 2px; }
  .swatches .add { border: 1px dashed var(--faint); color: var(--muted); box-shadow: none; }
  .own { position: relative; display: flex; }
  .own .x { position: absolute; top: -5px; right: -5px; width: 17px; height: 17px; background: var(--float); border: 1px solid var(--line); opacity: 0; }
  .own:hover .x, .own .x:focus-visible { opacity: 1; }
  .bar { display: flex; align-items: center; gap: 18px; padding: 12px 16px; }
  .power { display: inline-flex; align-items: center; justify-content: center; gap: 9px; height: 2.5rem; min-width: 7rem; border-radius: var(--r-s); background: var(--raised); border: 1px solid var(--line); font-weight: 560; transition: background var(--fast), color var(--fast); }
  .power.on { background: var(--accent); color: var(--on-accent); border-color: transparent; }
  .scenes { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 10px; }
  .scene { position: relative; border-radius: var(--r); background: var(--surface); border: 1px solid var(--line); overflow: hidden; transition: border-color var(--fast); }
  .scene:hover { border-color: var(--faint); }
  .scene.now { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
  .scene > button:first-child { display: block; width: 100%; }
  .scene b { display: block; height: 44px; }
  .scene span { display: block; padding: 8px 12px 9px; font-weight: 510; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .scene .x { position: absolute; top: 6px; right: 6px; width: 24px; height: 24px; border-radius: 50%; display: grid; place-items: center; background: var(--float); color: var(--muted); opacity: 0; }
  .scene:hover .x, .scene .x:focus-visible { opacity: 1; }
</style>
