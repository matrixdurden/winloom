<!-- Donmuş ekranın üstünde alan seçimi ve çizim. Ekranın kendisini bu sayfa değil altındaki pencere gösterir
     (`crates/modules/screenshot/src/veil.rs`); sayfa saydamdır, hep açıktır ve yalnızca örtüsü kalkar.
     Bütün ölçüler görüntünün pikseli (`px`); CSS'e `k` ile çevrilir. -->
<script lang="ts">
  import { ArrowUpRight, Circle, Copy, Download, Grid2x2, Highlighter, ListOrdered, Minus, Pencil, Pin, Redo2, Square, Type, Undo2, X } from '@lucide/svelte'
  import { call, on, t } from '$lib/app.svelte'
  import { fontSize, paint, rectOf, straight, type Mark, type Rect, type Tool } from '../modules/screenshot/marks'

  interface Frozen {
    /** Görüntü henüz yazılmadıysa boş; `pixels` ile gelir. */
    url: string | null
    scene: { size: [number, number]; cursor: [number, number]; monitors: Rect[]; windows: Rect[] }
    tools: { tool: Tool; color: string; width: number } | null
  }
  type Point = [number, number]

  let f = $state.raw<Frozen | null>(null)
  let base = $state.raw<ImageBitmap | null>(null)
  let sel = $state<Rect | null>(null)
  let settled = $state(false)
  let tool = $state<Tool | null>(null)
  let color = $state('#e2402f')
  let width = $state(4)
  let marks = $state<Mark[]>([])
  let gone = $state<Mark[]>([])
  let mouse = $state<Point>([0, 0])
  let hex = $state('#000000')
  let typing = $state<{ at: Point; text: string } | null>(null)
  let busy = $state(false)
  let error = $state('')
  let drag: { kind: 'new' | 'move' | 'size' | 'draw'; from: Point; sel: Rect; edge: string } | null = $state.raw(null)
  let ratio = $state(devicePixelRatio)
  const k = $derived(1 / ratio)

  let layer = $state<HTMLCanvasElement>()
  let loupe = $state<HTMLCanvasElement>()

  const tools: { id: Tool; icon: typeof Pencil; name: string; key: string }[] = $derived([
    { id: 'pen', icon: Pencil, name: t('Pen', 'Kalem'), key: '1' },
    { id: 'marker', icon: Highlighter, name: t('Highlighter', 'Fosforlu kalem'), key: '2' },
    { id: 'arrow', icon: ArrowUpRight, name: t('Arrow', 'Ok'), key: '3' },
    { id: 'line', icon: Minus, name: t('Line', 'Çizgi'), key: '4' },
    { id: 'box', icon: Square, name: t('Box', 'Kutu'), key: '5' },
    { id: 'circle', icon: Circle, name: t('Circle', 'Daire'), key: '6' },
    { id: 'text', icon: Type, name: t('Text', 'Yazı'), key: '7' },
    { id: 'step', icon: ListOrdered, name: t('Numbers', 'Numara'), key: '8' },
    { id: 'blur', icon: Grid2x2, name: t('Hide', 'Gizle'), key: '9' },
  ])
  const colors = ['#e2402f', '#f2b01e', '#2fa866', '#2f6be2', '#ffffff', '#111111']

  function load(next: Frozen | null) {
    if (!next) return
    ratio = devicePixelRatio
    f = next
    base = null
    sel = null
    settled = busy = false
    marks = []
    gone = []
    typing = drag = null
    error = ''
    tool = null
    mouse = next.scene.cursor
    if (next.tools) ({ color, width } = next.tools)
    if (next.url) read(next.url)
  }
  /** Büyüteç, renk, fosforlu kalem ve gizleme aracı için ekranın pikselleri; seçim bunları beklemez. */
  async function read(url: string) {
    const scene = f?.scene
    const image = await createImageBitmap(await (await fetch(url)).blob()).catch(() => null)
    if (!image) return
    // Bu arada kapandıysa ya da yenisi açıldıysa.
    if (!f || f.scene !== scene) return image.close()
    base = image
    look()
  }
  function close() {
    f = null
    base?.close()
    base = null
    marks = gone = []
  }
  on('screenshot', 'frozen', load)
  on('screenshot', 'pixels', read)
  call<Frozen | null>('screenshot', 'frozen').then(load)

  $effect(() => {
    if (!layer) return
    const c = layer.getContext('2d')!
    c.clearRect(0, 0, layer.width, layer.height)
    paint(c, base ?? blank, marks)
  })

  /** İmlecin altındaki renk ve büyüteç: 15×15 piksellik parça küçük bir tuvale alınır. */
  const blank = new OffscreenCanvas(1, 1)
  const bit = new OffscreenCanvas(15, 15).getContext('2d', { willReadFrequently: true })!
  function look() {
    if (!base || !loupe) return
    const [x, y] = [Math.min(size[0] - 1, Math.floor(mouse[0])), Math.min(size[1] - 1, Math.floor(mouse[1]))]
    bit.fillStyle = '#000'
    bit.fillRect(0, 0, 15, 15)
    bit.drawImage(base, x - 7, y - 7, 15, 15, 0, 0, 15, 15)
    const p = bit.getImageData(7, 7, 1, 1).data
    hex = '#' + [p[0], p[1], p[2]].map((v) => v.toString(16).padStart(2, '0')).join('')
    const c = loupe.getContext('2d')!
    c.imageSmoothingEnabled = false
    c.drawImage(bit.canvas, 0, 0, 120, 120)
    c.strokeStyle = '#fff'
    c.strokeRect(55.5, 55.5, 9, 9)
  }

  const size = $derived(f?.scene.size ?? [1, 1])
  const clampPoint = (p: Point): Point => [Math.min(size[0], Math.max(0, p[0])), Math.min(size[1], Math.max(0, p[1]))]
  const at = (e: PointerEvent): Point => clampPoint([e.clientX * ratio, e.clientY * ratio])
  const within = (p: Point, r: Rect) => p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3]
  const clip = (r: Rect): Rect => {
    const a = clampPoint([r[0], r[1]])
    const b = clampPoint([r[0] + r[2], r[1] + r[3]])
    return [Math.round(a[0]), Math.round(a[1]), Math.round(b[0] - a[0]), Math.round(b[1] - a[1])]
  }
  /** Seçim yokken imlecin altındaki pencere; masaüstündeyse ekranın tamamı. */
  const under = $derived.by(() => {
    if (!f || sel) return null
    const hit = f.scene.windows.find((w) => within(mouse, w)) ?? f.scene.monitors.find((m) => within(mouse, m))
    return hit ? clip(hit) : null
  })
  const shown = $derived(sel ?? under)
  /** Seçimin dışı: dört düz dikdörtgen. Tek büyük gölge her karede bütün ekranı yeniden boyatıyordu. */
  const dim = $derived.by((): Rect[] => {
    const [w, h] = size
    if (!shown) return [[0, 0, w, h]]
    const [x, y, sw, sh] = shown
    return [[0, 0, w, y], [0, y + sh, w, h - y - sh], [0, y, x, sh], [x + sw, y, w - x - sw, sh]]
  })

  /** Seçimin tutulan kenarları: 'n', 'se'… içi boş. */
  function edgeAt(p: Point): string | null {
    if (!sel) return null
    const g = 8 * ratio
    const [x, y, w, h] = sel
    if (p[0] < x - g || p[1] < y - g || p[0] > x + w + g || p[1] > y + h + g) return null
    const near = (v: number, edge: number, len: number) => Math.abs(v - edge) <= Math.min(g, Math.max(g / 2, len / 4))
    return (near(p[1], y, h) ? 'n' : near(p[1], y + h, h) ? 's' : '') + (near(p[0], x, w) ? 'w' : near(p[0], x + w, w) ? 'e' : '')
  }
  const cursor = $derived.by(() => {
    if (!settled || !sel) return 'crosshair'
    const e = edgeAt(mouse)
    if (e === null) return 'crosshair'
    if (e) return `${e}-resize`
    return tool ? (tool === 'text' ? 'text' : 'crosshair') : 'move'
  })

  function down(e: PointerEvent) {
    if (e.button === 2) return cancel()
    if (e.button || busy) return
    if (typing) return commitText()
    const p = at(e)
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
    const edge = settled ? edgeAt(p) : null
    if (edge === null) {
      marks = []
      gone = []
      sel = null
      settled = false
      mouse = p
      drag = { kind: 'new', from: p, sel: [0, 0, 0, 0], edge: '' }
    } else if (edge) drag = { kind: 'size', from: p, sel: [...sel!], edge }
    else if (!tool) drag = { kind: 'move', from: p, sel: [...sel!], edge }
    else if (tool === 'text') typing = { at: p, text: '' }
    else {
      gone = []
      marks = [...marks, { tool, color, width: width * ratio, points: tool === 'step' ? [p] : [p, p] }]
      if (tool !== 'step') drag = { kind: 'draw', from: p, sel: [...sel!], edge }
    }
  }
  function move(e: PointerEvent) {
    mouse = at(e)
    if (!settled) look()
    if (!drag) return
    const [dx, dy] = [mouse[0] - drag.from[0], mouse[1] - drag.from[1]]
    if (drag.kind === 'new') {
      if (Math.hypot(dx, dy) > 4 * ratio || sel) sel = clip(rectOf(drag.from, e.shiftKey ? straight('box', drag.from, mouse) : mouse))
    } else if (drag.kind === 'move') place(drag.sel, dx, dy)
    else if (drag.kind === 'size') resize(drag.sel, drag.edge, dx, dy)
    else {
      const m = marks.at(-1)!
      const free = m.tool === 'pen' || m.tool === 'marker'
      const end = e.shiftKey ? straight(free ? 'line' : m.tool, m.points[0], mouse) : mouse
      marks[marks.length - 1] = { ...m, points: free && !e.shiftKey ? [...m.points, mouse] : [m.points[0], end] }
    }
  }
  function up() {
    if (!drag) return
    if (drag.kind === 'new') {
      sel ??= under
      settled = !!sel && sel[2] > 1 && sel[3] > 1
      if (!settled) sel = null
    }
    if (drag.kind === 'draw' && marks.at(-1)!.points.length === 2 && rectOf(...(marks.at(-1)!.points as [Point, Point])).slice(2).every((v) => v < 3)) marks = marks.slice(0, -1)
    drag = null
  }
  function place(from: Rect, dx: number, dy: number) {
    sel = [Math.round(Math.min(size[0] - from[2], Math.max(0, from[0] + dx))), Math.round(Math.min(size[1] - from[3], Math.max(0, from[1] + dy))), from[2], from[3]]
  }
  function resize([x, y, w, h]: Rect, edge: string, dx: number, dy: number) {
    let [l, u, r, b] = [x, y, x + w, y + h]
    if (edge.includes('w')) l += dx
    if (edge.includes('e')) r += dx
    if (edge.includes('n')) u += dy
    if (edge.includes('s')) b += dy
    sel = clip(rectOf([l, u], [r, b]))
  }

  function commitText() {
    if (typing?.text.trim()) {
      gone = []
      marks = [...marks, { tool: 'text', color, width: width * ratio, points: [typing.at], text: typing.text.trimEnd() }]
    }
    typing = null
  }
  const focus = (n: HTMLElement) => n.focus()

  function pick(id: Tool) {
    tool = tool === id ? null : id
    keep()
  }
  const keep = () => void call('screenshot', 'tools', { tool, color, width })
  function undo() {
    const last = marks.at(-1)
    if (last) [marks, gone] = [marks.slice(0, -1), [...gone, last]]
  }
  function redo() {
    const last = gone.at(-1)
    if (last) [gone, marks] = [gone.slice(0, -1), [...marks, last]]
  }

  function cancel() {
    close()
    call('screenshot', 'cancel')
  }
  async function done(how: 'copy' | 'save' | 'saveas' | 'pin') {
    if (!sel || busy) return
    commitText()
    busy = true
    error = ''
    try {
      let drawn: string | null = null
      if (marks.length) {
        const c = new OffscreenCanvas(sel[2], sel[3])
        const x = c.getContext('2d')!
        x.translate(-sel[0], -sel[1])
        paint(x, base ?? blank, marks)
        const blob = await c.convertToBlob({ type: 'image/png' })
        drawn = await new Promise<string>((r) => {
          const reader = new FileReader()
          reader.onload = () => r((reader.result as string).split(',')[1])
          reader.readAsDataURL(blob)
        })
      }
      if (await call<boolean>('screenshot', 'done', { how, marks: drawn, area: [...sel] })) close()
    } catch (e) {
      error = String(e)
    }
    busy = false
  }

  function key(e: KeyboardEvent) {
    if (typing) {
      if (e.key === 'Escape') typing = null
      if (e.key === 'Enter' && !e.shiftKey) {
        e.preventDefault()
        commitText()
      }
      return
    }
    const ctrl = e.ctrlKey || e.metaKey
    const arrows: Record<string, Point> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }
    const c = e.key.toLowerCase()
    if (e.key === 'Escape') cancel()
    else if (arrows[e.key] && sel) {
      const n = e.shiftKey ? 10 : 1
      const [dx, dy] = [arrows[e.key][0] * n, arrows[e.key][1] * n]
      if (ctrl) resize([...sel], 'se', dx, dy)
      else place([...sel], dx, dy)
    } else if (ctrl && c === 'a' && f) {
      sel = clip(f.scene.monitors.find((m) => within(mouse, m)) ?? f.scene.monitors[0])
      settled = true
    } else if ((ctrl && c === 'c') || e.key === 'Enter') settled ? done('copy') : copyColor()
    else if (ctrl && c === 's') done(e.shiftKey ? 'saveas' : 'save')
    else if (ctrl && (c === 'y' || (c === 'z' && e.shiftKey))) redo()
    else if (ctrl && c === 'z') undo()
    else if (ctrl && c === 'p') done('pin')
    else if (!ctrl && settled && /^[1-9]$/.test(e.key)) pick(tools[Number(e.key) - 1].id)
    else return
    e.preventDefault()
  }
  async function copyColor() {
    if (!base) return
    await navigator.clipboard.writeText(hex)
    cancel()
  }
  function wheel(e: WheelEvent) {
    if (!tool) return
    width = Math.min(24, Math.max(1, width - Math.sign(e.deltaY)))
    keep()
  }

  // Çubuk seçimin altında, sığmazsa üstünde, o da sığmazsa içinde.
  let bar = $state<[number, number]>([0, 0])
  const barPlace = $derived.by(() => {
    if (!sel || !f) return [0, 0]
    const mid: Point = [sel[0] + sel[2] / 2, sel[1] + sel[3] / 2]
    const m = (f.scene.monitors.find((m) => within(mid, m)) ?? f.scene.monitors[0]).map((v) => v * k)
    const [x, y, w, h] = sel.map((v) => v * k)
    const left = Math.min(m[0] + m[2] - bar[0] - 8, Math.max(m[0] + 8, x + w / 2 - bar[0] / 2))
    const below = y + h + 12
    const above = y - bar[1] - 12
    return [left, below + bar[1] < m[1] + m[3] - 4 ? below : above > m[1] + 4 ? above : y + h - bar[1] - 12]
  })
  const loupePlace = $derived.by(() => {
    const [x, y] = [mouse[0] * k, mouse[1] * k]
    return [x + 24 + 130 > size[0] * k ? x - 154 : x + 24, y + 24 + 160 > size[1] * k ? y - 184 : y + 24]
  })
</script>

<svelte:window onkeydown={key} oncontextmenu={(e) => e.preventDefault()} />

{#if f}
  <div class="all" style:cursor onpointerdown={down} onpointermove={move} onpointerup={up} onwheel={wheel} role="application" aria-label={t('Select an area', 'Alan seç')}>
    {#if marks.length}<canvas bind:this={layer} width={size[0]} height={size[1]} style:width="{size[0] * k}px" style:height="{size[1] * k}px"></canvas>{/if}
    {#each dim as [x, y, w, h]}<div class="dim" style:transform="translate({x * k}px, {y * k}px)" style:width="{w * k}px" style:height="{h * k}px"></div>{/each}
    {#if shown}
      <div class={['sel', { settled }]} style:transform="translate({shown[0] * k}px, {shown[1] * k}px)" style:width="{shown[2] * k}px" style:height="{shown[3] * k}px">
        {#if settled}{#each ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'] as e}<i class={e}></i>{/each}{/if}
      </div>
      {#if sel}<span class="size num" style:left="{shown[0] * k}px" style:top="{Math.max(0, shown[1] * k - 28)}px">{shown[2]} × {shown[3]}</span>{/if}
    {/if}
    {#if typing}
      <textarea
        {@attach focus}
        bind:value={typing.text}
        rows={typing.text.split('\n').length}
        cols={Math.max(6, ...typing.text.split('\n').map((l) => l.length + 2))}
        aria-label={t('Text', 'Yazı')}
        style:left="{typing.at[0] * k}px"
        style:top="{typing.at[1] * k}px"
        style:color
        style:font-size="{fontSize(width * ratio) * k}px"
        onpointerdown={(e) => e.stopPropagation()}
      ></textarea>
    {/if}
  </div>

  {#if !settled}
    <div class="loupe" style:transform="translate({loupePlace[0]}px, {loupePlace[1]}px)" style:visibility={base ? undefined : 'hidden'}>
      <canvas bind:this={loupe} width="120" height="120"></canvas>
      <span class="mono"><b style:background={hex}></b>{hex}</span>
    </div>
  {:else if !drag || drag.kind === 'draw'}
    <div class="bar" bind:clientWidth={bar[0]} bind:clientHeight={bar[1]} style:left="{barPlace[0]}px" style:top="{barPlace[1]}px" role="toolbar" aria-label={t('Tools', 'Araçlar')}>
      {#each tools as x (x.id)}
        <button aria-pressed={tool === x.id} title="{x.name} ({x.key})" aria-label={x.name} onclick={() => pick(x.id)}><x.icon size={18} /></button>
      {/each}
      <hr />
      {#each colors as c}
        <button class="color" aria-pressed={color === c} aria-label={c} onclick={() => ((color = c), keep())}><b style:background={c}></b></button>
      {/each}
      <label class="color" title={t('Another color', 'Başka renk')}><b style:background={colors.includes(color) ? 'conic-gradient(red,yellow,lime,aqua,blue,magenta,red)' : color}></b><input type="color" bind:value={color} onchange={keep} /></label>
      <input class="width" type="range" min="1" max="24" bind:value={width} onchange={keep} aria-label={t('Thickness', 'Kalınlık')} title={t('Thickness (wheel)', 'Kalınlık (tekerlek)')} />
      <hr />
      <button disabled={!marks.length} title={t('Undo (Ctrl+Z)', 'Geri al (Ctrl+Z)')} aria-label={t('Undo', 'Geri al')} onclick={undo}><Undo2 size={18} /></button>
      <button disabled={!gone.length} title={t('Redo (Ctrl+Y)', 'Yinele (Ctrl+Y)')} aria-label={t('Redo', 'Yinele')} onclick={redo}><Redo2 size={18} /></button>
      <hr />
      <button title={t('Pin to the screen (Ctrl+P)', 'Ekrana iğnele (Ctrl+P)')} aria-label={t('Pin to the screen', 'Ekrana iğnele')} onclick={() => done('pin')}><Pin size={18} /></button>
      <button title={t('Save (Ctrl+S), choose where (Ctrl+Shift+S)', 'Kaydet (Ctrl+S), yerini seç (Ctrl+Shift+S)')} aria-label={t('Save', 'Kaydet')} onclick={(e) => done(e.shiftKey ? 'saveas' : 'save')}><Download size={18} /></button>
      <button title={t('Cancel (Esc)', 'Vazgeç (Esc)')} aria-label={t('Cancel', 'Vazgeç')} onclick={cancel}><X size={18} /></button>
      <button class="go" disabled={busy} title="Ctrl+C" onclick={() => done('copy')}><Copy size={17} />{t('Copy', 'Kopyala')}</button>
      {#if error}<p>{error}</p>{/if}
    </div>
  {/if}
{/if}

<style>
  :global(html[data-view='shot'], html[data-view='shot'] body) { background: transparent; overflow: hidden; }
  .all { position: fixed; inset: 0; overflow: hidden; user-select: none; touch-action: none; }
  .all > canvas { position: absolute; inset: 0; }
  .dim { position: absolute; left: 0; top: 0; background: rgb(0 0 0 / 0.45); pointer-events: none; }
  .sel { position: absolute; left: 0; top: 0; outline: 1.5px solid #fff; pointer-events: none; }
  .sel i { position: absolute; width: 9px; height: 9px; background: #fff; border: 1px solid #0006; border-radius: 2px; transform: translate(-50%, -50%); }
  .nw, .w, .sw { left: 0; }
  .n, .s { left: 50%; }
  .ne, .e, .se { left: 100%; }
  .nw, .n, .ne { top: 0; }
  .w, .e { top: 50%; }
  .sw, .s, .se { top: 100%; }
  .size { position: absolute; padding: 2px 8px; border-radius: 6px; background: #000c; color: #fff; font-size: 12px; pointer-events: none; }
  textarea { position: absolute; padding: 0; margin: 0; border: 0; outline: 1px dashed #fff9; background: none; resize: none; overflow: hidden; font: 600 20px/1.25 'Hanken Grotesk Variable', 'Segoe UI', sans-serif; white-space: pre; }
  .loupe { position: fixed; left: 0; top: 0; will-change: transform; pointer-events: none; border-radius: 10px; overflow: hidden; background: #000d; box-shadow: 0 0 0 1px #fff5, 0 6px 22px #0008; }
  .loupe canvas { display: block; }
  .loupe span { display: flex; align-items: center; gap: 7px; padding: 5px 9px; color: #fff; font-size: 12px; }
  .loupe b { width: 12px; height: 12px; border-radius: 3px; border: 1px solid #fff6; }
  .bar { position: fixed; display: flex; flex-wrap: wrap; align-items: center; gap: 2px; max-width: calc(100vw - 16px); padding: 5px; border-radius: var(--r); background: var(--solid); border: 1px solid var(--line); box-shadow: 0 8px 30px #0007; color: var(--text); }
  .bar button { display: grid; place-items: center; min-width: 34px; height: 34px; border-radius: var(--r-s); }
  .bar button:hover:not(:disabled) { background: var(--hover); }
  .bar button[aria-pressed='true'] { background: var(--text); color: var(--solid); }
  .bar button:disabled { opacity: 0.35; }
  .bar hr { width: 1px; height: 20px; margin: 0 5px; border: 0; background: var(--line); }
  .bar .color { display: grid; place-items: center; min-width: 26px; width: 26px; height: 34px; background: none !important; cursor: pointer; }
  .color b { width: 17px; height: 17px; border-radius: 50%; border: 1px solid #8886; }
  .color[aria-pressed='true'] b { outline: 2px solid var(--text); outline-offset: 2px; }
  .color input { position: absolute; width: 1px; height: 1px; opacity: 0; }
  .width { width: 76px; margin: 0 6px; accent-color: var(--accent); }
  .bar .go { display: flex; align-items: center; gap: 8px; padding: 0 14px; margin-left: 4px; background: var(--accent); color: var(--on-accent); font-weight: 560; }
  .bar .go:hover:not(:disabled) { background: var(--accent); filter: brightness(1.08); }
  .bar p { flex-basis: 100%; padding: 4px 8px; color: var(--bad); }
</style>
