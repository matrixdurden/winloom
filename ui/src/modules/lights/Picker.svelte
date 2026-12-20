<!-- Renk alanı: yatayda ton, dikeyde doygunluk (altı beyaz). Fareyle sürüklenir, ok tuşlarıyla gezilir. -->
<script lang="ts">
  import { t } from '$lib/app.svelte'
  import { toHex, toHs } from './types'
  let { value, dim = false, oninput }: { value: string; dim?: boolean; oninput: (hex: string) => void } = $props()

  // Seçilen nokta ayrı tutulur: renk 8 bite yuvarlanınca ton kaymasın, beyazda kaybolmasın.
  let held = $state<[number, number] | null>(null)
  const at = $derived(held && toHex(...held) === value ? held : toHs(value))

  function pick(h: number, s: number) {
    held = [Math.min(0.9999, Math.max(0, h)), Math.min(1, Math.max(0, s))]
    oninput(toHex(...held))
  }
  function drag(e: PointerEvent & { currentTarget: HTMLElement }) {
    if (e.type === 'pointerdown') e.currentTarget.setPointerCapture(e.pointerId)
    else if (!e.buttons) return
    const r = e.currentTarget.getBoundingClientRect()
    pick((e.clientX - r.left) / r.width, 1 - (e.clientY - r.top) / r.height)
  }
  function key(e: KeyboardEvent) {
    const step = { ArrowLeft: [-0.02, 0], ArrowRight: [0.02, 0], ArrowUp: [0, 0.05], ArrowDown: [0, -0.05] }[e.key]
    if (!step) return
    e.preventDefault()
    pick((at[0] + step[0] + 1) % 1, at[1] + step[1])
  }
</script>

<div class={['area', { dim }]} role="slider" tabindex="0" aria-label={t('Colour', 'Renk')} aria-valuenow={Math.round(at[0] * 360)} aria-valuemin="0" aria-valuemax="360" aria-valuetext={value} onpointerdown={drag} onpointermove={drag} onkeydown={key}>
  <span style:left="{at[0] * 100}%" style:top="{(1 - at[1]) * 100}%" style:background={value}></span>
</div>

<style>
  .area { position: relative; height: 210px; touch-action: none; background: linear-gradient(to top, #fff, transparent), linear-gradient(to right, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00); transition: opacity var(--slow); }
  .area:focus-visible { outline-offset: -3px; }
  .dim { opacity: 0.35; }
  span { position: absolute; width: 26px; height: 26px; margin: -13px; border-radius: 50%; border: 3px solid #fff; box-shadow: 0 0 0 1px rgb(0 0 0 / 0.35), 0 2px 8px rgb(0 0 0 / 0.35); pointer-events: none; }
</style>
