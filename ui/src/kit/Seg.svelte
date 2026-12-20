<!-- Bitişik seçenekler. Seçenek `tone` verirse seçiliyken o renge boyanır (vpn, dpi, off). -->
<script lang="ts" generics="T">
  interface Option { value: NoInfer<T>; name: string; tone?: string }
  let { options, value, label, small = false, disabled = false, onchange }: { options: Option[]; value: T; label: string; small?: boolean; disabled?: boolean; onchange: (v: T) => void } = $props()
</script>

<div class={{ small }} role="radiogroup" aria-label={label}>
  {#each options as o}
    <button role="radio" aria-checked={o.value === value} class={o.tone} {disabled} onclick={() => o.value !== value && onchange(o.value)}>{o.name}</button>
  {/each}
</div>

<style>
  div { display: inline-flex; padding: 3px; gap: 2px; border-radius: var(--r-s); background: var(--raised); border: 1px solid var(--line); }
  button { padding: 0 12px; height: 1.78rem; border-radius: calc(var(--r-s) - 2px); color: var(--muted); font-size: 0.92rem; white-space: nowrap; transition: background var(--fast), color var(--fast); }
  button:hover { color: var(--text); }
  button:disabled { opacity: 0.55; }
  button[aria-checked='true'] { background: var(--text); color: var(--solid); font-weight: 560; }
  button.vpn[aria-checked='true'], button.dpi[aria-checked='true'] { background: var(--mode); color: var(--on-mode); }
  .small button { padding: 0 9px; height: 1.5rem; font-size: 0.85rem; }
</style>
