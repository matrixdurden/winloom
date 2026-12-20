<!-- Sayfanın içinde duran uyarı ya da öneri. -->
<script lang="ts">
  import type { Component, Snippet } from 'svelte'
  let { tone = 'plain', icon: Icon, children, end }: { tone?: 'plain' | 'warn' | 'bad'; icon?: Component<any>; children: Snippet; end?: Snippet } = $props()
</script>

<div class={tone} role={tone === 'plain' ? undefined : 'alert'}>
  {#if Icon}<Icon size={19} strokeWidth={1.75} />{/if}
  <p class="select">{@render children()}</p>
  {#if end}<span>{@render end()}</span>{/if}
</div>

<style>
  div { --c: var(--muted); display: flex; align-items: center; gap: 13px; padding: 11px 14px 11px 16px; border-radius: var(--r); border: 1px solid color-mix(in oklab, var(--c) 35%, transparent); background: color-mix(in oklab, var(--c) 9%, transparent); }
  div > :global(svg) { color: var(--c); }
  .warn { --c: var(--warn); }
  .bad { --c: var(--bad); }
  p { flex: 1; overflow-wrap: anywhere; }
  span { display: flex; gap: 8px; }
</style>
