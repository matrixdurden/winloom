<!-- Seçilen sesin ayarları: ızgarada, döşemenin hemen altında açılır. -->
<script lang="ts">
  import { Play, Square, Trash2, X } from '@lucide/svelte'
  import { call, run, t, toast } from '$lib/app.svelte'
  import { Drafts } from '$lib/drafts.svelte'
  import { Button, Field, KeyInput, Select, Slider, Toggle } from '$kit'
  import type { BoardState, Sound } from './types'
  import Wave from './Wave.svelte'
  let { sound: x, s, progress, onclose }: { sound: Sound; s: BoardState; progress: number | null; onclose: () => void } = $props()
  const drafts = new Drafts()
  const set = (patch: Partial<Sound>) => run('soundboard', 'set', { id: x.id, ...patch })
  const volume = $derived(drafts.get('volume', x.volume))
</script>

<div class="editor">
  <Wave sound={x} {progress} ontrim={(start, end) => set({ start, end })} />
  <div class="fields">
    <label><span>{t('Name', 'Ad')}</span><Field label={t('Name', 'Ad')} value={x.name} onchange={(name) => set({ name })} /></label>
    <div><span>{t('Shortcut', 'Kısayol')}</span><KeyInput label={t('Shortcut', 'Kısayol')} value={x.key} error={s.errors[x.id] ?? null} onchange={(key) => run('soundboard', 'key', { id: x.id, key })} /></div>
    <label><span>{t('Volume', 'Ses düzeyi')}</span><Slider label={t('Volume', 'Ses düzeyi')} value={volume} max={2} step={0.05} text={`%${Math.round(volume * 100)}`} oninput={(v) => drafts.set('volume', v, (volume) => call('soundboard', 'set', { id: x.id, volume }).catch((e) => toast(String(e), true)))} /></label>
    <label><span>{t('Category', 'Kategori')}</span><Select label={t('Category', 'Kategori')} value={x.category} options={[{ value: '', name: t('None', 'Yok') }, ...s.config.categories.map((c) => ({ value: c, name: c }))]} onchange={(category) => set({ category })} /></label>
    <div><span>{t('Repeat until stopped', 'Durdurana dek tekrarla')}</span><Toggle label={t('Repeat until stopped', 'Durdurana dek tekrarla')} on={x.looped} onchange={(looped) => set({ looped })} /></div>
  </div>
  <div class="end">
    <Button kind="danger" icon={Trash2} onclick={() => run('soundboard', 'delete', { id: x.id })}>{t('Delete', 'Sil')}</Button>
    <span></span>
    {#if progress === null}<Button icon={Play} onclick={() => run('soundboard', 'play', { id: x.id })}>{t('Play', 'Çal')}</Button>
    {:else}<Button icon={Square} onclick={() => run('soundboard', 'stop', { id: x.id })}>{t('Stop', 'Durdur')}</Button>{/if}
    <Button icon={X} onclick={onclose}>{t('Close', 'Kapat')}</Button>
  </div>
</div>

<style>
  .editor { grid-column: 1 / -1; display: flex; flex-direction: column; gap: 16px; padding: 16px; background: var(--surface); border: 1px solid var(--accent); border-radius: var(--r); }
  .fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(330px, 1fr)); gap: 10px 36px; }
  .fields > * { display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 2.15rem; }
  .fields > * > span { color: var(--muted); }
  .end { display: flex; gap: 8px; }
  .end span { flex: 1; }
</style>
