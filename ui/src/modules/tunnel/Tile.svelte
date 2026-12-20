<script lang="ts">
  import { go, t } from '$lib/app.svelte'
  import type { ModuleInfo } from '$lib/types'
  import { Button, Section } from '$kit'
  import Status from './Status.svelte'
  import Weave from './Weave.svelte'
  import type { TunnelState } from './types'

  let { m }: { m: ModuleInfo } = $props()
  const s = $derived(m.state as TunnelState)
</script>

<Section title="VPN">
  {#snippet end()}<Button kind="ghost" onclick={() => go('tunnel')}>{t('Open', 'Aç')}</Button>{/snippet}
  <Status {s} />
  {#if s.config.schedule.on}<Weave plan={s.plan} />{/if}
</Section>
