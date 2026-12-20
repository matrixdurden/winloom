<!-- Bölüm: başlık ve satırların durduğu tek zemin. `plain`: zeminsiz içerik. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  let { title, hint, plain = false, end, children }: { title?: string; hint?: string; plain?: boolean; end?: Snippet; children: Snippet } = $props()
</script>

<section>
  {#if title}
    <div class="head">
      <h2>{title}</h2>
      {#if end}<div class="end">{@render end()}</div>{/if}
    </div>
  {/if}
  {#if hint}<p>{hint}</p>{/if}
  <div class={{ card: !plain }}>{@render children()}</div>
</section>

<style>
  .head { display: flex; align-items: center; min-height: 30px; margin-bottom: 8px; }
  h2 { font-weight: 600; }
  .end { margin-left: auto; display: flex; gap: 8px; }
  p { color: var(--muted); margin: -4px 0 12px; max-width: 70ch; }
  .card { background: var(--surface); border: 1px solid var(--line); border-radius: var(--r); overflow: clip; }
  .card > :global(* + *) { border-top: 1px solid var(--line); }
</style>
