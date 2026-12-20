<!-- Müzikle ve ekranın rengiyle yanma. -->
<script lang="ts">
  import { on, run, t } from '$lib/app.svelte'
  import { Color, Row, Section, Seg, Slider, Toggle } from '$kit'
  import { percent, type LightsState, type Mode } from './types'
  let { s }: { s: LightsState } = $props()

  let meter = $state({ bpm: 0, sound: false, app: null as string | null })
  let seen = $state<string | null>(null)
  const hits = $state({ beat: 0, kick: 0, snare: 0 } as Record<string, number>)
  $effect(() => on('lights', 'meter', (v) => (meter = v)))
  $effect(() => on('lights', 'hit', (k: string) => (hits[k] = (hits[k] ?? 0) + 1)))
  $effect(() => on('lights', 'screen', (v) => (seen = v)))

  const music = (patch: Partial<LightsState['music']>) => run('lights', 'config', { music: { ...$state.snapshot(s.music), ...patch } })
  const screen = (patch: Partial<LightsState['screen']>) => run('lights', 'config', { screen: { ...$state.snapshot(s.screen), ...patch } })
  const heard = $derived.by(() => {
    if (s.music.only_music && !meter.app) return t('Waiting for a music app', 'Müzik uygulaması bekleniyor')
    if (!meter.sound) return t('It is quiet now', 'Şu an ses yok')
    const from = meter.app ? `${meter.app} · ` : ''
    return from + (meter.bpm ? t(`${meter.bpm} beats a minute`, `dakikada ${meter.bpm} vuruş`) : t('finding the beat…', 'tempo bulunuyor…'))
  })
</script>

<Section>
  <Row title={t('The light follows', 'Işık neyi izlesin')} sub={s.mode === 'music' ? t('It changes on the beat of what is playing', 'Çalan müziğin vuruşunda değişir') : s.mode === 'screen' ? t('It takes the colour of the main screen', 'Ana ekranın rengini alır') : t('Nothing; it stays as you set it', 'Hiçbir şeyi; ayarladığın gibi durur')}>
    <Seg
      label={t('The light follows', 'Işık neyi izlesin')}
      value={s.mode}
      options={[{ value: 'plain' as Mode, name: t('Nothing', 'Hiçbiri') }, { value: 'music', name: t('Music', 'Müzik') }, { value: 'screen', name: t('Screen', 'Ekran') }]}
      onchange={(mode) => run('lights', 'mode', { mode })}
    />
  </Row>
  {#if s.mode === 'music'}
    <Row title={heard}>
      {#each [['beat', t('Beat', 'Ritim')], ['kick', t('Bass', 'Bas')], ['snare', t('Snare', 'Trampet')]] as [k, name] (k)}
        <span class="hit">{#key hits[k]}<i class={{ lit: hits[k] }}></i>{/key}{name}</span>
      {/each}
    </Row>
  {:else if s.mode === 'screen'}
    <Row title={t('Colour now', 'Şu anki renk')}><span class="seen" style:background={seen ?? 'var(--off)'}></span></Row>
  {/if}
</Section>

<Section title={t('With the music', 'Müzikle')}>
  <Row title={t('Listen to', 'Dinlenen')}>
    <Seg label={t('Listen to', 'Dinlenen')} value={s.music.only_music} options={[{ value: false, name: t('Every sound', 'Her ses') }, { value: true, name: t('Music app', 'Müzik uygulaması') }]} onchange={(only_music) => music({ only_music })} />
  </Row>
  <Row title={t('On each beat', 'Her vuruşta')}>
    <Seg label={t('On each beat', 'Her vuruşta')} value={s.music.react} options={[{ value: 'colors' as const, name: t('Change colour', 'Renk değiştir') }, { value: 'flash', name: t('Flash', 'Yanıp sön') }]} onchange={(react) => music({ react })} />
  </Row>
  <Row title={s.music.react === 'colors' ? t('Bass and snare colours', 'Bas ve trampet rengi') : t('Colour', 'Renk')}>
    <Color label={t('Bass', 'Bas')} value={s.music.bass} oninput={(bass) => music({ bass })} />
    {#if s.music.react === 'colors'}<Color label={t('Snare', 'Trampet')} value={s.music.snare} oninput={(snare) => music({ snare })} />{/if}
  </Row>
  <Row title={t('Which beats', 'Hangi vuruşlar')} sub={s.music.source === 'beat' ? t('A steady pulse in time with the song; right on the beat', 'Şarkının temposunda düzenli; tam vuruşta değişir') : t('The drums themselves; livelier, a touch later', 'Davulun kendisi; daha canlı, azıcık geriden')}>
    <Seg label={t('Which beats', 'Hangi vuruşlar')} value={s.music.source} options={[{ value: 'drums' as const, name: t('Drums', 'Davul') }, { value: 'beat', name: t('Tempo', 'Tempo') }]} onchange={(source) => music({ source })} />
  </Row>
  <Row title={t('Sensitivity', 'Hassasiyet')} sub={t('Higher also catches soft drums', 'Arttıkça hafif vuruşları da yakalar')}>
    <Slider label={t('Sensitivity', 'Hassasiyet')} min={0.5} max={3} step={0.1} value={3.5 - s.music.threshold} text={percent((3 - s.music.threshold) / 2.5)} oninput={(v) => music({ threshold: 3.5 - v })} />
  </Row>
  <Row title={t('Delay', 'Gecikme')} sub={t('With Bluetooth headphones the sound comes late: raise it until the light matches', 'Bluetooth kulaklıkta ses geç gelir: ışık sese uyana kadar artır')}>
    <Slider label={t('Delay', 'Gecikme')} min={-300} max={400} step={10} value={s.music.delay} text={`${s.music.delay} ms`} oninput={(delay) => music({ delay })} />
  </Row>
</Section>

<Section title={t('With the screen', 'Ekranla')}>
  <Row title={t('Vividness', 'Canlılık')} sub={t('Low: the true average. High: the brightest colours stand out', 'Düşükte ekranın gerçek ortalaması, yüksekte en canlı renkler öne çıkar')}>
    <Slider label={t('Vividness', 'Canlılık')} value={s.screen.vivid} text={percent(s.screen.vivid)} oninput={(vivid) => screen({ vivid })} />
  </Row>
  <Row title={t('Softness', 'Yumuşaklık')} sub={t('How slowly it moves to the new colour', 'Yeni renge ne kadar yavaş geçsin')}>
    <Slider label={t('Softness', 'Yumuşaklık')} value={s.screen.smooth} text={percent(s.screen.smooth)} oninput={(smooth) => screen({ smooth })} />
  </Row>
  <Row title={t('Dim in dark scenes', 'Karanlık sahnede kısılsın')}><Toggle label={t('Dim in dark scenes', 'Karanlık sahnede kısılsın')} on={s.screen.dim} onchange={(dim) => screen({ dim })} /></Row>
</Section>

<style>
  .hit { display: inline-flex; align-items: center; gap: 7px; color: var(--muted); font-size: 0.89rem; margin-left: 10px; }
  i { width: 11px; height: 11px; border-radius: 50%; background: var(--off); }
  i.lit { animation: hit 0.35s ease-out; }
  @keyframes hit { from { background: var(--accent); transform: scale(1.5); } }
  .seen { width: 96px; height: 28px; border-radius: var(--r-s); transition: background 0.15s linear; }
</style>
