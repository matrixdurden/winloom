<!-- Klasör yığını: sabitlenmiş klasörün içindekiler, dock'tan ayrılmadan. -->
<script lang="ts">
  import { File, Folder, FolderOpen } from '@lucide/svelte'
  import { call, t } from '$lib/app.svelte'
  import { Button } from '$kit'
  import type { Item } from '../../modules/dock/types'
  import type { Send } from './Menu.svelte'

  let { item, close, send }: { item: Item; close: () => void; send: Send } = $props()

  interface Entry { name: string; path: string; dir: boolean }
  let items = $state.raw<Entry[]>([])
  let total = $state(0)
  let error = $state('')
  $effect(() => {
    call<{ items: Entry[]; total: number }>('dock', 'folder', { path: item.target }).then(
      (r) => ([items, total] = [r.items, r.total]),
      (e) => (error = String(e)),
    )
  })
  /** Görünen öğenin küçük resmi (resimse kendisi). */
  const picture = (path: string) => call<string | null>('dock', 'icon', { path, px: 96, thumb: true })
  function go(path: string) {
    close()
    send('open', { path })
  }
</script>

<div class="stack">
  <header><h2>{item.name}</h2><Button kind="ghost" icon={FolderOpen} onclick={() => go(item.target!)}>{t('Open folder', 'Klasörü aç')}</Button></header>
  {#if error}<p>{error}</p>
  {:else}
    <div class="grid">
      {#each items as f (f.path)}
        <button title={f.name} onclick={() => go(f.path)}>
          <span class="pic">
            {#await picture(f.path)}{:then src}{#if src}<img {src} alt="" />{:else if f.dir}<Folder size={40} strokeWidth={1.3} />{:else}<File size={40} strokeWidth={1.3} />{/if}{:catch}<File size={40} strokeWidth={1.3} />{/await}
          </span>
          <span class="label">{f.name}</span>
        </button>
      {:else}<p>{t('The folder is empty', 'Klasör boş')}</p>{/each}
    </div>
    {#if total > items.length}<p>{t(`${total - items.length} more in the folder`, `Klasörde ${total - items.length} öğe daha var`)}</p>{/if}
  {/if}
</div>

<style>
  .stack { width: 516px; max-height: 520px; display: flex; flex-direction: column; font-size: 13px; }
  header { display: flex; align-items: center; padding: 10px 10px 6px 18px; }
  h2 { flex: 1; font-size: 15px; font-weight: 620; }
  .grid { display: grid; grid-template-columns: repeat(5, 1fr); gap: 2px; padding: 0 8px 10px; overflow: auto; align-content: start; }
  .grid button { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 10px 6px 8px; border-radius: var(--r-s); min-width: 0; }
  .grid button:hover, .grid button:focus-visible { background: var(--hover); outline-offset: -2px; }
  .pic { width: 52px; height: 52px; display: grid; place-items: center; color: var(--muted); }
  .pic img { width: 100%; height: 100%; object-fit: contain; }
  .label { width: 100%; text-align: center; line-height: 1.25; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
  p { padding: 8px 18px 14px; color: var(--muted); text-align: center; grid-column: 1 / -1; }
</style>
