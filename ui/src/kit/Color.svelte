<script lang="ts">
  let { value, label, oninput }: { value: string; label: string; oninput: (v: string) => void } = $props()
</script>

<label title={label} style:--c={value}><input type="color" {value} aria-label={label} oninput={(e) => oninput(e.currentTarget.value)} /><span class="mono">{value}</span></label>

<style>
  label { display: inline-flex; align-items: center; gap: 9px; height: 2.15rem; padding: 0 11px 0 6px; border-radius: var(--r-s); background: var(--raised); border: 1px solid var(--line); font-size: 0.85rem; color: var(--muted); }
  input { width: 24px; height: 24px; padding: 0; border: 0; border-radius: calc(var(--r-s) - 1px); background: var(--c); }
  input::-webkit-color-swatch-wrapper { padding: 0; }
  input::-webkit-color-swatch { border: 0; border-radius: inherit; }
</style>
