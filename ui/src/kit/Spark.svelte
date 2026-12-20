<!-- İki çizgili küçük grafik (indirme ve gönderme gibi); ikisi aynı ölçekte. -->
<script lang="ts">
  let { a, b, size = 120, label }: { a: number[]; b: number[]; size?: number; label: string } = $props()
  const max = $derived(Math.max(1, ...a, ...b) * 1.1)
  const line = (v: number[]) => v.map((y, i) => `${(((size - v.length + i) / (size - 1)) * 100).toFixed(2)},${(40 - (y / max) * 38).toFixed(2)}`)
  const path = (v: number[]) => (v.length > 1 ? `M${line(v).join('L')}` : '')
  const area = (v: number[]) => (v.length > 1 ? `${path(v)}L100,40L${line(v)[0].split(',')[0]},40Z` : '')
</script>

<svg viewBox="0 0 100 40" preserveAspectRatio="none" role="img" aria-label={label}>
  <path class="fill" d={area(a)} />
  <path class="b" d={path(b)} />
  <path class="a" d={path(a)} />
</svg>

<style>
  svg { width: 100%; height: 100%; display: block; }
  path { fill: none; vector-effect: non-scaling-stroke; stroke-linejoin: round; }
  .a { stroke: var(--mode, var(--accent)); stroke-width: 2; }
  .b { stroke: var(--faint); stroke-width: 1.5; }
  .fill { fill: color-mix(in oklab, var(--mode, var(--accent)) 14%, transparent); }
</style>
