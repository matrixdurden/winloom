<!-- Kendi shader'ını yazmak, Shadertoy'daki gibi: üstte geçişler, altta kanallar, yanda canlı önizleme. -->
<script lang="ts">
  import { Circle, Maximize, Pause, Play, RotateCcw, Square, Volume2, VolumeX, X } from '@lucide/svelte'
  import { untrack } from 'svelte'
  import { fade } from 'svelte/transition'
  import { call, run, t, toast } from '$lib/app.svelte'
  import { Button, Field, Note, Row, Section, Select } from '$kit'
  import Channels from './Channels.svelte'
  import Layer from './Layer.svelte'
  import Params from './Params.svelte'
  import Slot from './Slot.svelte'
  import type { Engine } from './engine'
  import { demoFeed } from './feed'
  import { defaultChannel, filled, join, ownChannels, parse, setChannel, split, type Channel, type Param, type Section as Part, type SectionId, type ShaderError, type Values } from './format'
  import { highlight } from './highlight'
  import type { WallpaperState } from './list'
  import { templates } from './templates'

  let { s, open, choose }: { s: WallpaperState; open: { id: string | null; code: string } | null; choose: (id: string) => void } = $props()

  let id = $state<string | null>(null)
  let name = $state('')
  let parts = $state.raw<Part[]>(split(templates[0].code))
  let tab = $state<SectionId>('image')
  let dirty = $state(false)
  const code = $derived(join(parts))
  /** Bölümlerin dosyadaki yerleri; hata satırları dosyaya göredir. */
  const placed = $derived(split(code))
  const part = $derived(parts.find((p) => p.id === tab) ?? parts.at(-1)!)
  const ids = $derived(parts.map((p) => p.id))

  /** Önizlenen hâli: yazmaya ara verince yenilenir. */
  let shown = $state.raw(templates[0].code)
  /** Son çalışan kod: hatalıyken önizlemede o kalır. */
  let good = templates[0].code
  let values = $state<Values>({})
  let error = $state.raw<ShaderError | null>(null)
  let trouble = $state('')
  let params = $state.raw<Param[]>(parse(templates[0].code).params)

  function put(next: { id: string | null; name: string; code: string }) {
    ;({ id, name } = next)
    parts = split(next.code)
    tab = 'image'
    kept.clear()
    values = {}
    dirty = false
    clock.t = 0
    show()
  }
  function show() {
    clearTimeout(timer)
    error = null
    trouble = ''
    // Bölüm başlıklarıyla yapıştırılan kod sekmelerine ayrılır.
    if (placed.length !== parts.length) {
      parts = placed
      if (!parts.some((p) => p.id === tab)) tab = 'image'
    }
    try {
      params = parse(code).params
    } catch {
      // Hatayı önizleme söyler.
    }
    shown = code
  }
  $effect(() => {
    const o = open
    if (o) untrack(() => put({ id: o.id, name: o.id?.slice(4) ?? '', code: o.code }))
  })
  let timer: ReturnType<typeof setTimeout> | undefined
  function write(next: string) {
    parts = parts.map((p) => (p.id === part.id ? { ...p, code: next } : p))
    dirty = true
  }
  function type(v: string) {
    write(v)
    clearTimeout(timer)
    timer = setTimeout(show, 450)
  }
  async function load(x: string) {
    const c = await run<string>('wallpaper', 'shader', { id: x })
    if (c !== undefined) put({ id: x, name: x.slice(4), code: c })
  }
  async function save(use: boolean) {
    if (!name.trim()) return
    try {
      id = await call<string>('wallpaper', 'shader_save', { id, name, code })
    } catch (e) {
      return toast(String(e), true)
    }
    dirty = false
    if (use) choose(id)
    toast(use ? t('Saved and on the desktop', 'Kaydedildi, masaüstünde') : t('Saved', 'Kaydedildi'))
  }

  // --- Geçişler ---
  const order: SectionId[] = ['head', 'common', 'A', 'B', 'C', 'D', 'cube', 'image', 'sound']
  const label = (x: SectionId) => (x === 'head' ? t('Settings', 'Ayarlar') : x === 'cube' ? 'Cube A' : x.length === 1 ? `Buf ${x}` : x[0].toUpperCase() + x.slice(1))
  const fresh = (x: SectionId) =>
    x === 'common'
      ? '// Her geçişin önüne eklenir: ortak işlevler.\n'
      : x === 'cube'
        ? 'void mainCubemap(out vec4 fragColor, in vec2 fragCoord, in vec3 rayOri, in vec3 rayDir) {\n    fragColor = vec4(0.5 + 0.5 * rayDir, 1.0);\n}\n'
        : x === 'sound'
          ? 'vec2 mainSound(in int samp, float time) {\n    return vec2(sin(6.2831 * 440.0 * time) * exp(-3.0 * fract(time)));\n}\n'
          : `void mainImage(out vec4 fragColor, in vec2 fragCoord) {\n    vec4 before = texelFetch(iChannel${'ABCD'.indexOf(x)}, ivec2(fragCoord), 0);\n    fragColor = before;\n}\n`
  /** Kaldırılan geçiş yeniden eklenince kodu geri gelir. */
  const kept = new Map<SectionId, string>()
  function add(x: SectionId) {
    parts = [...parts, { id: x, code: kept.get(x) ?? fresh(x), line: 0 }].sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id))
    tab = x
    dirty = true
    show()
  }
  function drop(x: SectionId) {
    kept.set(x, parts.find((p) => p.id === x)!.code)
    parts = parts.filter((p) => p.id !== x)
    tab = 'image'
    dirty = true
    show()
  }

  // --- Kanallar ---
  let picking = $state<number | null>(null)
  const slots = $derived.by((): Channel[] | null => {
    if (tab === 'head' || tab === 'common') return null
    const own = ownChannels(part.code)
    const all = ownChannels(parts.find((p) => p.id === 'head')?.code ?? '')
    return [0, 1, 2, 3].map((n) => own[n] ?? all[n] ?? defaultChannel(n, ids))
  })
  const used = (n: number) => new RegExp(`^(?!\\s*//).*\\biChannel${n}\\b`, 'm').test(`${parts.find((p) => p.id === 'common')?.code ?? ''}\n${part.code}`)
  function plug(n: number, c: Channel) {
    write(setChannel(part.code, n, c))
    show()
  }

  // --- Yazı alanı ---
  const lines = $derived(part.code.split('\n').length)
  const wrong = $derived.by(() => {
    if (!error?.line) return null
    const at = placed.findLast((p) => p.line <= error!.line) ?? placed[0]
    return { id: at.id, line: error.line - at.line + 1 }
  })
  let area = $state<HTMLTextAreaElement>()
  let [top, left] = $state([0, 0])
  function key(e: KeyboardEvent) {
    if (e.key === 's' && e.ctrlKey) {
      e.preventDefault()
      save(false)
    }
    if (e.key === 'Enter' && (e.altKey || e.ctrlKey)) {
      e.preventDefault()
      show()
    }
    if (e.key !== 'Tab' || e.shiftKey) return
    e.preventDefault()
    document.execCommand('insertText', false, '    ')
  }
  function go() {
    if (!wrong) return
    const { id, line } = wrong
    tab = id
    requestAnimationFrame(() => {
      if (!area) return
      const rows = part.code.split('\n')
      const at = rows.slice(0, line - 1).join('\n').length + (line > 1 ? 1 : 0)
      area.focus()
      area.setSelectionRange(at, at + (rows[line - 1]?.length ?? 0))
      area.scrollTop = Math.max(0, (line - 6) * 19)
    })
  }

  // --- Önizleme ---
  let box = $state<HTMLElement>()
  let hand = { mouse: null as [number, number] | null, down: false, keys: new Set<number>() }
  const feed = demoFeed(() => hand)
  const move = (e: PointerEvent) => {
    const r = box!.getBoundingClientRect()
    hand.mouse = [e.clientX - r.left, e.clientY - r.top]
  }
  function press(e: KeyboardEvent, on: boolean) {
    if (e.key === 'Tab' || (e.key === 'Escape' && on)) return
    e.preventDefault()
    on ? hand.keys.add(e.keyCode) : hand.keys.delete(e.keyCode)
  }
  let playing = $state(true)
  /** Yeniden derlenince zaman kaldığı yerden sürer. */
  const clock = { t: 0 }
  let turn = $state(0)
  let info = $state({ time: 0, fps: 0, size: '' })
  let [frames, since] = [0, 0]
  function frame(e: Engine) {
    clock.t = e.time
    frames++
    const now = performance.now()
    if (now - since < 400) return
    info = { time: e.time, fps: since ? Math.round((frames * 1000) / (now - since)) : 0, size: e.size.join('×') }
    ;[frames, since] = [0, now]
  }
  function restart() {
    clock.t = 0
    turn++
  }
  const loud = $derived(params.some((p) => p.id === 'volume'))
  const on = $derived(!!filled(params, values).volume)

  let film = $state.raw<MediaRecorder | null>(null)
  function record() {
    if (film) return film.stop()
    const c = box?.querySelector('canvas:last-of-type') as HTMLCanvasElement | null
    if (!c) return
    const r = new MediaRecorder(c.captureStream(60), { videoBitsPerSecond: 24e6 })
    const chunks: Blob[] = []
    r.ondataavailable = (e) => chunks.push(e.data)
    r.onstop = () => {
      film = null
      const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob(chunks, { type: r.mimeType })), download: `${name.trim() || 'shader'}.webm` })
      a.click()
      setTimeout(() => URL.revokeObjectURL(a.href), 60000)
      toast(t('The recording is in your Downloads folder', 'Kayıt İndirilenler klasöründe'))
    }
    r.start()
    film = r
  }
</script>

<div class="mine">
  <Select label={t('Start from an example', 'Bir örnekten başla')} value={-1 as number} options={[{ value: -1, name: t('New…', 'Yeni…') }, ...templates.map((x, i) => ({ value: i, name: t(x.name.en, x.name.tr) }))]} onchange={(i) => i >= 0 && put({ id: null, name: '', code: templates[i].code })} />
  {#each s.own as x (x.id)}<Button kind={id === x.id ? 'primary' : 'normal'} onclick={() => load(x.id)}>{x.name}</Button>{/each}
</div>

<Section>
  <div class="tabs" role="tablist" aria-label={t('Passes', 'Geçişler')}>
    {#each parts as p (p.id)}
      <span class={{ on: p.id === part.id, bad: wrong?.id === p.id }}>
        <button role="tab" aria-selected={p.id === part.id} onclick={() => (tab = p.id)}>{label(p.id)}</button>
        {#if p.id !== 'image' && p.id !== 'head'}<button class="x" title={t('Remove', 'Kaldır')} aria-label={t(`Remove ${label(p.id)}`, `${label(p.id)}: kaldır`)} onclick={() => drop(p.id)}><X size={12} /></button>{/if}
      </span>
    {/each}
    <Select label={t('Add a pass', 'Geçiş ekle')} value={'' as SectionId | ''} options={[{ value: '' as const, name: t('+ Pass', '+ Geçiş') }, ...order.filter((x) => x !== 'head' && !ids.includes(x)).map((value) => ({ value, name: label(value) }))]} onchange={(x) => x && add(x)} />
  </div>
  <div class="split">
    <div class="code">
      <div class="gutter" aria-hidden="true"><div style:transform="translateY({-top}px)">{#each { length: lines } as _, i}<span class={{ bad: wrong?.id === part.id && wrong.line === i + 1 }}>{i + 1}</span>{/each}</div></div>
      <div class="paper">
        <pre aria-hidden="true" style:transform="translate({-left}px, {-top}px)">{@html highlight(part.code)}</pre>
        {#key part.id}<textarea bind:this={area} value={part.code} aria-label={t('Shader code', 'Shader kodu')} spellcheck="false" wrap="off" onscroll={(e) => ([top, left] = [e.currentTarget.scrollTop, e.currentTarget.scrollLeft])} oninput={(e) => type(e.currentTarget.value)} onkeydown={key}></textarea>{/key}
      </div>
    </div>
    <div class="side">
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div class="view" bind:this={box} role="application" aria-label={t('Preview', 'Önizleme')} tabindex="0" onpointermove={move} onpointerdown={(e) => (move(e), (hand.down = true), e.currentTarget.setPointerCapture(e.pointerId))} onpointerup={() => (hand.down = false)} onpointerleave={() => (hand.mouse = null)} onkeydown={(e) => press(e, true)} onkeyup={(e) => press(e, false)} onblur={() => hand.keys.clear()}>
        {#key `${turn}/${shown}`}
          <div class="layer" out:fade={{ delay: 500, duration: 200 }}>
            <Layer id="own:" {s} code={shown} {values} fps={60} run={playing ? 'on' : 'still'} from={clock.t} inputs={feed} onframe={frame} ontrouble={(x) => (trouble = x)} onready={() => (good = shown)} onfail={(e) => ((error = e), (shown = good))} />
          </div>
        {/key}
      </div>
      <div class="bar">
        <Button kind="ghost" icon={RotateCcw} label={t('From the start', 'Baştan')} onclick={restart} />
        <Button kind="ghost" icon={playing ? Pause : Play} label={playing ? t('Pause', 'Durdur') : t('Play', 'Oynat')} onclick={() => (playing = !playing)} />
        <span class="mono">{info.time.toFixed(1)} · {playing ? info.fps : 0} fps · {info.size}</span>
        {#if loud}<Button kind="ghost" icon={on ? Volume2 : VolumeX} label={t('Sound', 'Ses')} onclick={() => (values = { ...values, volume: on ? 0 : 0.6 })} />{/if}
        <Button kind="ghost" icon={film ? Square : Circle} label={film ? t('Finish the recording', 'Kaydı bitir') : t('Record a video', 'Video kaydet')} onclick={record} />
        <Button kind="ghost" icon={Maximize} label={t('Full screen', 'Tam ekran')} onclick={() => box?.requestFullscreen()} />
      </div>
    </div>
  </div>
  {#if slots}
    <div class="slots">
      {#each slots as c, n (n)}<button class={{ idle: !used(n) }} title={used(n) ? undefined : t('The code does not read this channel', 'Kod bu kanalı okumuyor')} onclick={() => (picking = n)}><Slot {c} /><small class="mono">iChannel{n}</small></button>{/each}
    </div>
  {/if}
  <Row title={t('Name', 'Ad')}>
    <Field label={t('Name', 'Ad')} placeholder={t('My wallpaper', 'Duvar kâğıdım')} bind:value={name} oninput={() => (dirty = true)} />
    {#snippet below()}<div class="save">
    <Button disabled={!name.trim() || !dirty} onclick={() => save(false)}>{t('Save', 'Kaydet')}</Button>
    <Button kind="primary" disabled={!name.trim() || !!error} onclick={() => save(true)}>{t('Put on the desktop', 'Masaüstüne koy')}</Button>
    </div>{/snippet}
  </Row>
</Section>

{#if error}
  <Note tone="bad">
    <span class="mono">{wrong ? t(`${label(wrong.id)}, line ${wrong.line}: `, `${label(wrong.id)}, ${wrong.line}. satır: `) : ''}{error.message}</span>
    {#snippet end()}{#if wrong}<Button onclick={go}>{t('Go to the line', 'Satıra git')}</Button>{/if}{/snippet}
  </Note>
{:else if trouble}
  <Note tone="warn">{trouble}</Note>
{/if}

{#if params.length}
  <Section title={t('Its settings', 'Ayarları')}><Params {params} values={filled(params, values)} onset={(k, v) => (values = { ...values, [k]: v })} /></Section>
{/if}

<Section title={t('What you can use', 'Kullanabileceklerin')}>
  <Row title="iTime  iResolution  iMouse  iDate  iFrame  iChannel0–3" sub={t('As in Shadertoy: paste each pass into its own tab, then fill the channel boxes the same way.', 'Shadertoy’daki gibi: her geçişi kendi sekmesine yapıştır, kanal kutularını oradaki gibi doldur.')} />
  <Row title={t('Pictures, videos, music', 'Resim, video, müzik')} sub={t('Click a channel box and add one, or drop the file on this page. winloom keeps its own copy.', 'Bir kanal kutusuna tıklayıp ekle ya da dosyayı bu sayfaya bırak. winloom kendi kopyasını saklar.')} />
  <Row title="iAudio" sub={t('What is playing: texture(iAudio, vec2(x, 0.25)).r is loudness from bass to treble, y = 0.75 the wave', 'Çalan ses: texture(iAudio, vec2(x, 0.25)).r bastan tize ses gücü, y = 0.75 dalganın kendisi')} />
  <Row title="iWeather" sub={t('Cloud, rain, snow, fog where you are; each 0 to 1', 'Bulunduğun yerde bulut, yağmur, kar, sis; her biri 0–1')} />
  <Row title="// param size &quot;Size&quot; &quot;Boyut&quot;: 1.0 [0.2, 3]" sub={t('A slider. #ff8800 or @accent makes a colour, on/off a switch, a [a, b, c] a choice.', 'Bir sürgü. #ff8800 ya da @accent renk, on/off anahtar, a [a, b, c] seçenek olur.')} />
  <Row title="// mouse: click" sub={t('iMouse.xy moves only while the button is held, as in Shadertoy; otherwise it follows the pointer.', 'iMouse.xy Shadertoy’daki gibi yalnızca düğme basılıyken değişir; yazılmazsa imleci izler.')} />
</Section>

{#if picking !== null && slots}
  {const n = $derived(picking)}
  <Channels {n} {s} now={slots[n]} used={used(n)} passes={ids} set={(c) => plug(n, c)} onclose={() => (picking = null)} />
{/if}

<style>
  .save { display: flex; justify-content: flex-end; gap: 8px; }
  .mine { display: flex; flex-wrap: wrap; gap: 8px; }
  .tabs { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; padding: 8px 10px; border-bottom: 1px solid var(--line); }
  .tabs > span { display: inline-flex; align-items: center; border-radius: var(--r-s); color: var(--muted); }
  .tabs > span:hover { color: var(--text); }
  .tabs > .on { background: var(--raised); color: var(--text); }
  .tabs > .bad { color: var(--bad); }
  .tabs button { height: 1.9rem; padding: 0 11px; font-weight: 540; }
  .tabs .x { display: grid; place-items: center; width: 22px; padding: 0; margin-left: -8px; color: var(--faint); }
  .tabs .x:hover { color: var(--bad); }
  .split { display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr); height: 440px; }
  .code { display: flex; min-width: 0; min-height: 0; border-right: 1px solid var(--line); font: 12.5px/19px 'JetBrains Mono Variable', Consolas, monospace; }
  .gutter { overflow: hidden; width: 46px; padding: 12px 0; text-align: right; color: var(--faint); background: color-mix(in oklab, var(--raised) 45%, transparent); }
  .gutter span { display: block; padding-right: 10px; }
  .gutter .bad { background: var(--bad); color: var(--solid); }
  .paper { position: relative; flex: 1; min-width: 0; overflow: hidden; }
  pre, textarea { margin: 0; padding: 12px; font: inherit; tab-size: 4; white-space: pre; letter-spacing: 0; font-variant-ligatures: none; }
  pre { position: absolute; top: 0; left: 0; pointer-events: none; }
  textarea { position: absolute; inset: 0; width: 100%; height: 100%; resize: none; border: 0; background: none; color: transparent; caret-color: var(--text); user-select: text; cursor: text; }
  textarea::-webkit-scrollbar-corner { background: transparent; }
  textarea:focus-visible { outline: none; }
  pre :global(i) { font-style: normal; }
  pre :global(.note) { color: var(--faint); }
  pre :global(.pre), pre :global(.word) { color: var(--accent); }
  pre :global(.num) { color: var(--dpi); }
  pre :global(.type), pre :global(.own) { color: var(--vpn); }
  pre :global(.call) { color: color-mix(in oklab, var(--text), var(--vpn) 35%); }
  .side { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .view { position: relative; flex: 1; background: #000; min-height: 0; touch-action: none; }
  .view:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .layer { position: absolute; inset: 0; }
  .bar { display: flex; align-items: center; gap: 2px; padding: 4px 6px; border-top: 1px solid var(--line); }
  .bar span { flex: 1; min-width: 0; padding-left: 4px; color: var(--muted); font-size: 0.78rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .slots { display: grid; grid-template-columns: repeat(4, minmax(0, 150px)); gap: 10px; padding: 12px 14px; border-top: 1px solid var(--line); }
  .slots button { min-width: 0; text-align: left; padding: 6px; border-radius: calc(var(--r-s) + 4px); }
  .slots button:hover { background: var(--raised); }
  .slots .idle { opacity: 0.45; }
  .slots small { color: var(--faint); font-size: 0.75rem; }
  @media (max-width: 900px) { .split { grid-template-columns: minmax(0, 1fr); height: auto; } .code { height: 360px; border-right: 0; } .view { flex: none; height: 260px; } }
</style>
