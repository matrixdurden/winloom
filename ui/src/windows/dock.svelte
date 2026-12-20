<!-- Dock penceresi. Pencere kenar boyunca uzanır, görünen ve tıklanan kısmını buradan bildirilen bölge belirler
     (`region`): gizliyken kenarda ince bir şerit, dururken dock, üstüne gelince büyüyen simgelere yer, menü açıkken
     menü de. Bölge dışındaki tıklama alttaki pencereye gider. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import { app, call, module, on } from '$lib/app.svelte'
  import { inApp, invoke } from '$lib/bridge'
  import type { Summary } from '$lib/types'
  import Bar from '../modules/dock/Bar.svelte'
  import { REACH, fit, growth, magnify } from '../modules/dock/magnify'
  import { INSET, thickness, visible, type DockState, type Item } from '../modules/dock/types'
  import FolderStack from './dock/FolderStack.svelte'
  import Menu from './dock/Menu.svelte'
  import Preview from './dock/Preview.svelte'

  const label = (window as { __LABEL__?: string }).__LABEL__ ?? 'dock-0'
  const screen = Number(label.split('-')[1])
  const send = (method: string, args: object = {}) => call('dock', method, { label, ...args }).catch((e) => console.error(method, e))

  const s = $derived(module('dock')?.state as DockState | null)
  const c = $derived(s?.config)
  const flat = $derived(c?.edge !== 'bottom') // yan kenar: ana eksen dikey
  const items = $derived(s ? visible(s, s.config.own_windows && s.config.all_screens ? screen : null) : [])
  const calm = matchMedia('(prefers-reduced-motion: reduce)')
  const still = $derived(calm.matches || !app.theme.motion)
  const zoom = $derived(still ? 1 : (c?.zoom ?? 1))

  type Rect = [number, number, number, number]
  interface Popup { kind: 'menu' | 'preview' | 'folder'; item: Item | null; at: number }
  let popup = $state<Popup | null>(null)
  /** Açılan parçanın ölçülen boyu. */
  let box = $state<[number, number] | null>(null)
  interface Drag { item: Item; from: number; lifted: boolean; cancelled: boolean; target: number; x: number; y: number; out: boolean }
  let drag = $state<Drag | null>(null)

  // --- Ölçüler ---
  let width = $state(innerWidth)
  let height = $state(innerHeight)
  let bar = $state<HTMLElement>()
  let list = $state<HTMLElement>()
  /** Simgeler dışında kalan uzunluk (başlat, durum alanı) ve ilk simgenin yeri. */
  let rest = $state(0)
  let first = $state(0)
  const main = $derived(flat ? height : width)
  const size = $derived(c ? fit(c.size, items.length, c.gap, rest, main - 24 - c.size * (zoom - 1) * REACH) : 48)
  const long = $derived(rest + items.length * (size + (c?.gap ?? 0)))
  const thick = $derived(thickness(size))
  const start = $derived((main - long) / 2 + first)

  $effect(() => {
    if (!bar || !list) return
    const measure = () => {
      const of = (e: HTMLElement) => (flat ? e.offsetHeight : e.offsetWidth)
      rest = of(bar!) - of(list!)
      first = flat ? list!.offsetTop : list!.offsetLeft
    }
    const seen = new ResizeObserver(measure)
    seen.observe(bar)
    measure()
    return () => seen.disconnect()
  })

  // --- Büyüteç ---
  let scales = $state.raw<number[]>([])
  let shift = $state(0)
  /** Büyüme bitmeden bölge daralmasın. */
  let grown = $state(false)
  let pointer: number | null = null
  let last = 0
  let k = 0
  let running = false
  function animate() {
    if (running) return
    running = true
    let before = performance.now()
    const frame = (now: number) => {
      const dt = Math.min(50, now - before)
      before = now
      const to = pointer !== null && zoom > 1 && (!popup || popup.kind === 'preview') && !drag ? 1 : 0
      k += (to - k) * (1 - Math.exp(-dt / 55))
      if (Math.abs(to - k) < 0.004) k = to
      const r = magnify(items.length, size, c?.gap ?? 0, start, last, zoom, k)
      scales = k ? r.scales : []
      shift = k ? r.shift : 0
      grown = k > 0
      if (k !== to || moved) {
        moved = false
        requestAnimationFrame(frame)
      } else running = false
    }
    requestAnimationFrame(frame)
  }
  let moved = false

  // --- Görünme ---
  let inside = $state(false)
  let leaving: ReturnType<typeof setTimeout> | undefined
  /** Dikkat isteyen uygulama zıplarken gizli dock kısa süre çıkar. */
  let called = $state(false)
  const cover = $derived(s?.bars.find((b) => b.label === label)?.cover ?? 'clear')
  const shown = $derived(!!c && (c.hide === 'never' || (c.hide === 'dodge' && cover === 'clear') || inside || called || !!popup || !!drag))
  let settled = $state(true)
  let first_time = true
  $effect(() => {
    void shown
    if (first_time) return void (first_time = false)
    settled = false
    const timer = setTimeout(() => (settled = true), still ? 0 : 240)
    return () => clearTimeout(timer)
  })
  const wanting = $derived(items.filter((i) => i.flash || i.badge).map((i) => i.id + i.badge).join())
  $effect(() => {
    if (!wanting) return
    called = true
    const timer = setTimeout(() => (called = false), 2600)
    return () => clearTimeout(timer)
  })

  function enter() {
    clearTimeout(leaving)
    if (!inside) refreshVpn()
    inside = true
  }
  function leave() {
    pointer = null
    hover = null
    clearTimeout(dwell)
    animate()
    clearTimeout(leaving)
    leaving = setTimeout(() => {
      inside = false
      if (popup?.kind === 'preview') close()
    }, 400)
  }

  // --- Bölge ---
  const margin = $derived(c?.margin ?? 8)
  /** Eksene göre verilen dikdörtgen: boyunca `a`–`b`, kenardan `from`–`to`. */
  function place(a: number, b: number, from: number, to: number): Rect {
    if (c?.edge === 'left') return [from, a, to - from, b - a]
    if (c?.edge === 'right') return [width - to, a, to - from, b - a]
    return [a, height - to, b - a, to - from]
  }
  const pill = $derived(place((main - long) / 2, (main + long) / 2, margin, margin + thick))
  const rects = $derived.by((): Rect[] => {
    const [a, b] = [(main - long) / 2, (main + long) / 2]
    if (drag?.lifted || dropping) return [[0, 0, width, height]]
    if (!shown && settled) return [place(a, b, 0, 2)]
    const out = [place(a - 12, b + 12, 0, margin + thick + 12)]
    if (inside || grown || popup) {
      const g = growth(size, zoom) / 2 + 12
      out.push(place(a - g, b + g, 0, margin + INSET.edge + size * zoom + (flat ? 290 : 44)))
    }
    if (where) out.push([where[0] - 24, where[1] - 24, where[2] + 48, where[3] + 48])
    return out
  })
  const px = (r: Rect) => r.map((v) => Math.round(v * devicePixelRatio))
  // Yazı olarak karşılaştırılır: durum her yenilendiğinde aynı bölge yeniden yollanmasın.
  const region = $derived(s && rest ? JSON.stringify({ rects: rects.map(px), pill: px(pill) }) : '')
  $effect(() => {
    if (region) send('region', JSON.parse(region))
  })

  // --- Fare ---
  let hover = $state<string | null>(null)
  let dwell: ReturnType<typeof setTimeout> | undefined
  let aim: ReturnType<typeof setTimeout> | undefined
  let cross = 0
  const idOf = (e: Event) => (e.target as HTMLElement).closest<HTMLElement>('[data-id]')?.dataset.id
  const partOf = (e: Event) => (e.target as HTMLElement).closest<HTMLElement>('[data-part]')?.dataset.part
  const itemOf = (id: string | null | undefined) => items.find((i) => i.id === id)

  function move(e: PointerEvent) {
    enter()
    const at = flat ? e.clientY : e.clientX
    const depth = c?.edge === 'left' ? e.clientX : c?.edge === 'right' ? width - e.clientX : height - e.clientY
    if (drag) return dragMove(e, at, depth)
    const id = idOf(e)
    pointer = id ? at : null
    if (id) last = at
    moved = true
    animate()
    const next = id ?? partOf(e) ?? null
    const inward = depth >= cross - 3
    cross = depth
    clearTimeout(aim)
    // Önizlemeye doğru çapraz giderken yoldaki simge onu değiştirmez; orada durulursa geçilir.
    if (popup?.kind === 'preview' && next !== popup.item?.id && inward) aim = setTimeout(() => over(next), 250)
    else over(next)
  }
  function over(next: string | null) {
    if (next === hover) return
    hover = next
    clearTimeout(dwell)
    const it = itemOf(next)
    if (popup?.kind === 'preview' && popup.item?.id !== next && next) close()
    if (it?.windows.length && c?.previews && !popup) dwell = setTimeout(() => open('preview', it), 450)
  }

  function click(e: MouseEvent) {
    if (skip) return void (skip = false)
    clearTimeout(dwell)
    const part = partOf(e)
    if (part === 'vpn') return void send('show', { page: 'tunnel' })
    if (part) return void send('part', { part, at: beside(e) })
    const it = itemOf(idOf(e))
    if (!it) return
    const again = popup?.kind === 'folder' && popup.item?.id === it.id
    close()
    if (it.folder && it.target && !it.target.startsWith('shell:')) return void (again || open('folder', it))
    send('click', { id: it.id })
  }
  /** Parçanın dock'un dışına bakan kenarının ortası (Windows'un paneli oraya dayanır), fiziksel piksel. */
  function beside(e: MouseEvent) {
    const r = (e.target as HTMLElement).closest('button')!.getBoundingClientRect()
    const [x, y, w] = pill
    const at = c?.edge === 'left' ? [x + w + 8, (r.top + r.bottom) / 2] : c?.edge === 'right' ? [x - 8, (r.top + r.bottom) / 2] : [(r.left + r.right) / 2, y - 8]
    return at.map((v) => Math.round(v * devicePixelRatio))
  }
  function middle(e: MouseEvent) {
    const it = itemOf(idOf(e))
    if (e.button === 1 && it) send(c!.middle === 'close' && it.windows.length ? 'close_all' : 'launch', { id: it.id })
    if (e.button === 1 && partOf(e) === 'volume') send('volume', { step: 0 })
  }
  let turned = 0
  function wheel(e: WheelEvent) {
    const step = e.deltaY > 0 ? 1 : -1
    if (partOf(e) === 'volume') return void send('volume', { step: -2 * step })
    const it = itemOf(idOf(e))
    // Dokunmatik yüzey onlarca küçük adım yollar: pencere değişimi seyrek olsun.
    if (!c?.wheel || !it?.windows.length || e.timeStamp - turned < 140) return
    turned = e.timeStamp
    send('wheel', { id: it.id, step })
  }

  // --- Açılanlar: menü, önizleme, klasör ---
  let panel = $state<HTMLElement>()
  function open(kind: Popup['kind'], item: Item | null, at = 0) {
    const r = item && bar?.querySelector(`[data-id="${CSS.escape(item.id)}"]`)?.getBoundingClientRect()
    if (drag) return
    popup = { kind, item, at: !r ? at : flat ? (r.top + r.bottom) / 2 : (r.left + r.right) / 2 }
    animate()
    if (kind !== 'preview') send('focus', { on: true })
  }
  function close() {
    if (!popup) return
    const focused = popup.kind !== 'preview'
    popup = null
    box = null
    animate()
    if (focused) send('focus', { on: false })
    else send('thumbs', { places: [] })
  }
  function menu(e: MouseEvent) {
    e.preventDefault()
    clearTimeout(dwell)
    const it = itemOf(idOf(e))
    if (popup) close()
    open('menu', it ?? null, flat ? e.clientY : e.clientX)
  }
  $effect(() => {
    if (!panel) return
    const seen = new ResizeObserver(() => {
      box = [panel!.offsetWidth, panel!.offsetHeight]
    })
    seen.observe(panel)
    return () => seen.disconnect()
  })
  // Başka pencereye geçildi: açık ne varsa kapanır.
  $effect(() => on('dock', 'front', () => popup && close()))
  // Önizlemedeki uygulamanın son penceresi kapandı.
  $effect(() => {
    if (popup?.kind === 'preview' && !itemOf(popup.item?.id)?.windows.length) untrack(close)
  })
  /** Açılan parçanın yeri: simgenin ortasına hizalı, ekrandan taşmaz. */
  const where = $derived.by((): Rect | null => {
    if (!popup || !box) return null
    const off = margin + (popup.kind === 'preview' ? INSET.edge + size * zoom : thick) + 10
    const [along, deep] = flat ? [box[1], box[0]] : box
    const a = Math.round(Math.max(8, Math.min(popup.at - along / 2, main - along - 8)))
    return place(a, a + along, off, off + deep)
  })

  // --- Sıralama: simge basılı tutulunca kalkar (yanlışlıkla taşınmasın), dock'tan uzağa bırakılırsa çıkar ---
  let hold: ReturnType<typeof setTimeout> | undefined
  let skip = false
  const order = $derived.by(() => {
    if (!drag?.lifted) return items
    const v = items.filter((i) => i.id !== drag!.item.id)
    if (!drag.out) v.splice(drag.target, 0, drag.item)
    return v
  })
  function down(e: PointerEvent) {
    skip = false
    const it = itemOf(idOf(e))
    if (!it || e.button !== 0 || c?.locked || (e.target as HTMLElement).closest('.panel')) return
    const root = e.currentTarget as HTMLElement
    drag = { item: it, from: flat ? e.clientY : e.clientX, lifted: false, cancelled: false, target: items.indexOf(it), x: e.clientX, y: e.clientY, out: false }
    hold = setTimeout(() => {
      if (!drag || drag.cancelled) return
      close()
      hover = null
      root.setPointerCapture(e.pointerId)
      drag.lifted = true
      animate()
    }, 260)
  }
  function dragMove(e: PointerEvent, at: number, depth: number) {
    const d = drag!
    d.x = e.clientX
    d.y = e.clientY
    if (!d.lifted) {
      if (Math.abs(at - d.from) > 8) d.cancelled = true
      return
    }
    d.target = Math.max(0, Math.min(items.length - 1, Math.floor((at - start) / (size + c!.gap))))
    d.out = d.item.pinned && depth > margin + thick + 90
  }
  function up() {
    clearTimeout(hold)
    const d = drag
    drag = null
    if (!d || (!d.lifted && !d.cancelled)) return
    skip = true
    setTimeout(() => (skip = false), 50)
    if (!d.lifted) return
    if (d.out) return void send('unpin', { id: d.item.id })
    const v = items.filter((i) => i.id !== d.item.id)
    v.splice(d.target, 0, d.item)
    // Sabitlenmemiş bir uygulama sürüklenirse artık dock'ta kalıcıdır.
    if (d.target !== items.indexOf(itemOf(d.item.id)!)) send('order', { pins: v.filter((i) => i.pinned || i.id === d.item.id).flatMap((i) => i.target ?? []) })
  }

  // --- Dosya bırakma: bırakılan şey sabitlenir ---
  let dropping = $state(false)
  $effect(() => {
    if (!inApp) return
    const off = import('@tauri-apps/api/webview').then((w) =>
      w.getCurrentWebview().onDragDropEvent(({ payload: p }) => {
        dropping = p.type === 'enter' || p.type === 'over'
        if (dropping) enter()
        else leave()
        if (p.type !== 'drop') return
        const at = (flat ? p.position.y : p.position.x) / devicePixelRatio
        const to = Math.max(0, Math.round((at - start) / (size + c!.gap)))
        const pins = items.filter((i) => i.pinned).length
        p.paths.forEach((target, i) => send('pin', { target, at: Math.min(pins, to) + i }))
      }),
    )
    return () => void off.then((f) => f())
  })

  // --- VPN noktası: tunnel modülünün özeti; yoklanmaz, dock'a gelince ve modül haber verince okunur ---
  let vpn = $state<Summary | null>(null)
  async function refreshVpn() {
    vpn = module('tunnel')?.on ? ((await invoke<Record<string, Summary | null>>('summaries').catch(() => null))?.tunnel ?? null) : null
  }
  $effect(() => {
    void module('tunnel')?.on
    refreshVpn()
    return on('tunnel', 'state', refreshVpn)
  })
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} onblur={() => popup && popup.kind !== 'preview' && close()} onkeydown={(e) => e.key === 'Escape' && close()} />

{#if s && c}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div
    class={['root', c.edge]}
    onpointermove={move}
    onpointerenter={enter}
    onpointerleave={leave}
    onpointerdown={down}
    onpointerup={up}
    onpointercancel={up}
    onclick={click}
    onauxclick={middle}
    oncontextmenu={menu}
    onwheel={wheel}
  >
    <div class={['dock', { away: !shown, still, dropping }]} style:--margin="{margin}px" style:--shift="{shift}px" style:--far="{margin + thick + 14}px">
      <Bar {s} items={order} {size} scales={drag?.lifted ? [] : scales} {vpn} {still} hover={popup || drag?.lifted ? null : hover} lifted={drag?.lifted ? drag.item.id : null} bind:el={bar} bind:list />
    </div>
    {#if drag?.lifted}
      <div class={['ghost', { out: drag.out }]} style:left="{drag.x}px" style:top="{drag.y}px" style:--size="{size * 1.12}px">
        {#if drag.item.icon}<img src={drag.item.icon} alt="" />{/if}
      </div>
    {/if}
    {#if popup}
      <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
      <div class={['panel', { still }]} bind:this={panel} style:left="{where?.[0]}px" style:top="{where?.[1]}px" style:visibility={where ? null : 'hidden'} onclick={(e) => e.stopPropagation()} onauxclick={(e) => e.stopPropagation()} oncontextmenu={(e) => { e.preventDefault(); e.stopPropagation() }} onwheel={(e) => e.stopPropagation()}>
        {#key popup}
          {#if popup.kind === 'menu'}<Menu item={popup.item} locked={c.locked} {close} {send} />
          {:else if popup.item}
            {#if popup.kind === 'folder'}<FolderStack item={popup.item} {close} {send} />
            {:else}<Preview item={itemOf(popup.item.id) ?? popup.item} {close} {send} at={where?.join()} />{/if}
          {/if}
        {/key}
      </div>
    {/if}
  </div>
{/if}

<style>
  .root { position: fixed; inset: 0; overflow: hidden; touch-action: none; }
  .dock { position: absolute; display: flex; justify-content: center; inset: auto 0 var(--margin); transition: translate 220ms cubic-bezier(0.2, 0.8, 0.3, 1); pointer-events: none; }
  .dock > :global(.bar) { pointer-events: auto; transform: translateX(var(--shift)); }
  .dock.away { translate: 0 var(--far); }
  .left .dock, .right .dock { inset: 0 auto 0 var(--margin); flex-direction: column; }
  .right .dock { inset: 0 var(--margin) 0 auto; }
  .left .dock > :global(.bar), .right .dock > :global(.bar) { transform: translateY(var(--shift)); }
  .left .dock.away { translate: calc(var(--far) * -1) 0; }
  .right .dock.away { translate: var(--far) 0; }
  .still { transition: none; }
  .dropping > :global(.bar)::before { border-color: var(--accent); box-shadow: 0 0 0 2px var(--accent); }
  .ghost { position: absolute; width: var(--size); height: var(--size); translate: -50% -60%; pointer-events: none; opacity: 0.94; transition: opacity var(--fast), scale var(--fast); }
  .ghost img { width: 100%; height: 100%; filter: drop-shadow(0 6px 10px rgb(0 0 0 / 0.35)); }
  .ghost.out { opacity: 0.45; scale: 0.8; }
  .panel { position: absolute; border-radius: calc(var(--r) + 2px); background: var(--float); border: 1px solid var(--line); box-shadow: 0 6px 20px rgb(0 0 0 / 0.32); animation: rise 130ms cubic-bezier(0.2, 0.8, 0.3, 1); }
  .panel.still { animation: none; }
  @keyframes rise { from { opacity: 0; translate: 0 6px; } }
  @media (prefers-reduced-motion: reduce) { .dock { transition: none; } .panel { animation: none; } }
</style>
