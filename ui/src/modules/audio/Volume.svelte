<!-- Sustur düğmesi, düzey ve altında canlı ölçer. `peak` verilmezse ölçer yoktur. -->
<script lang="ts">
  import { Mic, MicOff, Volume1, Volume2, VolumeX } from '@lucide/svelte'
  import { t } from '$lib/app.svelte'
  import { Button, Slider } from '$kit'
  import { percent } from './types'
  interface Props { name: string; level: number; muted: boolean; peak?: number; mic?: boolean; onlevel: (v: number) => void; onmute: (muted: boolean) => void }
  let { name, level, muted, peak, mic = false, onlevel, onmute }: Props = $props()
  // Kulak gibi: -60 dB'den 0 dB'ye.
  const meter = $derived(peak ? Math.max(0, 1 + Math.log10(peak) / 3) : 0)
  const icon = $derived(mic ? (muted ? MicOff : Mic) : muted ? VolumeX : level < 0.4 ? Volume1 : Volume2)
</script>

<div class={{ muted }}>
  <Button kind="ghost" {icon} label={muted ? t(`Unmute ${name}`, `${name}: sesi aç`) : t(`Mute ${name}`, `${name}: sustur`)} onclick={() => onmute(!muted)} />
  <span class="bar">
    <Slider wide value={level} label={t(`Volume of ${name}`, `${name}: ses düzeyi`)} oninput={onlevel} />
    {#if peak !== undefined}<span class="meter"><i class={{ hot: meter > 0.95 }} style:transform="scaleX({meter})"></i></span>{/if}
  </span>
  <output class="num">{percent(level)}</output>
</div>

<style>
  div { display: flex; align-items: center; gap: 8px; }
  .bar { position: relative; width: clamp(110px, 20vw, 230px); display: flex; }
  .meter { position: absolute; inset: auto 0 -3px; height: 3px; border-radius: 2px; overflow: hidden; background: color-mix(in oklab, var(--off) 45%, transparent); }
  i { display: block; height: 100%; background: var(--good); transform-origin: left; transition: transform 70ms linear; }
  .hot { background: var(--warn); }
  output { width: 3em; text-align: right; color: var(--muted); font-size: 0.89rem; }
  .muted .bar, .muted output { opacity: 0.45; }
</style>
