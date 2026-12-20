<!-- Işıklar ve ne zaman kendiliğinden ne yapacakları. -->
<script lang="ts">
  import { Trash2 } from '@lucide/svelte'
  import { run, t, toast } from '$lib/app.svelte'
  import { Button, Empty, Field, Row, Section, Toggle } from '$kit'
  import type { Light, LightsState } from './types'
  let { s }: { s: LightsState } = $props()

  const says = (x: Light) => (x.state === 'connected' ? t('Connected', 'Bağlı') : x.state !== 'off' ? t('Connecting…', 'Bağlanılıyor…') : (x.error ?? t('Not connected', 'Bağlı değil')))
  async function find() {
    const n = await run<number | null>('lights', 'find')
    if (n === 0) toast(t('No new light nearby. Is it plugged in, and its phone app closed?', 'Yakında yeni ışık yok. Prizde mi, telefondaki uygulaması kapalı mı?'))
  }
  const options: { id: 'auto' | 'restore' | 'lock_off' | 'exit_off'; title: () => string; sub?: () => string }[] = [
    { id: 'auto', title: () => t('Connect by itself', 'Kendiliğinden bağlan'), sub: () => t('When winloom starts; while connected, the phone app cannot reach the light', 'winloom açılınca; bağlıyken telefondaki uygulama ışığa erişemez') },
    { id: 'restore', title: () => t('Bring back its last look', 'Son hâline getir'), sub: () => t('When the light comes back after being unplugged', 'Işığın fişi çekilip takılınca') },
    { id: 'lock_off', title: () => t('Turn off when I lock the computer', 'Bilgisayarı kilitleyince sönsün'), sub: () => t('And on again when you are back', 'Dönünce yeniden yanar') },
    { id: 'exit_off', title: () => t('Turn off when winloom closes', 'winloom kapanınca sönsün') },
  ]
</script>

<Section title={t('My lights', 'Işıklarım')}>
  {#snippet end()}<Button disabled={s.scanning} onclick={find}>{s.scanning ? t('Searching…', 'Aranıyor…') : t('Find lights', 'Işık ara')}</Button>{/snippet}
  {#each s.lights as x (x.address)}
    <Row title={x.name} sub={says(x)} bad={!!x.error && x.state !== 'connected'}>
      <Button onclick={() => run('lights', x.state === 'off' ? 'connect' : 'disconnect', { address: x.address })}>{x.state === 'off' ? t('Connect', 'Bağlan') : t('Disconnect', 'Bağlantıyı kes')}</Button>
      <Button kind="ghost" icon={Trash2} label={t('Forget this light', 'Bu ışığı unut')} onclick={() => run('lights', 'forget', { address: x.address })} />
      {#snippet below()}<Field wide label={t('Name', 'Ad')} placeholder={t('Its name', 'Adı')} value={x.name} onchange={(name) => name.trim() && run('lights', 'rename', { address: x.address, name })} />{/snippet}
    </Row>
  {:else}
    <Empty>{t('Plug your light in and keep it near the computer. Works with STARLIGHT and lights like it.', 'Işığını prize tak ve bilgisayara yakın tut. STARLIGHT ve benzerleriyle çalışır.')}</Empty>
  {/each}
</Section>

<Section title={t('By itself', 'Kendiliğinden')}>
  {#each options as o (o.id)}
    <Row title={o.title()} sub={o.sub?.()}><Toggle label={o.title()} on={s[o.id]} onchange={(on) => run('lights', 'config', { [o.id]: on })} /></Row>
  {/each}
</Section>
