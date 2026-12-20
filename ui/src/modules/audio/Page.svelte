<script lang="ts">
  import { Volume2 } from '@lucide/svelte'
  import { call, on, t } from '$lib/app.svelte'
  import type { ModuleInfo } from '$lib/types'
  import { Page } from '$kit'
  import Devices from './Devices.svelte'
  import Mixer from './Mixer.svelte'
  import Presets from './Presets.svelte'
  import type { AudioState, Levels } from './types'

  let { m }: { m: ModuleInfo } = $props()
  const s = $derived(m.state as AudioState)
  let tab = $state('devices')
  let live = $state.raw<Levels>({ device: {}, app: {} })

  // Ölçerler yalnızca sayfa açıkken gelir: birkaç saniyede bir "bakıyorum" denir.
  $effect(() => {
    const look = (on: boolean) => void call('audio', 'watch', { on }).catch(() => {})
    look(true)
    const timer = setInterval(() => look(!document.hidden), 4000)
    const off = on('audio', 'levels', (l: Levels) => (live = l))
    return () => {
      clearInterval(timer)
      off()
      look(false)
    }
  })
</script>

<Page icon={Volume2} name={t('Sound', 'Ses')} bind:tab tabs={[{ id: 'devices', name: t('Devices', 'Aygıtlar') }, { id: 'mixer', name: t('Mixer', 'Karıştırıcı') }, { id: 'presets', name: t('Presets', 'Düzenler') }]}>
  {#if tab === 'devices'}<Devices {s} {live} />{:else if tab === 'mixer'}<Mixer {s} {live} />{:else}<Presets {s} />{/if}
</Page>
