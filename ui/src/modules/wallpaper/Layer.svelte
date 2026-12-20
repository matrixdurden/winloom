<!-- Tek bir duvar kâğıdını çizer: shader, fotoğraf ya da video. Masaüstü penceresi, önizleme ve galeri
     aynı parçayı kullanır. Hazır olana kadar görünmez, sonra yumuşakça belirir. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import { app, call } from '$lib/app.svelte'
  import { Engine, type Inputs, type Photo } from './engine'
  import { filled, needs, parse, ShaderError, type Source, type Values } from './format'
  import { codeOf, videoParams, type Run, type WallpaperState } from './list'

  interface Props {
    id: string
    s: WallpaperState
    values?: Values
    /** Kaydedilmemiş kod (kendi shader'ını yazarken). */
    code?: string
    run?: Run
    fps?: number
    scale?: number
    inputs: () => Inputs
    onready?: (needs: { audio: boolean; mouse: boolean; weather: boolean }) => void
    onfail?: (e: ShaderError) => void
    onframe?: () => void
    /** 16×9 parlaklık haritası: üstteki yazılar açık mı koyu mu olsun. */
    onlight?: (grid: number[]) => void
  }
  let { id, s, values, code, run = 'on', fps = 30, scale = 1, inputs, onready, onfail, onframe, onlight }: Props = $props()

  const media = $derived(s.media.find((m) => m.id === id))
  const slides = $derived(id === 'photos' || media?.video === false)
  const now = $derived(id === 'photos' ? s.show.now : (media?.url ?? null))
  const next = $derived(id === 'photos' ? s.show.next : null)

  let canvas = $state<HTMLCanvasElement>()
  let video = $state<HTMLVideoElement>()
  let source = $state.raw<Source | null>(null)
  let text = $state.raw('')
  let engine: Engine | null = null
  let ready = $state(false)

  const v = $derived(source ? filled(source.params, values) : {})

  function fail(e: unknown) {
    onfail?.(e instanceof ShaderError ? e : new ShaderError(0, String(e)))
  }
  function done() {
    if (ready) return
    ready = true
    onready?.(needs(text, v))
    light()
  }

  async function load() {
    try {
      text = code ?? (media?.video ? videoParams : slides ? codeOf('photos')! : (codeOf(id) ?? (await call<string>('wallpaper', 'shader', { id }))))
      source = parse(text)
    } catch (e) {
      fail(e)
    }
  }
  load()

  // --- Shader ---
  let timer: ReturnType<typeof setTimeout> | undefined
  let raf = 0
  let due = 0
  const halt = () => (clearTimeout(timer), cancelAnimationFrame(raf), (raf = 0))
  const rate = $derived(Math.min(fps, source?.fps ?? 999))

  function draw(t: number) {
    raf = 0
    if (!engine) return
    // Sıradaki karenin vakti birikimli tutulur: 144 Hz ekranda 30 kare, 36 olmasın.
    if (t < due - 3) return void (raf = requestAnimationFrame(draw))
    due = Math.max(due + 1000 / rate, t)
    const moving = step(t)
    engine.draw(t, inputs())
    onframe?.()
    done()
    if (lit < t) light()
    // Hareketsiz fotoğraf bir kez çizilir; sonraki geçişe kadar ekran kartı boş durur.
    if (run === 'on' && (moving || !slides || v.motion)) {
      timer = setTimeout(() => (raf = requestAnimationFrame(draw)), Math.max(0, due - performance.now() - 8))
    }
  }
  function kick() {
    halt()
    due = 0
    // İlk kare dururken de çizilir: pencereler kalkınca masaüstü boş görünmesin.
    if (engine && (run !== 'off' || !ready)) raf = requestAnimationFrame(draw)
  }

  $effect(() => {
    if (!canvas || !source || media?.video) return
    const box = canvas
    try {
      engine = new Engine(box, source)
    } catch (e) {
      return fail(e)
    }
    const size = () => {
      const k = devicePixelRatio * untrack(() => scale)
      engine?.resize(box.clientWidth * k, box.clientHeight * k)
      if (engine) kick()
    }
    const watch = new ResizeObserver(size)
    watch.observe(box)
    // Ekran kartı sıfırlanırsa (sürücü güncellemesi, uyku) baştan kurulur.
    const lost = (e: Event) => (e.preventDefault(), halt(), setTimeout(() => (source = engine && { ...source! }), 1500))
    box.addEventListener('webglcontextlost', lost)
    return () => {
      box.removeEventListener('webglcontextlost', lost)
      watch.disconnect()
      halt()
      engine?.destroy()
      engine = null
    }
  })
  $effect(() => {
    void [scale, canvas, source]
    if (canvas && engine) engine.resize(canvas.clientWidth * devicePixelRatio * scale, canvas.clientHeight * devicePixelRatio * scale)
  })
  $effect(() => {
    void [app.theme, source, canvas]
    engine?.set(v)
    untrack(kick)
    if (untrack(() => ready)) onready?.(needs(text, v))
  })
  $effect(() => {
    void [run, rate]
    untrack(kick)
  })

  // --- Fotoğraf ---
  const held = new Map<string, Promise<ImageBitmap | null>>()
  function bitmap(url: string) {
    if (!held.has(url)) {
      const load = async () => {
        const blob = await (await fetch(url)).blob()
        const full = await createImageBitmap(blob, { imageOrientation: 'flipY' })
        const k = Math.min(1, (Math.max(innerWidth, 640) * devicePixelRatio * 1.15) / full.width)
        return k < 0.9 ? createImageBitmap(full, { resizeWidth: Math.round(full.width * k), resizeHeight: Math.round(full.height * k), resizeQuality: 'high' }) : full
      }
      held.set(url, load().catch(() => null))
    }
    return held.get(url)!
  }
  let shownUrl = ''
  let mixFrom = 0
  /** Geçişi ilerletir; sürüyorsa `true`. */
  function step(t: number) {
    if (!engine || !mixFrom) return false
    engine.photoMix = Math.min(1, (t - mixFrom) / 1000 / Math.max(0.1, s.photos.fade))
    if (engine.photoMix >= 1) {
      engine.settle()
      mixFrom = 0
      lit = 0
    }
    return true
  }
  $effect(() => {
    void [canvas, source]
    if (!slides || !now || !engine) return
    const url = now
    bitmap(url).then((image) => {
      if (!engine || !image || url !== now) return
      const p: Photo = { image, seed: Math.random(), since: performance.now() }
      engine.hold = s.photos.hold
      if (shownUrl && shownUrl !== url && ready) {
        if (mixFrom) engine.settle()
        engine.photo(1, p)
        mixFrom = performance.now()
      } else {
        engine.photo(0, p)
        lit = 0
      }
      shownUrl = url
      for (const u of held.keys()) if (u !== url && u !== next) held.delete(u)
      if (next) bitmap(next)
      kick()
    })
  })

  // --- Video ---
  $effect(() => {
    if (!video) return
    video.playbackRate = Number(v.rate ?? 1)
    video.volume = Number(v.volume ?? 0)
    video.muted = !v.volume
    if (run === 'on') video.play().catch(() => {})
    else video.pause()
  })
  $effect(() => {
    if (!video || run !== 'on') return
    const el = video
    let h = el.requestVideoFrameCallback(function f() {
      onframe?.()
      if (lit < performance.now()) light()
      h = el.requestVideoFrameCallback(f)
    })
    return () => el.cancelVideoFrameCallback(h)
  })

  // --- Zeminin parlaklığı ---
  let lit = 0
  let small: CanvasRenderingContext2D | null = null
  function light() {
    const from = video ?? canvas
    if (!onlight || !from) return
    lit = performance.now() + 15000
    small ??= Object.assign(document.createElement('canvas'), { width: 16, height: 9 }).getContext('2d', { willReadFrequently: true })
    small!.drawImage(from, 0, 0, 16, 9)
    const d = small!.getImageData(0, 0, 16, 9).data
    onlight(Array.from({ length: 144 }, (_, i) => (d[i * 4] * 0.3 + d[i * 4 + 1] * 0.59 + d[i * 4 + 2] * 0.11) / 255))
  }
</script>

{#if media?.video}
  <video class={{ ready }} bind:this={video} src={media.url} loop muted autoplay playsinline crossorigin="anonymous" disablepictureinpicture style:object-fit={v.fit ? 'contain' : 'cover'} style:filter={v.dark ? `brightness(${1 - Number(v.dark)})` : undefined} onloadeddata={done} onerror={() => fail(video?.error?.message || 'video?')}></video>
{:else}
  <canvas class={{ ready }} bind:this={canvas}></canvas>
{/if}

<style>
  canvas, video { position: absolute; inset: 0; width: 100%; height: 100%; display: block; background: #000; opacity: 0; transition: opacity 0.7s ease-out; }
  .ready { opacity: 1; }
</style>
