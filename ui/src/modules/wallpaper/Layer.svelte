<!-- Tek bir duvar kâğıdını çizer: shader, fotoğraf ya da video. Masaüstü penceresi, önizleme ve galeri
     aynı parçayı kullanır. Hazır olana kadar görünmez, sonra yumuşakça belirir. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import { app, call } from '$lib/app.svelte'
  import { Engine, type Inputs, type Photo } from './engine'
  import { filled, needs, parse, ShaderError, type Needs, type Source, type Values } from './format'
  import { codeOf, fileUrl, SELF, videoCode, type Run, type WallpaperState } from './list'

  interface Props {
    id: string
    s: WallpaperState
    values?: Values
    /** Kaydedilmemiş kod (kendi shader'ını yazarken). */
    code?: string
    run?: Run
    fps?: number
    scale?: number
    /** Zaman buradan başlar (yazarken her derlemede başa dönmesin). */
    from?: number
    inputs: () => Inputs
    onready?: (needs: Needs) => void
    onfail?: (e: ShaderError) => void
    /** Çizimi durdurmayan sorun: eksik dosya, verilmeyen izin. */
    ontrouble?: (text: string) => void
    onframe?: (engine: Engine) => void
    /** 16×9 parlaklık haritası: üstteki yazılar açık mı koyu mu olsun. */
    onlight?: (grid: number[]) => void
  }
  let { id, s, values, code, run = 'on', fps = 30, scale = 1, from = 0, inputs, onready, onfail, ontrouble, onframe, onlight }: Props = $props()

  const media = $derived(s.media.find((m) => m.id === id))
  const slides = $derived(id === 'photos' || media?.video === false)
  const now = $derived(id === 'photos' ? s.show.now : (media?.url ?? null))
  const next = $derived(id === 'photos' ? s.show.next : null)

  let canvas = $state<HTMLCanvasElement>()
  let source = $state.raw<Source | null>(null)
  let text = $state.raw('')
  let engine: Engine | null = null
  /** Kanalların dosyaları gelmeden çizilmez. */
  let filledUp = false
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
      text = code ?? (media?.video ? videoCode : slides ? codeOf('photos')! : (codeOf(id) ?? (await call<string>('wallpaper', 'shader', { id }))))
      source = parse(text)
    } catch (e) {
      fail(e)
    }
  }
  load()

  // --- Shader ---
  let broken = false
  function make(box: HTMLCanvasElement, src: Source) {
    broken = false
    const e = new Engine(box, src, {
      url: (file) => (file === SELF ? media?.url : fileUrl(file)),
      // Videonun kendisi açılmıyorsa gösterilecek bir şey yoktur.
      trouble: (text) => (media?.video ? ((broken = true), fail(new ShaderError(0, text))) : ontrouble?.(text)),
    })
    e.time = from
    return e
  }
  let timer: ReturnType<typeof setTimeout> | undefined
  let raf = 0
  let due = 0
  const halt = () => (clearTimeout(timer), cancelAnimationFrame(raf), (raf = 0))
  const rate = $derived(Math.min(fps, source?.fps ?? 999))
  /** Videonun kendisi ekran çözünürlüğünde çizilir; ölçek ağır shader'lar için. */
  const sharp = $derived(media?.video ? 1 : scale)
  let dirty = true

  function draw(t: number) {
    raf = 0
    if (!engine || !filledUp) return
    const film = media?.video
    // Sıradaki karenin vakti birikimli tutulur: 144 Hz ekranda 30 kare, 36 olmasın. Videonun kareleri
    // ekranınkilere tam oturmaz; biraz erken gelen de çizilir ki kare atlanmasın.
    if (t < due - (film ? 9 : 3)) return again(t)
    const now = inputs()
    // Videonun yeni karesi yoksa eskisi yeniden çizilmez, yenisi beklenir.
    if (!engine.pull(now) && film && !dirty) return again(t)
    dirty = false
    const every = 1000 / rate
    due = t > due + every ? t + every : due + every
    const moving = step(t)
    engine.draw(t, now)
    onframe?.(engine)
    done()
    if (lit < t) light()
    // Hareketsiz fotoğraf bir kez çizilir; sonraki geçişe kadar ekran kartı boş durur.
    if (moving || !slides || v.motion) again(t)
  }
  function again(t: number) {
    if (run !== 'on') return
    const wait = due - t - 16
    if (wait > 8) timer = setTimeout(() => (raf = requestAnimationFrame(draw)), wait)
    else raf = requestAnimationFrame(draw)
  }
  function kick() {
    halt()
    due = 0
    dirty = true
    // İlk kare dururken de çizilir: pencereler kalkınca masaüstü boş görünmesin.
    if (engine && filledUp && (run !== 'off' || !ready)) raf = requestAnimationFrame(draw)
  }

  $effect(() => {
    if (!canvas || !source) return
    const box = canvas
    try {
      engine = untrack(() => make(box, source!))
    } catch (e) {
      return fail(e)
    }
    const mine = engine
    filledUp = false
    mine.loaded.then(() => {
      if (engine !== mine || broken) return
      filledUp = true
      kick()
    })
    const size = () => {
      const k = devicePixelRatio * untrack(() => sharp)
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
    void [canvas, source]
    const k = devicePixelRatio * sharp
    if (canvas && engine) engine.resize(canvas.clientWidth * k, canvas.clientHeight * k)
    untrack(kick)
  })
  $effect(() => {
    void [app.theme, source, canvas]
    engine?.set(v)
    untrack(kick)
    if (untrack(() => ready)) onready?.(needs(text, v))
  })
  $effect(() => {
    void [rate, canvas, source]
    engine?.play(run === 'on')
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

  // --- Zeminin parlaklığı ---
  let lit = 0
  let small: CanvasRenderingContext2D | null = null
  function light() {
    if (!onlight || !canvas) return
    lit = performance.now() + 15000
    small ??= Object.assign(document.createElement('canvas'), { width: 16, height: 9 }).getContext('2d', { willReadFrequently: true })
    small!.drawImage(canvas, 0, 0, 16, 9)
    const d = small!.getImageData(0, 0, 16, 9).data
    onlight(Array.from({ length: 144 }, (_, i) => (d[i * 4] * 0.3 + d[i * 4 + 1] * 0.59 + d[i * 4 + 2] * 0.11) / 255))
  }
</script>

<canvas class={{ ready }} bind:this={canvas}></canvas>

<style>
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; background: #000; opacity: 0; transition: opacity 0.7s ease-out; }
  .ready { opacity: 1; }
</style>
