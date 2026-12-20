<!-- Ses ızgarası: tıkla çal, sürükle sırala ya da kategoriye bırak. -->
<script lang="ts">
  import { FolderPlus, History, Plus, Square } from '@lucide/svelte'
  import { run, t, toast } from '$lib/app.svelte'
  import { inApp } from '$lib/bridge'
  import { Button, Empty, Field } from '$kit'
  import Editor from './Editor.svelte'
  import Tile from './Tile.svelte'
  import type { BoardState, Sound } from './types'

  let { s, category = $bindable() }: { s: BoardState; category: string } = $props()
  const c = $derived(s.config)
  let query = $state('')
  let editing = $state<number | null>(null)
  let naming = $state<string | null>(null)

  const plain = (v: string) => v.toLocaleLowerCase('tr')
  const shown = $derived(c.sounds.filter((x) => (!category || x.category === category) && plain(x.name).includes(plain(query.trim()))))
  // Silinen ya da adı değişen kategori seçili kalmasın.
  $effect(() => {
    if (category && !c.categories.includes(category)) category = ''
  })

  // Çalan seslerin ilerlemesi: durum yalnızca değişince gelir, arası burada sayılır.
  const got = $derived({ at: performance.now(), list: s.playing })
  let now = $state(performance.now())
  $effect(() => {
    if (!s.playing.length) return
    let frame = requestAnimationFrame(function tick() {
      now = performance.now()
      frame = requestAnimationFrame(tick)
    })
    return () => cancelAnimationFrame(frame)
  })
  function progress(x: Sound) {
    const p = got.list.findLast((p) => p.id === x.id)
    if (!p) return null
    const at = p.elapsed + Math.max(0, now - got.at) / 1000
    return p.length ? (x.looped ? (at % p.length) / p.length : Math.min(1, at / p.length)) : 0
  }

  function added(r: { added: number[]; errors: string[] } | undefined) {
    if (r?.added.length) toast(r.added.length === 1 ? t('Sound added', 'Ses eklendi') : t(`${r.added.length} sounds added`, `${r.added.length} ses eklendi`))
    r?.errors.forEach((e) => toast(e, true))
  }
  const add = async () => added(await run('soundboard', 'add', { category }))

  // Gezgin'den bırakılan dosyalar: yolları yalnızca Tauri bilir.
  let over = $state(false)
  $effect(() => {
    if (!inApp) return
    const off = import('@tauri-apps/api/webview').then((w) =>
      w.getCurrentWebview().onDragDropEvent(async ({ payload: p }) => {
        if (p.type === 'enter') over = p.paths.length > 0
        else if (p.type === 'leave') over = false
        else if (p.type === 'drop') {
          over = false
          if (p.paths.length) added(await run('soundboard', 'drop', { paths: p.paths, category }))
        }
      }),
    )
    return () => void off.then((f) => f())
  })

  // Sıralama fareyle elle yapılır: Windows'ta dosya bırakma açıkken HTML sürükle-bırak çalışmaz.
  let drag = $state<{ id: number; x: number; y: number; moved: boolean; before: number | null; into: string | null } | null>(null)
  let dropped = 0
  function down(e: PointerEvent, id: number) {
    if (e.button === 0) drag = { id, x: e.clientX, y: e.clientY, moved: false, before: id, into: null }
  }
  function move(e: PointerEvent) {
    if (!drag || (!drag.moved && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 7)) return
    const at = document.elementFromPoint(e.clientX, e.clientY)
    const tile = at?.closest<HTMLElement>('[data-sound]')
    let before = drag.before
    if (tile) {
      const box = tile.getBoundingClientRect()
      const i = shown.findIndex((x) => x.id === Number(tile.dataset.sound))
      const next = e.clientX > box.left + box.width / 2 ? i + 1 : i
      // Süzülmüş listenin sonu, ana listede sonuncunun ardıdır.
      before = shown[next]?.id ?? c.sounds[c.sounds.findIndex((x) => x.id === shown.at(-1)!.id) + 1]?.id ?? null
    }
    drag = { ...drag, moved: true, before, into: at?.closest<HTMLElement>('[data-category]')?.dataset.category ?? null }
  }
  function up() {
    const d = drag
    drag = null
    if (!d?.moved) return
    dropped = performance.now()
    if (d.into !== null) run('soundboard', 'set', { id: d.id, category: d.into })
    else if (d.before !== d.id) run('soundboard', 'reorder', { id: d.id, before: d.before })
  }
  // Sürüklemeyi bitiren bırakış tıklama sayılıp sesi çalmasın.
  const play = (id: number) => performance.now() - dropped > 60 && run('soundboard', 'play', { id })

  async function create() {
    const to = naming?.trim()
    naming = null
    if (to && (await run('soundboard', 'category', { name: '', to })) !== undefined) category = to
  }
</script>

<svelte:window onpointermove={move} onpointerup={up} onpointercancel={() => (drag = null)} />

<div class="bar">
  <div class="search"><Field wide type="search" label={t('Filter sounds', 'Seslerde ara')} placeholder={t('Filter sounds', 'Seslerde ara')} bind:value={query} /></div>
  {#if s.playing.length}<Button kind="danger" icon={Square} onclick={() => run('soundboard', 'stop_all')}>{t('Stop all', 'Hepsini durdur')}</Button>{/if}
  {#if c.clip}<Button icon={History} onclick={() => run('soundboard', 'clip')}>{t(`Last ${c.seconds} s`, `Son ${c.seconds} sn`)}</Button>{/if}
  <Button kind="primary" icon={Plus} onclick={add}>{t('Add files', 'Dosya ekle')}</Button>
</div>

{#if c.sounds.length}
  <div class="chips" role="toolbar" aria-label={t('Categories', 'Kategoriler')}>
    {#snippet chip(value: string, name: string)}
      <button class={['chip', { on: category === value, into: drag?.moved && drag.into === value }]} data-category={value} aria-pressed={category === value} onclick={() => (category = value)}>{name}</button>
    {/snippet}
    {@render chip('', t('All', 'Hepsi'))}
    {#each c.categories as x (x)}{@render chip(x, x)}{/each}
    {#if naming === null}
      <button class="chip" aria-label={t('New category', 'Yeni kategori')} title={t('New category', 'Yeni kategori')} onclick={() => (naming = '')}><FolderPlus size={15} /></button>
    {:else}
      <Field label={t('New category', 'Yeni kategori')} placeholder={t('Category name', 'Kategori adı')} bind:value={naming} onenter={create} />
      <Button onclick={create}>{t('Create', 'Oluştur')}</Button>
    {/if}
  </div>
{/if}

<div class={['grid', { over }]}>
  {#each shown as x (x.id)}
    <Tile sound={x} progress={progress(x)} error={s.errors[x.id]} open={editing === x.id} dragged={!!drag?.moved && drag.id === x.id} target={!!drag?.moved && drag.into === null && drag.before === x.id} onpointerdown={(e) => down(e, x.id)} onplay={() => play(x.id)} onedit={() => (editing = editing === x.id ? null : x.id)} />
    {#if editing === x.id}<Editor sound={x} {s} progress={progress(x)} onclose={() => (editing = null)} />{/if}
  {:else}
    <div class="none">
      <Empty>
        {#if !c.sounds.length}{t('Drop sound files here, add them from the computer, or pick one under “Find”.', 'Ses dosyalarını buraya bırak, bilgisayardan ekle ya da “Bul”dan seç.')}
        {:else if query}{t('No sound with this name.', 'Bu adda ses yok.')}
        {:else}{t('This category is empty. Drag sounds onto its name, or drop files here.', 'Bu kategori boş. Sesleri adının üstüne sürükle ya da buraya dosya bırak.')}{/if}
      </Empty>
    </div>
  {/each}
</div>

<style>
  .bar { display: flex; align-items: center; flex-wrap: wrap; justify-content: flex-end; gap: 10px; }
  .search { flex: 1 1 130px; max-width: 280px; margin-right: auto; }
  .chips { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: calc(12px - var(--gap)); }
  .chip { display: flex; align-items: center; height: 1.9rem; padding: 0 12px; border-radius: 1rem; border: 1px solid var(--line); color: var(--muted); font-size: 0.92rem; transition: background var(--fast); }
  .chip:hover { background: var(--hover); color: var(--text); }
  .chip.on { background: var(--text); color: var(--solid); border-color: transparent; font-weight: 560; }
  .chip.into { border-color: var(--accent); background: color-mix(in oklab, var(--accent) 22%, transparent); color: var(--text); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(158px, 1fr)); grid-auto-flow: dense; gap: 10px; margin-top: calc(14px - var(--gap)); border-radius: var(--r); }
  .grid.over { outline: 2px dashed var(--accent); outline-offset: 8px; }
  .none { grid-column: 1 / -1; background: var(--surface); border: 1px dashed var(--line); border-radius: var(--r); }
</style>
