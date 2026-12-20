<script lang="ts">
  import type { Snippet } from 'svelte'
  let { children, action }: { children: Snippet; action?: Snippet } = $props()
</script>

<div><p>{@render children()}</p>{@render action?.()}</div>

<style>
  div { padding: 22px 16px; display: flex; flex-direction: column; align-items: center; gap: 12px; color: var(--muted); text-align: center; }
  p { max-width: 52ch; }
</style>
