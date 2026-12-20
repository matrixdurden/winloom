<script lang="ts" generics="T extends string | number">
  import { ChevronDown } from '@lucide/svelte'
  let { options, value, label, onchange }: { options: { value: NoInfer<T>; name: string }[]; value: T; label: string; onchange: (v: T) => void } = $props()
</script>

<span>
  <select aria-label={label} value={options.findIndex((o) => o.value === value)} onchange={(e) => onchange(options[Number(e.currentTarget.value)].value)}>
    {#each options as o, i}<option value={i}>{o.name}</option>{/each}
  </select>
  <ChevronDown size={15} />
</span>

<style>
  span { position: relative; display: inline-flex; align-items: center; }
  select { appearance: none; height: 2.15rem; max-width: 280px; padding: 0 32px 0 12px; border-radius: var(--r-s); background: var(--raised); border: 1px solid var(--line); font-size: 0.94rem; text-overflow: ellipsis; }
  option { background: var(--float); color: var(--text); }
  span :global(svg) { position: absolute; right: 10px; pointer-events: none; color: var(--muted); }
</style>
