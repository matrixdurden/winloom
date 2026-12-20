<!-- Kendi shader'ını yazmak: Shadertoy'daki gibi `mainImage`. Solda kod, sağda canlı önizleme. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import { call, run, t, toast } from '$lib/app.svelte'
  import { Button, Field, Note, Row, Section } from '$kit'
  import Layer from './Layer.svelte'
  import Params from './Params.svelte'
  import { demoFeed } from './feed'
  import { filled, parse, type Param, type ShaderError, type Values } from './format'
  import type { WallpaperState } from './list'

  let { s, open, choose }: { s: WallpaperState; open: { id: string | null; code: string } | null; choose: (id: string) => void } = $props()

  const start = `// param speed "Speed" "Hız": 1.0 [0, 4]
// param tint "Colour" "Renk": @accent

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    float d = length(uv) - 0.25 - 0.03 * sin(atan(uv.y, uv.x) * 6.0 + iTime * speed);
    vec3 col = tint * exp(-abs(d) * 9.0);
    fragColor = vec4(col, 1.0);
}
`
  let id = $state<string | null>(null)
  let name = $state('')
  let code = $state(start)
  /** Önizlenen hâli: yazmaya ara verince yenilenir. */
  let shown = $state.raw(start)
  /** Son çalışan kod: hatalıyken önizlemede o kalır. */
  let good = start
  let values = $state<Values>({})
  let error = $state.raw<ShaderError | null>(null)
  let params = $state.raw<Param[]>([])
  let dirty = $state(false)

  function put(next: { id: string | null; name: string; code: string }) {
    ;({ id, name, code } = next)
    values = {}
    dirty = false
    show(code)
  }
  function show(c: string) {
    error = null
    try {
      params = parse(c).params
    } catch {
      params = []
    }
    shown = c
  }
  $effect(() => {
    const o = open
    if (o) untrack(() => put({ id: o.id, name: o.id?.slice(4) ?? '', code: o.code }))
  })
  let timer: ReturnType<typeof setTimeout> | undefined
  function type(v: string) {
    code = v
    dirty = true
    clearTimeout(timer)
    timer = setTimeout(() => show(code), 450)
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

  const lines = $derived(code.split('\n').length)
  let area = $state<HTMLTextAreaElement>()
  let top = $state(0)
  function tab(e: KeyboardEvent) {
    if (e.key === 's' && e.ctrlKey) {
      e.preventDefault()
      save(false)
    }
    if (e.key !== 'Tab' || e.shiftKey) return
    e.preventDefault()
    document.execCommand('insertText', false, '    ')
  }
  function go(line: number) {
    if (!area) return
    const at = code.split('\n').slice(0, line - 1).join('\n').length + (line > 1 ? 1 : 0)
    area.focus()
    area.setSelectionRange(at, at + (code.split('\n')[line - 1]?.length ?? 0))
    area.scrollTop = Math.max(0, (line - 6) * 19)
  }

  let box = $state<HTMLElement>()
  let at = $state<[number, number] | null>(null)
  const feed = demoFeed(() => at)
</script>

{#if s.own.length}
  <div class="mine">
    <Button kind={id === null ? 'primary' : 'normal'} onclick={() => put({ id: null, name: '', code: start })}>{t('New', 'Yeni')}</Button>
    {#each s.own as x (x.id)}<Button kind={id === x.id ? 'primary' : 'normal'} onclick={() => load(x.id)}>{x.name}</Button>{/each}
  </div>
{/if}

<Section>
  <div class="split">
    <div class="code">
      <div class="gutter" aria-hidden="true"><div style:transform="translateY({-top}px)">{#each { length: lines } as _, i}<span class={{ bad: error?.line === i + 1 }}>{i + 1}</span>{/each}</div></div>
      <textarea bind:this={area} value={code} aria-label={t('Shader code', 'Shader kodu')} spellcheck="false" wrap="off" onscroll={(e) => (top = e.currentTarget.scrollTop)} oninput={(e) => type(e.currentTarget.value)} onkeydown={tab}></textarea>
    </div>
    <div class="view" bind:this={box} role="presentation" onpointerleave={() => (at = null)} onpointermove={(e) => { const r = box!.getBoundingClientRect(); at = [e.clientX - r.left, e.clientY - r.top] }}>
      {#key shown}<Layer id="own:" {s} code={shown} {values} fps={30} inputs={feed} onready={() => (good = shown)} onfail={(e) => ((error = e), (shown = good))} />{/key}
    </div>
  </div>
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
    <span class="mono">{error.line ? t(`Line ${error.line}: `, `${error.line}. satır: `) : ''}{error.message}</span>
    {#snippet end()}{#if error?.line}<Button onclick={() => go(error!.line)}>{t('Go to the line', 'Satıra git')}</Button>{/if}{/snippet}
  </Note>
{/if}

{#if params.length}
  <Section title={t('Its settings', 'Ayarları')}><Params {params} values={filled(params, values)} onset={(k, v) => (values = { ...values, [k]: v })} /></Section>
{/if}

<Section title={t('What you can use', 'Kullanabileceklerin')}>
  <Row title="iTime  iResolution  iMouse  iDate  iFrame  iChannel0–3" sub={t('As in Shadertoy; code pasted from there works when it needs no pictures. Empty channels hold noise.', 'Shadertoy’daki gibi; resim istemeyen kodlar oradan yapıştırılınca çalışır. Boş kanallarda gürültü durur.')} />
  <Row title="iAudio" sub={t('What is playing: texture(iAudio, vec2(x, 0.25)).r is loudness from bass to treble, y = 0.75 the wave', 'Çalan ses: texture(iAudio, vec2(x, 0.25)).r bastan tize ses gücü, y = 0.75 dalganın kendisi')} />
  <Row title="iWeather" sub={t('Cloud, rain, snow, fog where you are; each 0 to 1', 'Bulunduğun yerde bulut, yağmur, kar, sis; her biri 0–1')} />
  <Row title="// param size &quot;Size&quot; &quot;Boyut&quot;: 1.0 [0.2, 3]" sub={t('A slider. #ff8800 or @accent makes a colour, on/off a switch, a [a, b, c] a choice.', 'Bir sürgü. #ff8800 ya da @accent renk, on/off anahtar, a [a, b, c] seçenek olur.')} />
  <Row title="//--- buf A … //--- image" sub={t('More than one pass: each buffer is read from its own channel', 'Birden çok geçiş: her arabellek kendi kanalından okunur')} />
</Section>

<style>
  .save { display: flex; justify-content: flex-end; gap: 8px; }
  .mine { display: flex; flex-wrap: wrap; gap: 8px; }
  .split { display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr); height: 440px; }
  .code { display: flex; min-width: 0; min-height: 0; border-right: 1px solid var(--line); font: 12.5px/19px 'JetBrains Mono Variable', Consolas, monospace; }
  .gutter { overflow: hidden; width: 46px; padding: 12px 0; text-align: right; color: var(--faint); background: color-mix(in oklab, var(--raised) 45%, transparent); }
  .gutter span { display: block; padding-right: 10px; }
  .gutter .bad { background: var(--bad); color: var(--solid); }
  textarea { flex: 1; min-width: 0; resize: none; border: 0; background: none; padding: 12px; font: inherit; tab-size: 4; user-select: text; cursor: text; }
  textarea:focus-visible { outline: none; }
  .view { position: relative; background: #000; min-height: 0; }
  @media (max-width: 900px) { .split { grid-template-columns: minmax(0, 1fr); height: auto; } .code { height: 360px; border-right: 0; } .view { height: 260px; } }
</style>
