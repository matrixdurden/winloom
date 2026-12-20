<!-- Komut paleti (Ctrl+K): sayfalar ve modüllerin tek dokunuşluk işleri. -->
<script lang="ts">
  import { House, LayoutGrid, Palette as Paint, Search, Settings, Zap } from '@lucide/svelte'
  import type { Component } from 'svelte'
  import { go, manifests, ordered, run, setTheme, t } from '$lib/app.svelte'
  import { presets } from '$lib/theme'
  let { onclose }: { onclose: () => void } = $props()

  interface Item {
    name: string
    kind: string
    icon: Component<any>
    act: () => void
  }
  const page = t('Page', 'Sayfa')
  const on = $derived(ordered().filter((m) => m.on))
  const items = $derived<Item[]>([
    ...on.flatMap((m) => m.actions.map((a) => ({ name: t(a.title.en, a.title.tr), kind: t('Action', 'İş'), icon: Zap, act: () => void run(m.id, a.method, a.args) }))),
    { name: t('Home', 'Ana sayfa'), kind: page, icon: House, act: () => go('home') },
    ...on.map((m) => ({ name: t(manifests[m.id].name.en, manifests[m.id].name.tr), kind: page, icon: manifests[m.id].icon, act: () => go(m.id) })),
    { name: t('Modules', 'Modüller'), kind: page, icon: LayoutGrid, act: () => go('modules') },
    { name: t('Appearance', 'Görünüm'), kind: page, icon: Paint, act: () => go('themes') },
    { name: t('Settings', 'Ayarlar'), kind: page, icon: Settings, act: () => go('settings') },
    ...presets.map((p) => ({ name: p.name, kind: t('Theme', 'Tema'), icon: Paint, act: () => setTheme(p) })),
  ])
  const plain = (s: string) => s.toLocaleLowerCase('tr').normalize('NFD').replace(/\p{M}/gu, '').replaceAll('ı', 'i')
  let query = $state('')
  let at = $state(0)
  const hits = $derived(items.filter((i) => plain(query).split(/\s+/).every((w) => plain(`${i.name} ${i.kind}`).includes(w))).slice(0, 9))

  function pick(i: Item) {
    onclose()
    i.act()
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') at = Math.min(hits.length - 1, at + 1)
    else if (e.key === 'ArrowUp') at = Math.max(0, at - 1)
    else if (e.key === 'Enter' && hits[at]) pick(hits[at])
    else return
    e.preventDefault()
  }
  const open = (d: HTMLDialogElement) => d.showModal()
</script>

<dialog {@attach open} aria-label={t('Search', 'Ara')} oncancel={onclose} onmousedown={(e) => e.target === e.currentTarget && onclose()}>
  <label>
    <Search size={18} />
    <input bind:value={query} oninput={() => (at = 0)} onkeydown={key} placeholder={t('Search pages, actions and themes', 'Sayfa, iş ya da tema ara')} aria-label={t('Search', 'Ara')} />
  </label>
  <ul role="listbox">
    {#each hits as i, n}
      <li role="option" aria-selected={n === at}>
        <button tabindex="-1" onmouseenter={() => (at = n)} onclick={() => pick(i)}><i.icon size={17} strokeWidth={1.75} /><span>{i.name}</span><small>{i.kind}</small></button>
      </li>
    {:else}
      <li class="none">{t('Nothing found', 'Bir şey bulunamadı')}</li>
    {/each}
  </ul>
</dialog>

<style>
  dialog { margin-top: 13vh; padding: 0; width: min(560px, calc(100vw - 40px)); border: 1px solid var(--line); border-radius: calc(var(--r) + 4px); background: var(--float); color: var(--text); box-shadow: 0 24px 70px rgb(0 0 0 / 0.45); overflow: hidden; }
  dialog::backdrop { background: rgb(0 0 0 / 0.4); }
  label { display: flex; align-items: center; gap: 12px; padding: 0 18px; border-bottom: 1px solid var(--line); color: var(--muted); }
  input { flex: 1; height: 52px; background: none; border: 0; color: var(--text); font-size: 1.05rem; }
  input:focus-visible { outline: none; }
  ul { list-style: none; margin: 0; padding: 7px; }
  button { width: 100%; display: flex; align-items: center; gap: 13px; height: 2.6rem; padding: 0 12px; border-radius: var(--r-s); color: var(--muted); }
  [aria-selected='true'] button { background: var(--raised); }
  span { flex: 1; color: var(--text); }
  small { color: var(--faint); font-size: 0.85rem; }
  .none { padding: 14px; color: var(--muted); text-align: center; }
</style>
