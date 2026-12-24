<!-- Masaüstü simgelerinin arkasındaki pencere; hangi ekranda olduğunu ve ne zaman duracağını Rust söyler. -->
<script lang="ts">
  import { fade } from 'svelte/transition'
  import { call, module, run as ask } from '$lib/app.svelte'
  import Layer from '../modules/wallpaper/Layer.svelte'
  import Widgets from '../modules/wallpaper/Widgets.svelte'
  import { desktopFeed } from '../modules/wallpaper/feed'
  import type { Needs } from '../modules/wallpaper/format'
  import type { WallpaperState } from '../modules/wallpaper/list'

  const label = (window as { __LABEL__?: string }).__LABEL__ ?? ''
  const s = $derived(module('wallpaper')?.state as WallpaperState | undefined)
  const win = $derived(s?.windows.find((w) => w.label === label))
  const screen = $derived(s?.screens.find((x) => x.id === win?.screen))
  // Pencere listesi bir an boş gelebilir: son bilinen tutulur.
  let id = $state('')
  let running = $state<'on' | 'still' | 'off'>('on')
  $effect(() => {
    if (!win) return
    if (win.wallpaper !== id) trouble = null
    ;[id, running] = [win.wallpaper, win.run]
  })
  const rev = $derived(s?.own.find((x) => x.id === id)?.at ?? 0)

  const feed = desktopFeed(() => screen)
  $effect(() => feed.stop)
  let frames = 0
  let grid = $state<number[]>([])

  let last: Needs | null = null
  let error: string | null = null
  const sky = $derived(s?.widgets.some((w) => w.kind === 'weather') ?? false)
  // Eksik dosya gibi sorunlar davranış sekmesinde görünür; çizim sürer.
  let trouble: string | null = null
  const ready = () => ask('wallpaper', 'ready', { label, error, trouble, needs: { ...last, weather: last?.weather || sky } })
  $effect(() => {
    void sky
    // İlk kareden önce haber verilmez: pencere boşken görünmesin.
    if (last) ready()
  })

  const EVERY = 4000
  $effect(() => {
    if (running === 'off') return
    frames = 0
    const timer = setInterval(async () => {
      const fps = (frames * 1000) / EVERY
      frames = 0
      if (!(await call<boolean>('wallpaper', 'beat', { label, fps }).catch(() => true))) ready()
    }, EVERY)
    return () => clearInterval(timer)
  })
</script>

{#if s && id}
  {#key `${id}/${rev}`}
    <div class="layer" out:fade={{ delay: 900, duration: 500 }}>
      <Layer
        {id}
        {s}
        values={s.values[id]}
        run={running}
        fps={s.fps}
        scale={s.scale}
        inputs={feed.read}
        onframe={() => frames++}
        onlight={(g) => (grid = g)}
        ontrouble={(x) => ((trouble = x), last && ready())}
        onready={(n) => ((last = n), (error = null), ready())}
        onfail={(e) => ((last = { audio: false, mouse: false, keys: false, weather: false }), (error = `${e.line ? `${e.line}: ` : ''}${e.message}`), ready())}
      />
    </div>
  {/key}
  <Widgets widgets={s.widgets} weather={s.weather} {grid} active={running !== 'off'} />
{/if}

<style>
  .layer { position: absolute; inset: 0; }
</style>
