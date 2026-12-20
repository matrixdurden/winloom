<!-- Şu an ne açık, ne hızda; mod seçimi. Sayfada ve ana sayfadaki kutucukta aynı parça. -->
<script lang="ts">
  import { run, t } from '$lib/app.svelte'
  import { Seg, Spark } from '$kit'
  import { bytes, clock, dayText, modeName, modes, spanText, type Mode, type TunnelState } from './types'

  let { s }: { s: TunnelState } = $props()
  const st = $derived(s.status)
  const mode = $derived(s.busy ?? st?.mode ?? 'off')
  const last = $derived(s.speed.at(-1) ?? [0, 0])
  const big = $derived.by(() => {
    if (s.busy) return s.busy === 'off' ? t('Turning off…', 'Kapanıyor…') : t(`Turning ${modeName(s.busy)} on…`, `${modeName(s.busy)} açılıyor…`)
    if (st?.phase === 'starting') return t('Connecting…', 'Bağlanıyor…')
    if (mode === 'vpn') return t('VPN is on', 'VPN açık')
    if (mode === 'dpi') return t('DPI is on', 'DPI açık')
    return t('The tunnel is off', 'Tünel kapalı')
  })
  const how = $derived(
    mode === 'vpn'
      ? t(`Through ${st?.server ?? 'your server'}`, `${st?.server ?? 'Sunucun'} üzerinden`)
      : mode === 'dpi'
        ? t('Over your own connection, past the filter', 'Kendi bağlantından, filtreye takılmadan')
        : t('The computer uses its normal connection', 'Bilgisayar normal bağlantısını kullanıyor'),
  )
  const plan = $derived.by(() => {
    const c = s.config
    if (!c.schedule.on) return null
    if (c.hold) {
      const u = c.hold.until
      return t('Chosen by hand', 'Elle seçildi') + (u ? t(`, until ${clock(u.minute)}`, `, ${clock(u.minute)}’e kadar`) : '')
    }
    const n = s.plan.next
    if (!n) return t('The plan has no change ahead', 'Düzende yaklaşan değişim yok')
    const to = n.decision ? modeName(n.decision.mode) : t('free', 'serbest')
    return t(`Next: ${to}, ${dayText(n.date, s.plan)} ${clock(n.minute)} (in ${spanText(n.in)})`, `Sıradaki: ${to}, ${dayText(n.date, s.plan)} ${clock(n.minute)} (${spanText(n.in)} sonra)`)
  })
  const set = (m: Mode) => run('tunnel', 'mode', { mode: m })
</script>

<div class="status {mode}">
  <div class="left">
    <p class="big">{big}</p>
    <p class="how">{how}</p>
    {#if plan}<p class="how">{plan}</p>{/if}
    <div class="seg"><Seg label={t('Mode', 'Mod')} options={modes()} value={mode} disabled={!!s.busy || !st?.installed} onchange={set} /></div>
  </div>
  <div class="right">
    <div class="chart"><Spark a={s.speed.map((x) => x[0])} b={s.speed.map((x) => x[1])} label={t('Speed over the last two minutes', 'Son iki dakikanın hızı')} /></div>
    <dl class="num">
      <div><dt>{t('Down', 'İnen')}</dt><dd>{bytes(last[0])}/{t('s', 'sn')}</dd></div>
      <div><dt>{t('Up', 'Giden')}</dt><dd>{bytes(last[1])}/{t('s', 'sn')}</dd></div>
      <div><dt>{t('Carried', 'Taşınan')}</dt><dd>{s.counts ? bytes(s.counts.down + s.counts.up) : '–'}</dd></div>
      <div><dt>{t('Connections', 'Bağlantı')}</dt><dd>{s.counts?.open ?? '–'}</dd></div>
    </dl>
  </div>
</div>

<style>
  .status { display: flex; flex-wrap: wrap; gap: 22px 36px; padding: 20px 20px 18px; }
  .left { flex: 1 1 280px; display: flex; flex-direction: column; }
  .right { flex: 1 1 320px; min-width: 0; display: flex; flex-direction: column; gap: 12px; }
  .big { font-size: 1.75rem; font-weight: 610; letter-spacing: -0.02em; line-height: 1.2; margin-bottom: 6px; }
  .vpn .big, .dpi .big { color: var(--mode); }
  .how { color: var(--muted); }
  .seg { margin-top: auto; padding-top: 18px; }
  .chart { height: 84px; border-bottom: 1px solid var(--line); }
  dl { margin: 0; display: grid; grid-template-columns: repeat(4, auto); justify-content: space-between; gap: 8px 16px; }
  dt { color: var(--muted); font-size: 0.85rem; }
  dd { margin: 0; font-weight: 560; white-space: nowrap; }
</style>
