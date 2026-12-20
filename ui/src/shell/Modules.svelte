<script lang="ts">
  import { LayoutGrid } from '@lucide/svelte'
  import { app, command, go, manifests, setPrefs, t } from '$lib/app.svelte'
  import { Note, Page, Row, Section, Toggle } from '$kit'

  const groups = [
    { id: 'network', name: () => t('Network', 'Ağ') },
    { id: 'desktop', name: () => t('Desktop', 'Masaüstü') },
    { id: 'sound', name: () => t('Sound', 'Ses') },
    { id: 'device', name: () => t('Devices and input', 'Aygıtlar ve giriş') },
  ]
  // Karşılama yalnızca ilk açılışta; görülünce bir daha çıkmaz.
  const first = !app.snap.prefs.welcomed
  if (first) setPrefs({ welcomed: true })
  let busy = $state<string | null>(null)
  async function set(id: string, on: boolean) {
    busy = id
    await command('module_set', { id, on })
    busy = null
  }
</script>

<Page icon={LayoutGrid} name={t('Modules', 'Modüller')}>
  {#if first}
    <Note>{t('Welcome. Every tool starts off: turn on the ones you want, and the rest neither run nor show up. You can change this any time.', 'Hoş geldin. Her araç kapalı başlar: istediklerini aç, gerisi ne çalışır ne karşına çıkar. Bunu istediğin zaman değiştirebilirsin.')}</Note>
  {/if}
  {#each groups as g (g.id)}
    {const list = $derived(app.snap.modules.filter((m) => manifests[m.id]?.group === g.id))}
    {#if list.length}
      <Section title={g.name()}>
        {#each list as m (m.id)}
          {const x = $derived(manifests[m.id])}
          <Row title={t(x.name.en, x.name.tr)} sub={m.error ?? t(x.about.en, x.about.tr)} bad={!!m.error} icon={x.icon} onclick={m.on ? () => go(m.id) : undefined}>
            <Toggle on={m.on} label={t(x.name.en, x.name.tr)} disabled={busy === m.id} onchange={(on) => set(m.id, on)} />
          </Row>
        {/each}
      </Section>
    {/if}
  {/each}
</Page>
