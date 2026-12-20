<script lang="ts">
  interface Props { value: number; min?: number; max?: number; step?: number; label: string; text?: string; wide?: boolean; track?: string; disabled?: boolean; oninput: (v: number) => void }
  let { value, min = 0, max = 1, step = 0.01, label, text, wide = false, track, disabled = false, oninput }: Props = $props()
  const at = $derived(((value - min) / (max - min)) * 100)
</script>

<span class={{ wide }}>
  <input class={{ track }} type="range" {min} {max} {step} {value} {disabled} aria-label={label} style:--at="{at}%" style:--track={track} oninput={(e) => oninput(Number(e.currentTarget.value))} />
  {#if text !== undefined}<output class="num">{text}</output>{/if}
</span>

<style>
  span { display: inline-flex; align-items: center; gap: 12px; width: 240px; }
  span.wide { width: 100%; }
  input { flex: 1; min-width: 0; appearance: none; background: none; height: 24px; margin: 0; }
  input::-webkit-slider-runnable-track { height: 5px; border-radius: 3px; background: linear-gradient(to right, var(--accent) var(--at), var(--off) var(--at)); }
  input.track::-webkit-slider-runnable-track { height: 10px; border-radius: 5px; background: var(--track); }
  input::-webkit-slider-thumb { appearance: none; width: 17px; height: 17px; margin-top: -6px; border-radius: 50%; background: var(--text); border: 3px solid var(--solid); box-shadow: 0 0 0 1px var(--line); }
  input.track::-webkit-slider-thumb { margin-top: -3.5px; }
  input:disabled { opacity: 0.5; }
  output { min-width: 3.2em; text-align: right; color: var(--muted); font-size: 0.89rem; }
</style>
