<script lang="ts">
  import { House, LayoutGrid, Palette, Search, Settings } from '@lucide/svelte'
  import type { Component } from 'svelte'
  import { app, go, manifests, ordered, setPrefs, t } from '$lib/app.svelte'
  let { onsearch }: { onsearch: () => void } = $props()

  const narrow = $derived(app.theme.sidebar === 'narrow')
  const on = $derived(ordered().filter((m) => m.on))
  // Sıralama fareyle ya da Alt+ok ile. HTML sürükle-bırak kullanılmaz: pencere dosya bırakmayı dinlerken Windows'ta çalışmaz.
  let list = $state<HTMLElement>()
  let order = $state<string[] | null>(null)
  let held: { id: string; y: number; moved: boolean } | null = $state(null)
  const shown = $derived(order ? order.map((id) => on.find((m) => m.id === id)!).filter(Boolean) : on)

  /** Görünenleri yeni sırasına koyar; kapalı modüller yerlerinde kalır. */
  function save(ids: string[]) {
    const next = [...ids]
    return setPrefs({ order: ordered().map((m) => (m.on ? next.shift()! : m.id)) })
  }
  function down(e: PointerEvent, id: string) {
    if (!e.button) held = { id, y: e.clientY, moved: false }
  }
  function move(e: PointerEvent) {
    if (!held || !list) return
    if (!held.moved && Math.abs(e.clientY - held.y) < 6) return
    held.moved = true
    const rows = [...list.children].map((r) => r.getBoundingClientRect())
    const to = rows.findIndex((r) => e.clientY < r.bottom)
    const ids = shown.map((m) => m.id).filter((id) => id !== held!.id)
    ids.splice(to < 0 ? ids.length : to, 0, held.id)
    order = ids
  }
  async function up() {
    const moved = held?.moved
    if (moved && order) await save(order)
    order = null
    // Bırakmanın ardından gelen tıklama sayfayı değiştirmesin.
    setTimeout(() => (held = null))
  }
  function key(e: KeyboardEvent, id: string) {
    const by = e.altKey ? { ArrowUp: -1, ArrowDown: 1 }[e.key] : undefined
    if (!by) return
    e.preventDefault()
    const ids = on.map((m) => m.id)
    const at = ids.indexOf(id)
    if (!ids[at + by]) return
    ;[ids[at], ids[at + by]] = [ids[at + by], ids[at]]
    save(ids)
  }
</script>

<svelte:window onpointermove={move} onpointerup={up} />

{#snippet item(id: string, name: string, Icon: Component<any>, tone?: string)}
  <button class={{ here: app.page === id }} aria-current={app.page === id ? 'page' : undefined} title={narrow ? name : undefined} onclick={() => held?.moved || go(id)}>
    <Icon size={18} strokeWidth={1.75} />
    {#if !narrow}<span>{name}</span>{/if}
    {#if tone && tone !== 'plain'}<i class={tone}></i>{/if}
  </button>
{/snippet}

<nav class={{ narrow }}>
  <div class="brand" data-tauri-drag-region>
    <img src="/icon.svg" alt="" width="26" height="26" />
    {#if !narrow}<b>winloom</b>{/if}
  </div>
  <button class="search" title={t('Search (Ctrl+K)', 'Ara (Ctrl+K)')} onclick={onsearch}>
    <Search size={16} strokeWidth={1.9} />
    {#if !narrow}<span>{t('Search', 'Ara')}</span><kbd>Ctrl K</kbd>{/if}
  </button>
  {@render item('home', t('Home', 'Ana sayfa'), House)}
  <div class="list" role="list" bind:this={list}>
    {#each shown as m (m.id)}
      {const x = $derived(manifests[m.id])}
      <!-- Olaylar içteki düğmeden gelir. -->
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div class={{ dragged: held?.moved && held.id === m.id }} role="listitem" onpointerdown={(e) => down(e, m.id)} onkeydown={(e) => key(e, m.id)}>
        {@render item(m.id, t(x.name.en, x.name.tr), x.icon, m.summary?.tone)}
      </div>
    {/each}
  </div>
  {@render item('modules', t('Modules', 'Modüller'), LayoutGrid)}
  {@render item('themes', t('Appearance', 'Görünüm'), Palette)}
  {@render item('settings', t('Settings', 'Ayarlar'), Settings, app.snap.update.phase === 'ready' ? 'good' : undefined)}
</nav>

<style>
  nav { width: 218px; flex: none; display: flex; flex-direction: column; gap: 2px; padding: 0 10px 12px; background: var(--side); border-right: 1px solid var(--line); position: relative; isolation: isolate; }
  nav.narrow { width: 60px; }
  /* Dokuma deseni: kenar çubuğunun altında, temadaki belirginlikle. */
  nav::before { content: ''; position: absolute; inset: 0; z-index: -1; opacity: calc(var(--weave) * 0.5); pointer-events: none; mask: linear-gradient(to top, #000, transparent 62%); background: conic-gradient(var(--line) 25%, transparent 0 50%, var(--line) 0 75%, transparent 0) 0 0 / 12px 12px; }
  .brand { display: flex; align-items: center; gap: 11px; height: 54px; padding: 4px 7px 0; }
  .brand img { pointer-events: none; }
  .brand b { font-size: 1.1rem; font-weight: 640; letter-spacing: -0.02em; pointer-events: none; }
  button { width: 100%; display: flex; align-items: center; gap: 12px; height: 2.4rem; padding: 0 11px; border-radius: var(--r-s); color: var(--muted); transition: background var(--fast), color var(--fast); position: relative; }
  button:hover { background: var(--hover); color: var(--text); }
  button.here { background: color-mix(in oklab, var(--text) 9%, transparent); color: var(--text); font-weight: 540; }
  button span { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  i { width: 7px; height: 7px; border-radius: 4px; background: var(--faint); }
  .narrow i { position: absolute; right: 7px; top: 8px; }
  i.good { background: var(--good); }
  i.warn { background: var(--warn); }
  i.bad { background: var(--bad); }
  .search { margin-bottom: 8px; border: 1px solid var(--line); height: 2.15rem; padding: 0 10px; }
  kbd { font: 500 0.74rem var(--font); color: var(--faint); }
  .list { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; gap: 2px; padding: 8px 0; scrollbar-width: none; }
  .dragged { opacity: 0.4; }
</style>
