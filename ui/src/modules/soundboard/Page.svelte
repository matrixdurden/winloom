<script lang="ts">
  import { Drum } from '@lucide/svelte'
  import { on, run, t, toast } from '$lib/app.svelte'
  import type { ModuleInfo } from '$lib/types'
  import { Button, Note, Page } from '$kit'
  import Find from './Find.svelte'
  import Setup from './Setup.svelte'
  import Sounds from './Sounds.svelte'
  import type { BoardState } from './types'

  let { m }: { m: ModuleInfo } = $props()
  const s = $derived(m.state as BoardState)
  let tab = $state('sounds')
  let category = $state('')

  $effect(() => {
    void run('soundboard', 'look')
    return on('soundboard', 'error', (e: string) => toast(e, true))
  })
</script>

<Page icon={Drum} name={t('Soundboard', 'Ses paneli')} bind:tab tabs={[{ id: 'sounds', name: t('Sounds', 'Sesler') }, { id: 'find', name: t('Find', 'Bul') }, { id: 'setup', name: t('Settings', 'Ayarlar') }]}>
  {#if tab !== 'setup' && s.mic.link === 'detached'}
    <Note tone={s.mic.installed ? 'warn' : 'plain'}>
      {s.mic.busy ? t('Connecting to the microphone…', 'Mikrofona bağlanıyor…') : s.mic.installed ? t(`${s.mic.name} is not connected: only you hear the sounds.`, `${s.mic.name} bağlı değil: sesleri yalnızca sen duyarsın.`) : t('Only you hear the sounds until you connect the microphone.', 'Mikrofonu bağlayana dek sesleri yalnızca sen duyarsın.')}
      {#snippet end()}<Button disabled={s.mic.busy} onclick={() => (tab = 'setup')}>{t('Connect', 'Bağla')}</Button>{/snippet}
    </Note>
  {/if}
  {#if tab === 'sounds'}<Sounds {s} bind:category />{:else if tab === 'find'}<Find {s} {category} />{:else}<Setup {s} />{/if}
</Page>
