<script lang="ts">
  import { call, run, t, toast } from '$lib/app.svelte'
  import { Drafts } from '$lib/drafts.svelte'
  import { Empty, Note, Row, Section, Select } from '$kit'
  import AppIcon from './AppIcon.svelte'
  import type { App, AudioState, Levels } from './types'
  import Volume from './Volume.svelte'

  let { s, live }: { s: AudioState; live: Levels } = $props()
  const drafts = new Drafts()
  const level = (a: App, v: number) => drafts.set(a.key, v, (level) => call('audio', 'app', { key: a.key, level }).catch((e) => toast(String(e), true)))
  const outputs = $derived([{ value: '', name: t('Default output', 'Varsayılan çıkış') }, ...s.outputs.map((d) => ({ value: d.id, name: d.name }))])
</script>

{#if s.waiting.length}<Note>{t(`Set by the preset once open: ${s.waiting.join(', ')}`, `Açılınca düzendeki sesi alacak: ${s.waiting.join(', ')}`)}</Note>{/if}
<Section title={t('Apps', 'Uygulamalar')}>
  {#each s.apps as a (a.key)}
    <Row title={a.name} sub={a.active ? t('In use', 'Ses kullanıyor') : undefined}>
      {#snippet lead()}<AppIcon path={a.path} />{/snippet}
      {#if s.routing && a.path}
        <Select label={t(`Output of ${a.name}`, `${a.name}: çıkış`)} value={a.output ?? ''} options={outputs} onchange={(v) => run('audio', 'app_output', { key: a.key, output: v || null })} />
      {/if}
      <Volume name={a.name} level={drafts.get(a.key, a.level)} muted={a.muted} peak={live.app[a.key] ?? 0} onlevel={(v) => level(a, v)} onmute={(muted) => run('audio', 'app', { key: a.key, muted })} />
    </Row>
  {:else}
    <Empty>{t('No app has made a sound yet.', 'Henüz ses çıkaran uygulama yok.')}</Empty>
  {/each}
</Section>
