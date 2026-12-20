<script lang="ts">
  import { AudioLines, Cable, Check, Headphones, Headset, Mic, MonitorSpeaker, Speaker } from '@lucide/svelte'
  import { call, run, t, toast } from '$lib/app.svelte'
  import { Drafts } from '$lib/drafts.svelte'
  import { Button, Empty, Row, Section, Select, Toggle } from '$kit'
  import type { AudioState, Device, Levels } from './types'
  import Volume from './Volume.svelte'

  let { s, live }: { s: AudioState; live: Levels } = $props()
  const icons = { headphones: Headphones, headset: Headset, mic: Mic, screen: MonitorSpeaker, line: Cable, speakers: Speaker }
  const drafts = new Drafts()
  const level = (d: Device, v: number) => drafts.set(d.id, v, (level) => call('audio', 'level', { id: d.id, level }).catch((e) => toast(String(e), true)))
  const config = (patch: Partial<AudioState['config']>) => run('audio', 'config', patch)
  const skip = (id: string) => config({ skip: s.config.skip.includes(id) ? s.config.skip.filter((x) => x !== id) : [...s.config.skip, id] })
  const says = (d: Device) => [d.role, d.default && t('in use', 'kullanılan'), s.config.calls && d.calls && t('for calls', 'aramalarda')].filter(Boolean).join(' · ')
</script>

{#snippet list(devices: Device[], mic: boolean)}
  {#each devices as d (d.id)}
    <Row icon={icons[d.kind]} title={d.name} sub={says(d)} active={d.default} onclick={() => d.default || run('audio', 'default', { id: d.id })}>
      {#if mic}
        {const on = $derived(s.listening === d.id)}
        <Button kind={on ? 'primary' : 'ghost'} icon={AudioLines} label={on ? t('Stop trying it', 'Denemeyi bitir') : t('Try it: speak and watch the meter', 'Dene: konuş ve ölçere bak')} onclick={() => run('audio', 'listen', { id: on ? null : d.id })} />
      {/if}
      <Volume name={d.name} {mic} level={drafts.get(d.id, d.level)} muted={d.muted} peak={live.device[d.id] ?? 0} onlevel={(v) => level(d, v)} onmute={(muted) => run('audio', 'mute', { id: d.id, muted })} />
    </Row>
  {:else}
    <Empty>{mic ? t('No microphone is connected.', 'Takılı mikrofon yok.') : t('No output is connected.', 'Takılı çıkış yok.')}</Empty>
  {/each}
{/snippet}

{#snippet calls(devices: Device[], label: string)}
  <Select {label} value={devices.find((d) => d.calls)?.id ?? ''} options={devices.map((d) => ({ value: d.id, name: d.name }))} onchange={(id) => run('audio', 'default', { id, calls: true })} />
{/snippet}

<Section title={t('Outputs', 'Çıkışlar')}>{@render list(s.outputs, false)}</Section>
<Section title={t('Microphones', 'Mikrofonlar')}>
  {#snippet end()}
    {const off = $derived(s.inputs.length > 0 && s.inputs.every((d) => d.muted))}
    {#if s.inputs.length}<Button onclick={() => run('audio', 'mute_mics')}>{off ? t('Turn all on', 'Hepsini aç') : t('Turn all off', 'Hepsini kapat')}</Button>{/if}
  {/snippet}
  {@render list(s.inputs, true)}
</Section>

<Section title={t('Behaviour', 'Davranış')}>
  <Row title={t('Pause music when headphones go', 'Kulaklık çıkınca müziği duraklat')} sub={t('It does not go on from the speakers', 'Hoparlörden çalmaya devam etmez')}>
    <Toggle label={t('Pause music when headphones go', 'Kulaklık çıkınca müziği duraklat')} on={s.config.pause} onchange={(pause) => config({ pause })} />
  </Row>
  <Row title={t('Show shortcuts on screen', 'Kısayolun yaptığını ekranda göster')} sub={t('The new output, microphone on or off', 'Yeni çıkış, mikrofon açık ya da kapalı')}>
    <Toggle label={t('Show shortcuts on screen', 'Kısayolun yaptığını ekranda göster')} on={s.config.osd} onchange={(osd) => config({ osd })} />
  </Row>
  <Row title={t('Separate device for calls', 'Aramalar için ayrı aygıt')} sub={t('Discord, Teams and the like can use another one', 'Discord, Teams gibi uygulamalar başka aygıt kullanabilir')}>
    <Toggle label={t('Separate device for calls', 'Aramalar için ayrı aygıt')} on={s.config.calls} onchange={(calls) => config({ calls })} />
  </Row>
  {#if s.config.calls}
    <Row title={t('Output for calls', 'Aramaların çıkışı')}>{@render calls(s.outputs, t('Output for calls', 'Aramaların çıkışı'))}</Row>
    <Row title={t('Microphone for calls', 'Aramaların mikrofonu')}>{@render calls(s.inputs, t('Microphone for calls', 'Aramaların mikrofonu'))}</Row>
  {/if}
  {#if s.outputs.length > 1 || s.inputs.length > 1}
    <Row title={t('Devices the “next” shortcuts visit', '“Sonraki” kısayollarının gezdiği aygıtlar')} sub={t('Click to leave one out', 'Atlamak istediğine tıkla')}>
      {#snippet below()}
        <div class="chips">
          {#each [...(s.outputs.length > 1 ? s.outputs : []), ...(s.inputs.length > 1 ? s.inputs : [])] as d (d.id)}
            {const on = $derived(!s.config.skip.includes(d.id))}
            <button class={{ on }} aria-pressed={on} onclick={() => skip(d.id)}>{#if on}<Check size={14} />{/if}{d.name}</button>
          {/each}
        </div>
      {/snippet}
    </Row>
  {/if}
</Section>

<style>
  .chips { display: flex; flex-wrap: wrap; gap: 8px; }
  .chips button { display: flex; align-items: center; gap: 6px; max-width: 100%; padding: 4px 11px; border-radius: var(--r-s); border: 1px solid var(--line); color: var(--muted); font-size: 0.9rem; }
  .chips button:hover { background: var(--hover); }
  .chips .on { color: var(--text); background: var(--raised); }
</style>
