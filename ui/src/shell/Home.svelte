<script lang="ts">
  import { House } from '@lucide/svelte'
  import { app, command, go, manifests, ordered, t } from '$lib/app.svelte'
  import type { Summary } from '$lib/types'
  import { Button, Empty, Page } from '$kit'

  const on = $derived(ordered().filter((m) => m.on))
  // Özetler modüllerin kendi olaylarıyla gelmez; ana sayfa açıkken tazelenir.
  $effect(() => {
    const load = async () => {
      const s = await command<Record<string, Summary | null>>('summaries')
      for (const m of app.snap.modules) if (s && m.id in s) m.summary = s[m.id]
    }
    load()
    const timer = setInterval(load, 2500)
    return () => clearInterval(timer)
  })
</script>

<Page icon={House} name={t('Home', 'Ana sayfa')}>
  {#if !on.length}
    <Empty>
      {t('No module is on yet. Turn on the ones you want; the rest stay out of the way.', 'Henüz açık modül yok. İstediklerini aç; gerisi karşına çıkmaz.')}
      {#snippet action()}<Button kind="primary" onclick={() => go('modules')}>{t('Choose modules', 'Modülleri seç')}</Button>{/snippet}
    </Empty>
  {/if}
  {#each on.filter((m) => manifests[m.id].tile) as m (m.id)}
    {#await manifests[m.id].tile!() then { default: Tile }}<Tile {m} />{/await}
  {/each}
  <div class="grid">
    {#each on.filter((m) => !manifests[m.id].tile) as m (m.id)}
      {const x = $derived(manifests[m.id])}
      {const Icon = $derived(x.icon)}
      <button onclick={() => go(m.id)}>
        <span class="head"><Icon size={17} strokeWidth={1.75} />{t(x.name.en, x.name.tr)}</span>
        <span class="value {m.summary?.tone ?? ''}">{m.summary?.value ?? '–'}</span>
        <span class="detail">{m.summary?.detail ?? ''}</span>
      </button>
    {/each}
  </div>
</Page>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(215px, 1fr)); gap: 12px; }
  button { display: flex; flex-direction: column; gap: 2px; padding: 15px 17px 14px; min-height: 122px; min-width: 0; border-radius: var(--r); background: var(--surface); border: 1px solid var(--line); transition: border-color var(--fast); }
  button:hover { border-color: var(--faint); }
  .head { display: flex; align-items: center; gap: 9px; color: var(--muted); font-size: 0.92rem; margin-bottom: auto; }
  .value { font-size: 1.32rem; font-weight: 590; letter-spacing: -0.015em; margin-top: 16px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 100%; }
  .warn { color: var(--warn); }
  .bad { color: var(--bad); }
  .detail { color: var(--muted); font-size: 0.89rem; min-height: 1.3em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 100%; }
</style>
