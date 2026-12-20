<!-- Bütün duvar kâğıtları. Küçük resimler durur; üstüne gelinen canlanır. -->
<script lang="ts">
  import { Check, Code, ImageOff, Images, ImagePlus, Monitor, Trash2, Video } from '@lucide/svelte'
  import { run, t } from '$lib/app.svelte'
  import { Section } from '$kit'
  import Layer from './Layer.svelte'
  import { demoFeed } from './feed'
  import { builtin, builtinName, type WallpaperState } from './list'
  import { thumb } from './thumb'

  let { s, chosen, choose, write }: { s: WallpaperState; chosen: string; choose: (id: string) => void; write: () => void } = $props()

  let hot = $state('')
  let wait: ReturnType<typeof setTimeout>
  const enter = (id: string) => (clearTimeout(wait), (wait = setTimeout(() => (hot = id), 180)))
  const leave = () => (clearTimeout(wait), (hot = ''))
  const feed = demoFeed()

  const ready = $derived(builtin.map((id) => ({ id, name: t(builtinName(id).en, builtinName(id).tr) })))
  async function add(video: boolean) {
    const id = await run<string | null>('wallpaper', 'open_files', { video })
    if (id) choose(id)
  }
  async function folder() {
    if (s.photos.folder || (await run<string | null>('wallpaper', 'folder'))) choose('photos')
  }
  const remove = (id: string) => run('wallpaper', id.startsWith('own:') ? 'shader_remove' : 'media_remove', { id })
</script>

{#snippet tile(id: string, name: string, kind: 'shader' | 'photos' | 'photo' | 'video' | 'none', url?: string | null, key = '')}
  <div class={['tile', { on: chosen === id }]} role="presentation" onpointerenter={() => kind !== 'none' && enter(id)} onpointerleave={leave}>
    <button class="pick" aria-pressed={chosen === id} onclick={() => (id === 'photos' ? folder() : choose(id))}>
      <span class="view">
        {#if kind === 'shader'}
          {#await thumb(id, key, s.values[id]) then src}{#if src}<img {src} alt="" />{:else}<span class="blank"><Code size={26} strokeWidth={1.4} /></span>{/if}{/await}
        {:else if kind === 'video' && url}
          <video src="{url}#t=1" muted preload="metadata"></video>
        {:else if url}
          <img src={url} alt="" loading="lazy" />
        {:else}
          <span class="blank">{#if kind === 'none'}<Monitor size={26} strokeWidth={1.4} />{:else if kind === 'photos'}<Images size={26} strokeWidth={1.4} />{:else}<ImageOff size={26} strokeWidth={1.4} />{/if}</span>
        {/if}
        {#if hot === id && (kind === 'shader' || kind === 'video')}<Layer {id} {s} values={s.values[id]} scale={0.8} inputs={feed} />{/if}
        {#if chosen === id}<span class="tick"><Check size={14} strokeWidth={3} /></span>{/if}
      </span>
      <span class="name">{name}</span>
    </button>
    {#if id.startsWith('own:') || id.startsWith('file:')}<button class="x" title={t('Remove from here', 'Buradan kaldır')} aria-label={t(`Remove ${name}`, `${name}: kaldır`)} onclick={() => remove(id)}><Trash2 size={14} /></button>{/if}
  </div>
{/snippet}

<Section title={t('Live', 'Canlı')} plain>
  <div class="grid">
    {#each ready as x (x.id)}{@render tile(x.id, x.name, 'shader')}{/each}
  </div>
</Section>

{#snippet more(Icon: typeof Code, name: string, onclick: () => void)}
  <button class="more" {onclick}><span class="view"><span class="blank"><Icon size={24} strokeWidth={1.5} /></span></span><span class="name">{name}</span></button>
{/snippet}

<Section title={t('Yours', 'Seninkiler')} hint={t('You can also drop photos and videos on this window.', 'Fotoğraf ve videoları bu pencereye sürükleyip de bırakabilirsin.')} plain>
  <div class="grid">
    {@render tile('photos', s.photos.folder ? t(`Photos from a folder (${s.show.count})`, `Klasörden fotoğraflar (${s.show.count})`) : t('Photos from a folder…', 'Klasörden fotoğraflar…'), 'photos', s.show.now)}
    {#each s.media as x (x.id)}{@render tile(x.id, x.missing ? t(`${x.name} (missing)`, `${x.name} (dosya yok)`) : x.name, x.video ? 'video' : 'photo', x.missing ? null : x.url)}{/each}
    {#each s.own as x (x.id)}{@render tile(x.id, x.name, 'shader', null, String(x.at))}{/each}
    {@render tile('', t('Windows’ own', 'Windows’un kendisi'), 'none')}
    {@render more(ImagePlus, t('Add photo', 'Fotoğraf ekle'), () => add(false))}
    {@render more(Video, t('Add video', 'Video ekle'), () => add(true))}
    {@render more(Code, t('Write a shader', 'Shader yaz'), write)}
  </div>
</Section>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); gap: 14px; }
  .tile { position: relative; min-width: 0; }
  .pick { display: block; width: 100%; }
  .view { position: relative; display: block; aspect-ratio: 16 / 10; border-radius: var(--r); overflow: hidden; background: var(--raised); box-shadow: inset 0 0 0 1px var(--line); transition: box-shadow var(--fast); }
  .view img, .view video { width: 100%; height: 100%; object-fit: cover; display: block; }
  .tile:hover .view { box-shadow: 0 0 0 2px var(--faint); }
  .tile.on .view { box-shadow: 0 0 0 3px var(--accent); }
  .blank { position: absolute; inset: 0; display: grid; place-items: center; color: var(--faint); }
  .more { display: block; width: 100%; color: var(--muted); }
  .more .view { background: none; box-shadow: inset 0 0 0 1.5px var(--line); outline: 1.5px dashed var(--line); outline-offset: -1.5px; }
  .more:hover { color: var(--accent); }
  .more .blank { color: inherit; }
  .tick { position: absolute; top: 9px; right: 9px; width: 24px; height: 24px; border-radius: 50%; display: grid; place-items: center; background: var(--accent); color: var(--on-accent); }
  .name { display: block; padding: 8px 4px 0; font-weight: 510; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .x { position: absolute; top: 8px; left: 8px; width: 28px; height: 28px; border-radius: 50%; display: grid; place-items: center; background: var(--float); color: var(--muted); opacity: 0; transition: opacity var(--fast); }
  .tile:hover .x, .x:focus-visible { opacity: 1; }
</style>
