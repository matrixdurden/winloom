<script lang="ts">
  import { Camera, Check, Pencil, Trash2, X } from '@lucide/svelte'
  import { go, run, t, toast } from '$lib/app.svelte'
  import { Drafts } from '$lib/drafts.svelte'
  import { Button, Empty, Field, Note, Row, Section, Select, Slider } from '$kit'
  import { percent, type AudioState, type DeviceRef, type Preset } from './types'

  let { s }: { s: AudioState } = $props()
  const presets = $derived(s.config.presets)
  const drafts = new Drafts()
  let name = $state('')
  let editing = $state<number | null>(null)

  async function add() {
    const n = name.trim()
    if (!n || (await run('audio', 'preset_new', { name: n })) === undefined) return
    name = ''
    toast(t('Saved: devices and app levels as they are now', 'Kaydedildi: aygıtlar ve uygulama düzeyleri şu anki gibi'))
  }
  async function apply(p: Preset) {
    const missing = await run<string[]>('audio', 'preset', { id: p.id, quiet: true })
    if (missing?.length) toast(t(`Not connected: ${missing.join(', ')}`, `Takılı değil: ${missing.join(', ')}`), true)
  }
  const set = (p: Preset, patch: Partial<Preset>) => run('audio', 'preset_set', { preset: { ...$state.snapshot(p), ...patch } })
  const setApp = (p: Preset, key: string, level: number) => drafts.set(p.id + key, level, (level) => set(p, { apps: p.apps.map((a) => (a.key === key ? { ...a, level } : a)) }))
  const says = (p: Preset) =>
    [
      p.output && p.output.name + (p.output_level !== null ? ` ${percent(p.output_level)}` : ''),
      p.input?.name,
      p.apps.length && t(`${p.apps.length} apps`, `${p.apps.length} uygulama`),
      p.plugged && t(`when ${p.plugged.name} is plugged in`, `${p.plugged.name} takılınca`),
    ].filter(Boolean).join(' · ')

  /** Aygıt seçenekleri: takılı olmayan ama düzende duran da listede kalır. */
  const options = (list: DeviceRef[], now: DeviceRef | null, none: string) => {
    const refs = list.map(({ id, name }) => ({ id, name }))
    if (now && !refs.some((d) => d.name === now.name)) refs.push({ id: now.id, name: t(`${now.name} (not connected)`, `${now.name} (takılı değil)`) })
    return [{ value: '', name: none }, ...refs.map((d) => ({ value: d.id, name: d.name }))]
  }
  const at = (list: DeviceRef[], now: DeviceRef | null) => (now ? (list.find((d) => d.id === now.id) ?? list.find((d) => d.name === now.name) ?? now).id : '')
  const ref = (list: DeviceRef[], now: DeviceRef | null, id: string) => {
    const d = list.find((d) => d.id === id)
    return d ? { id: d.id, name: d.name } : now?.id === id ? now : null
  }
</script>

{#snippet device(label: string, none: string, list: DeviceRef[], now: DeviceRef | null, pick: (d: DeviceRef | null) => void)}
  <label><span>{label}</span><Select {label} value={at(list, now)} options={options(list, now, none)} onchange={(id) => pick(ref(list, now, id))} /></label>
{/snippet}

<Section title={t('New preset', 'Yeni düzen')} hint={t('It remembers the output, the microphone and the level of every app as they are now.', 'Çıkışı, mikrofonu ve her uygulamanın düzeyini şu anki haliyle saklar.')}>
  <Row title={t('Name', 'Ad')}>
    <Field label={t('Name', 'Ad')} placeholder={t('Game', 'Oyun')} bind:value={name} onenter={add} />
    <Button kind="primary" disabled={!name.trim()} onclick={add}>{t('Save', 'Kaydet')}</Button>
  </Row>
</Section>

<Section title={t('Presets', 'Düzenler')}>
  {#each presets as p (p.id)}
    {const open = $derived(editing === p.id)}
    {const active = $derived(s.active.includes(p.id))}
    <Row title={p.name} sub={says(p)} {active}>
      {#if active}<span class="on"><Check size={16} />{t('In use', 'Kullanılıyor')}</span>{:else}<Button onclick={() => apply(p)}>{t('Apply', 'Uygula')}</Button>{/if}
      <Button kind="ghost" icon={open ? X : Pencil} label={open ? t('Close', 'Kapat') : t(`Edit ${p.name}`, `${p.name}: düzenle`)} onclick={() => (editing = open ? null : p.id)} />
      {#snippet below()}
        {#if open}
          <div class="form">
            <label><span>{t('Name', 'Ad')}</span><Field label={t('Name', 'Ad')} value={p.name} onchange={(v) => v.trim() && set(p, { name: v.trim() })} /></label>
            {@render device(t('Output', 'Çıkış'), t('Leave as it is', 'Olduğu gibi kalsın'), s.outputs, p.output, (output) => set(p, { output }))}
            {#if p.output_level !== null}
              <label><span>{t('Output level', 'Çıkış düzeyi')}</span><Slider label={t('Output level', 'Çıkış düzeyi')} value={drafts.get(`${p.id}`, p.output_level)} text={percent(drafts.get(`${p.id}`, p.output_level))} oninput={(v) => drafts.set(`${p.id}`, v, (output_level) => set(p, { output_level }))} /></label>
            {/if}
            {@render device(t('Microphone', 'Mikrofon'), t('Leave as it is', 'Olduğu gibi kalsın'), s.inputs, p.input, (input) => set(p, { input }))}
            {@render device(t('Apply by itself when plugged in', 'Takılınca kendiliğinden uygula'), t('Never', 'Hiçbiri'), [...s.outputs, ...s.inputs], p.plugged, (plugged) => set(p, { plugged }))}
            {#each p.apps as a (a.key)}
              {const v = $derived(drafts.get(p.id + a.key, a.level))}
              <div class="app">
                <span>{a.name}{#if a.output}<small>{a.output.name}</small>{/if}</span>
                <Slider label={a.name} value={v} text={a.muted ? t('muted', 'sessiz') : percent(v)} oninput={(v) => setApp(p, a.key, v)} />
                <Button kind="ghost" icon={X} label={t(`Leave ${a.name} out`, `${a.name}: düzenden çıkar`)} onclick={() => set(p, { apps: p.apps.filter((x) => x.key !== a.key) })} />
              </div>
            {/each}
            <div class="end">
              <Button icon={Camera} onclick={() => run('audio', 'preset_capture', { id: p.id })}>{t('Replace with the current sound', 'Şu anki sesle değiştir')}</Button>
              <Button kind="danger" icon={Trash2} onclick={() => run('audio', 'preset_delete', { id: p.id })}>{t('Delete', 'Sil')}</Button>
            </div>
          </div>
        {/if}
      {/snippet}
    </Row>
  {:else}
    <Empty>{t('Set the sound the way you like it for a game or a meeting, then save it above.', 'Sesi oyun ya da toplantı için istediğin gibi ayarla, sonra yukarıdan kaydet.')}</Empty>
  {/each}
</Section>
{#if presets.length}
  <Note>{t('A preset can have a shortcut.', 'Düzenlere kısayol verebilirsin.')}{#snippet end()}<Button onclick={() => go('settings')}>{t('Shortcuts', 'Kısayollar')}</Button>{/snippet}</Note>
{/if}

<style>
  .on { display: flex; align-items: center; gap: 6px; color: var(--good); font-size: 0.92rem; }
  .form { display: flex; flex-direction: column; gap: 10px; padding-top: 4px; }
  label, .app { display: flex; align-items: center; gap: 12px; min-height: 2.15rem; }
  label > span, .app > span { flex: 1; min-width: 0; color: var(--muted); }
  .app > span { color: var(--text); display: flex; flex-direction: column; }
  small { color: var(--muted); font-size: 0.85rem; }
  .end { display: flex; flex-wrap: wrap; gap: 8px; justify-content: flex-end; padding-top: 6px; }
</style>
