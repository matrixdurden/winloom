<!-- Günlük kullanım ve mod değişimlerinin geçmişi. -->
<script lang="ts">
  import { run, t } from '$lib/app.svelte'
  import { Empty, Row, Section } from '$kit'
  import { bytes, modeName, type Mode } from './types'

  type Usage = Record<string, { dpi: [number, number]; vpn: [number, number] }>
  interface Event {
    at: number
    mode: Mode
    by: string
    error: string | null
  }
  let usage = $state<Usage>({})
  let history = $state<Event[]>([])
  run<Usage>('tunnel', 'usage').then((u) => (usage = u ?? {}))
  run<Event[]>('tunnel', 'history').then((h) => (history = h ?? []))

  const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
  const days = $derived(
    Array.from({ length: 30 }, (_, i) => {
      const d = new Date()
      d.setHours(12)
      d.setDate(d.getDate() - 29 + i)
      const u = usage[iso(d)]
      const sum = (x?: [number, number]) => (x ? x[0] + x[1] : 0)
      return { d, vpn: sum(u?.vpn), dpi: sum(u?.dpi) }
    }),
  )
  const max = $derived(Math.max(1, ...days.map((d) => d.vpn + d.dpi)))
  const total = (k: 'vpn' | 'dpi') => days.reduce((a, d) => a + d[k], 0)
  let at = $state<number | null>(null)
  const loc = $derived(t('en-GB', 'tr-TR'))
  const shown = $derived(at === null ? null : days[at])
</script>

<Section title={t('Last 30 days', 'Son 30 gün')}>
  <div class="chart">
    <p class="legend num">
      {#if shown}<b>{shown.d.toLocaleDateString(loc, { day: 'numeric', month: 'long' })}</b>{/if}
      <span class="vpn"><i></i>VPN {bytes(shown ? shown.vpn : total('vpn'))}</span>
      <span class="dpi"><i></i>DPI {bytes(shown ? shown.dpi : total('dpi'))}</span>
    </p>
    <div class="bars" role="img" aria-label={t('Data carried each day', 'Her gün taşınan veri')} onpointerleave={() => (at = null)}>
      {#each days as d, i}
        <div class={['bar', { dim: at !== null && at !== i }]} role="presentation" onpointerenter={() => (at = i)}>
          <span class="vpn" style:height="{(d.vpn / max) * 100}%"></span>
          <span class="dpi" style:height="{(d.dpi / max) * 100}%"></span>
        </div>
      {/each}
    </div>
    <p class="ends num"><span>{days[0].d.toLocaleDateString(loc, { day: 'numeric', month: 'short' })}</span><span>{t('today', 'bugün')}</span></p>
  </div>
</Section>

<Section title={t('Changes', 'Değişimler')}>
  {#each history as h}
    <Row title={modeName(h.mode)} sub={h.error ?? h.by} bad={!!h.error}>
      <span class="when num">{new Date(h.at * 1000).toLocaleString(loc, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })}</span>
    </Row>
  {:else}
    <Empty>{t('Changes of mode are listed here, with who made them.', 'Mod değişimleri, kimin yaptığıyla birlikte burada sıralanır.')}</Empty>
  {/each}
</Section>

<style>
  .chart { padding: 16px 18px 12px; }
  .legend { display: flex; gap: 20px; color: var(--muted); }
  .legend b { color: var(--text); font-weight: 560; }
  .legend i { display: inline-block; width: 10px; height: 10px; border-radius: 3px; background: var(--mode); margin-right: 8px; }
  .bars { display: flex; height: 140px; margin-top: 14px; border-bottom: 1px solid var(--line); }
  .bar { flex: 1; display: flex; flex-direction: column; justify-content: flex-end; gap: 2px; padding: 0 2px; transition: opacity var(--fast); }
  .bar.dim { opacity: 0.45; }
  .bar span { background: var(--mode); border-radius: 3px 3px 0 0; }
  .bar span + span { border-radius: 0; }
  .ends { display: flex; justify-content: space-between; color: var(--faint); font-size: 0.82rem; padding-top: 5px; }
  .when { color: var(--muted); font-size: 0.9rem; }
</style>
