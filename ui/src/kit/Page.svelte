<!-- Sayfa: üstte yalnızca simge ve ad, isteğe bağlı sekmeler, altında içerik. -->
<script lang="ts">
  import type { Component, Snippet } from 'svelte'
  interface Props {
    icon: Component<any>
    name: string
    tabs?: { id: string; name: string }[]
    tab?: string
    children: Snippet
  }
  let { icon: Icon, name, tabs, tab = $bindable(), children }: Props = $props()
</script>

<div class="page">
  <header>
    <Icon size={22} strokeWidth={1.75} />
    <h1>{name}</h1>
  </header>
  {#if tabs}
    <div class="tabs" role="tablist">
      {#each tabs as x (x.id)}
        <button role="tab" aria-selected={tab === x.id} onclick={() => (tab = x.id)}>{x.name}</button>
      {/each}
    </div>
  {/if}
  <div class={['body', { tabbed: tabs }]}>{@render children()}</div>
</div>

<style>
  .page { height: 100%; display: flex; flex-direction: column; }
  header { display: flex; align-items: center; gap: 12px; padding: 10px 28px 14px; }
  h1 { font-size: 1.45rem; font-weight: 620; letter-spacing: -0.015em; }
  .tabs { display: flex; gap: 22px; padding: 0 28px; border-bottom: 1px solid var(--line); }
  .tabs button { padding: 7px 0 10px; color: var(--muted); position: relative; transition: color var(--fast); }
  .tabs button:hover { color: var(--text); }
  .tabs button[aria-selected='true'] { color: var(--text); font-weight: 560; }
  .tabs button[aria-selected='true']::after { content: ''; position: absolute; inset: auto 0 -1px; height: 2px; background: var(--accent); border-radius: 2px; }
  .body { flex: 1; overflow: auto; padding: 4px 28px 36px; display: flex; flex-direction: column; gap: var(--gap); }
  .body.tabbed { padding-top: 22px; }
  .body > :global(*) { flex: none; }
</style>
