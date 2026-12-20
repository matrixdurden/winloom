<script lang="ts">
  import { Mic, MicOff, Trash2 } from '@lucide/svelte'
  import { call, run, t, toast } from '$lib/app.svelte'
  import { Drafts } from '$lib/drafts.svelte'
  import { Button, Field, KeyInput, Row, Section, Seg, Select, Slider, Toggle } from '$kit'
  import { CLIP, STOP, type BoardState, type Config } from './types'
  let { s }: { s: BoardState } = $props()
  const c = $derived(s.config)
  const drafts = new Drafts()
  const config = (patch: Partial<Config>) => run('soundboard', 'config', patch)
  const slide = (key: 'mic' | 'ear' | 'seconds') => (v: number) => drafts.set(key, v, (v) => call('soundboard', 'config', { [key]: v }).catch((e) => toast(String(e), true)))
  const bind = (id: number) => (key: string) => run('soundboard', 'key', { id, key })

  const mic = $derived.by(() => {
    if (s.mic.busy) return t('Windows sound restarts; this takes a few seconds', 'Windows’un sesi yeniden başlıyor; birkaç saniye sürer')
    if (s.mic.link === 'missing') return t('Plug in a microphone first', 'Önce bir mikrofon tak')
    if (s.mic.link === 'attached') return s.mic.active ? t('Connected, an app is listening now', 'Bağlı, şu an bir uygulama dinliyor') : t('Connected', 'Bağlı')
    return s.mic.installed ? t('Not connected yet', 'Henüz bağlı değil') : t('A small effect is added to Windows sound. Windows asks for permission once; sound stops for a moment.', 'Windows’un sesine küçük bir efekt eklenir. Windows bir kez izin ister; ses bir an kesilir.')
  })
  const ways: Record<string, string> = $derived({ default: t('ordinary apps', 'sıradan uygulamalar'), calls: t('call apps', 'arama uygulamaları'), raw: t('apps that take the raw sound', 'ham ses alan uygulamalar') })
  async function test() {
    const failed = await run<string[]>('soundboard', 'test')
    if (!failed) return
    if (failed.length) toast(t(`Does not reach: ${failed.map((f) => ways[f]).join(', ')}`, `Ulaşmıyor: ${failed.map((f) => ways[f]).join(', ')}`), true)
    else toast(t('Works: the sound came back from the microphone', 'Çalışıyor: ses mikrofondan geri geldi'))
  }
  // Basılı tutulacak şey tek tuştur.
  const talk = (key: string) => void (key.split(/\+(?!$)/).length > 1 ? toast(t('Choose a single key', 'Tek bir tuş seç'), true) : config({ talk_key: key }))
</script>

<Section title={t('Microphone', 'Mikrofon')}>
  <Row icon={s.mic.link === 'attached' ? Mic : MicOff} title={s.mic.name || t('No microphone', 'Mikrofon yok')} sub={mic}>
    {#if s.mic.link === 'attached'}
      {#if !s.mic.current}<Button disabled={s.mic.busy} onclick={() => run('soundboard', 'connect')}>{t('Update', 'Güncelle')}</Button>{/if}
      <Button disabled={s.mic.busy} onclick={test}>{t('Test', 'Dene')}</Button>
    {:else if s.mic.link === 'detached'}
      <Button kind="primary" disabled={s.mic.busy} onclick={() => run('soundboard', 'connect')}>{t('Connect', 'Bağla')}</Button>
    {/if}
    {#if s.mic.installed}<Button kind="danger" disabled={s.mic.busy} onclick={() => run('soundboard', 'remove')}>{t('Remove', 'Kaldır')}</Button>{/if}
  </Row>
  <Row title={t('Microphone level', 'Mikrofon düzeyi')} sub={t('How loud the others hear your sounds', 'Karşı tarafın sesleri ne kadar yüksek duyacağı')}>
    {const v = $derived(drafts.get('mic', c.mic))}
    <Slider label={t('Microphone level', 'Mikrofon düzeyi')} value={v} max={100} step={1} text={`%${v}`} oninput={slide('mic')} />
  </Row>
  <Row title={t('Push-to-talk key', 'Bas-konuş tuşu')} sub={t('Held down while a sound plays, for games and apps that only listen then', 'Ses çalarken basılı tutulur; yalnızca tuşa basınca dinleyen oyun ve uygulamalar için')}>
    <KeyInput label={t('Push-to-talk key', 'Bas-konuş tuşu')} value={c.talk_key} onchange={talk} />
  </Row>
</Section>

<Section title={t('What you hear', 'Senin duyduğun')}>
  <Row title={t('Hear the sounds yourself', 'Sesleri kendin de duy')}><Toggle label={t('Hear the sounds yourself', 'Sesleri kendin de duy')} on={c.hear} onchange={(hear) => config({ hear })} /></Row>
  {#if c.hear}
    <Row title={t('Level', 'Düzey')}>
      {const v = $derived(drafts.get('ear', c.ear))}
      <Slider label={t('Level', 'Düzey')} value={v} max={100} step={1} text={`%${v}`} oninput={slide('ear')} />
    </Row>
    <Row title={t('Output', 'Çıkış')}>
      <Select label={t('Output', 'Çıkış')} value={s.outputs.some(([id]) => id === c.device) ? c.device : ''} options={[{ value: '', name: t('Default output', 'Varsayılan çıkış') }, ...s.outputs.map(([value, name]) => ({ value, name }))]} onchange={(device) => config({ device })} />
    </Row>
  {/if}
</Section>

<Section title={t('Playing', 'Çalma')}>
  <Row title={t('Pressing a playing sound', 'Çalan sese yeniden basınca')}>
    <Seg label={t('Pressing a playing sound', 'Çalan sese yeniden basınca')} value={c.again} options={[{ value: 'stop', name: t('Stops', 'Durur') }, { value: 'restart', name: t('Starts over', 'Baştan başlar') }, { value: 'overlap', name: t('Plays on top', 'Üstüne çalar') }]} onchange={(again) => config({ again })} />
  </Row>
  <Row title={t('Sounds can play together', 'Sesler birlikte çalabilir')} sub={t('When off, a new sound stops the one before', 'Kapalıyken yeni ses öncekini keser')}><Toggle label={t('Sounds can play together', 'Sesler birlikte çalabilir')} on={c.together} onchange={(together) => config({ together })} /></Row>
  <Row title={t('Same loudness for all', 'Hepsi aynı yükseklikte')} sub={t('Quiet sounds are raised, loud ones lowered', 'Kısık sesler yükselir, yüksek olanlar kısılır')}><Toggle label={t('Same loudness for all', 'Hepsi aynı yükseklikte')} on={c.level} onchange={(level) => config({ level })} /></Row>
  <Row title={t('Stop all', 'Hepsini durdur')} sub={s.errors[STOP]} bad={!!s.errors[STOP]}><KeyInput label={t('Stop all', 'Hepsini durdur')} value={c.stop_key} error={s.errors[STOP] ?? null} onchange={bind(STOP)} /></Row>
</Section>

<Section title={t('Last seconds', 'Son saniyeler')}>
  <Row title={t('Remember what just played', 'Az önce çalanı hatırla')} sub={t('One key turns what this computer just played into a sound. It stays in memory until you save it.', 'Tek tuşla, bilgisayarda az önce çalan bir sese dönüşür. Sen kaydedene dek yalnızca bellekte durur.')}><Toggle label={t('Remember what just played', 'Az önce çalanı hatırla')} on={c.clip} onchange={(clip) => config({ clip })} /></Row>
  {#if c.clip}
    <Row title={t('Length', 'Süre')}>
      {const v = $derived(drafts.get('seconds', c.seconds))}
      <Slider label={t('Length', 'Süre')} value={v} min={5} max={60} step={5} text={t(`${v} s`, `${v} sn`)} oninput={slide('seconds')} />
    </Row>
    <Row title={t('Shortcut', 'Kısayol')} sub={s.errors[CLIP]} bad={!!s.errors[CLIP]}><KeyInput label={t('Last seconds', 'Son saniyeler')} value={c.clip_key} error={s.errors[CLIP] ?? null} onchange={bind(CLIP)} /></Row>
  {/if}
</Section>

{#if c.categories.length}
  <Section title={t('Categories', 'Kategoriler')}>
    {#each c.categories as name (name)}
      {const n = $derived(c.sounds.filter((x) => x.category === name).length)}
      <Row title={name} sub={t(`${n} sounds`, `${n} ses`)}>
        <Field label={t(`New name for ${name}`, `${name}: yeni ad`)} value={name} onchange={(to) => to.trim() && to.trim() !== name && run('soundboard', 'category', { name, to })} />
        <Button kind="ghost" icon={Trash2} label={t(`Delete ${name}; its sounds stay`, `${name}: sil, sesleri kalır`)} onclick={() => run('soundboard', 'category', { name, to: '' })} />
      </Row>
    {/each}
  </Section>
{/if}
<Section title={t('Files', 'Dosyalar')}>
  <Row title={t('Sounds folder', 'Seslerin klasörü')} sub={t('Every added sound is copied here', 'Eklenen her ses buraya kopyalanır')}><Button onclick={() => run('soundboard', 'folder')}>{t('Open', 'Aç')}</Button></Row>
</Section>
