<!-- Kanala ne konacağını seçme penceresi. -->
<script lang="ts">
  import { Plus, Trash2 } from '@lucide/svelte'
  import { run, t } from '$lib/app.svelte'
  import { Dialog, Note, Row, Section, Seg, Toggle } from '$kit'
  import Slot from './Slot.svelte'
  import { channel, type Channel, type SectionId } from './format'
  import type { Asset, WallpaperState } from './list'
  import { cubemaps, textures, volumes } from './stock'

  let { n, s, now, used, passes, set, onclose }: { n: number; s: WallpaperState; now: Channel; used: boolean; passes: SectionId[]; set: (c: Channel) => void; onclose: () => void } = $props()

  const files = (kind: Asset['kind']) => s.files.filter((f) => f.kind === kind).map((f) => channel(kind, f.name))
  const groups = $derived([
    { name: t('Pictures', 'Resimler'), add: 'image' as const, list: files('image') },
    { name: t('Videos', 'Videolar'), add: 'video' as const, list: files('video') },
    { name: t('Music', 'Müzik'), add: 'music' as const, list: files('music') },
    { name: t('Live', 'Canlı'), list: [channel('audio'), channel('mic'), channel('webcam'), channel('keyboard')] },
    { name: t('Passes', 'Geçişler'), list: passes.flatMap((p) => ('ABCD'.includes(p) ? [channel('buf', p)] : p === 'cube' ? [channel('cube', 'A')] : [])) },
    { name: t('Textures', 'Dokular'), list: [channel('none'), channel('noise'), ...Object.keys(textures).map((x) => channel('texture', x))] },
    { name: t('Surroundings, for 3D', '3B için çevre'), list: [...Object.keys(cubemaps).map((x) => channel('cubemap', x)), ...files('image').map((c) => channel('cubemap', c.arg))] },
    { name: t('Volumes', 'Hacimler'), list: Object.keys(volumes).map((x) => channel('volume', x)) },
  ])
  const same = (c: Channel) => c.kind === now.kind && (c.arg || '') === (now.arg || '')
  async function add(kind: Asset['kind']) {
    const name = await run<string | null>('wallpaper', 'file_add', { kind })
    if (name) set(channel(kind, name))
  }
  const flips = $derived(now.kind === 'image' || now.kind === 'video' || now.kind === 'webcam')
</script>

<Dialog title={`iChannel${n}`} {onclose}>
  {#if !used && now.kind !== 'none'}
    <Note>{t('The code does not read this channel yet. To show it:', 'Kod bu kanalı henüz okumuyor. Göstermek için:')} <code>fragColor = texture(iChannel{n}, {now.kind === 'cube' || now.kind === 'cubemap' ? 'rayDir' : now.kind === 'volume' ? 'vec3(fragCoord / iResolution.xy, 0.0)' : 'fragCoord / iResolution.xy'});</code></Note>
  {/if}
  {#if now.kind !== 'none'}
    <Section>
      <Row title={t('Between pixels', 'Pikseller arası')}>
        <Seg small label={t('Between pixels', 'Pikseller arası')} value={now.filter} options={[{ value: 'nearest' as const, name: t('Sharp', 'Keskin') }, { value: 'linear' as const, name: t('Smooth', 'Yumuşak') }, { value: 'mipmap' as const, name: 'Mipmap' }]} onchange={(filter) => set({ ...now, filter })} />
      </Row>
      <Row title={t('Past the edge', 'Kenardan sonra')}>
        <Seg small label={t('Past the edge', 'Kenardan sonra')} value={now.wrap} options={[{ value: 'clamp' as const, name: t('Stretches', 'Uzar') }, { value: 'repeat' as const, name: t('Repeats', 'Yinelenir') }]} onchange={(wrap) => set({ ...now, wrap })} />
      </Row>
      {#if flips}<Row title={t('Upright', 'Dik dursun')} sub={t('Shaders count from the bottom; off, the picture is upside down', 'Shader aşağıdan sayar; kapalıyken resim baş aşağıdır')}><Toggle label={t('Upright', 'Dik dursun')} on={now.flip} onchange={(flip) => set({ ...now, flip })} /></Row>{/if}
    </Section>
  {/if}
  {#each groups as g (g.name)}
    {#if g.list.length || g.add}
      <div>
        <h3>{g.name}</h3>
        <div class="grid">
          {#each g.list as c (`${c.kind} ${c.arg}`)}
            <div class="tile">
              <button class={{ on: same(c) }} aria-pressed={same(c)} onclick={() => set(c)}><Slot {c} /></button>
              {#if g.add}<button class="x" title={t('Delete the copy in winloom', 'winloom’daki kopyayı sil')} aria-label={t(`Delete ${c.arg}`, `${c.arg}: sil`)} onclick={() => run('wallpaper', 'file_remove', { name: c.arg })}><Trash2 size={13} /></button>{/if}
            </div>
          {/each}
          {#if g.add}
            {const kind = $derived(g.add)}
            <button class="add" onclick={() => add(kind)}><span><Plus size={20} /></span>{kind === 'image' ? t('Add a picture', 'Resim ekle') : kind === 'video' ? t('Add a video', 'Video ekle') : t('Add music', 'Müzik ekle')}</button>
          {/if}
        </div>
      </div>
    {/if}
  {/each}
</Dialog>

<style>
  h3 { font-size: 0.95rem; font-weight: 580; padding-bottom: 8px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(104px, 1fr)); gap: 10px; }
  .add { padding: 5px; text-align: left; font-size: 0.85rem; color: var(--muted); }
  .add span { display: grid; place-items: center; aspect-ratio: 16 / 10; margin-bottom: 5px; border: 1.5px dashed var(--line); border-radius: var(--r-s); }
  .add:hover { color: var(--accent); }
  code { user-select: text; font: 0.85em 'JetBrains Mono Variable', Consolas, monospace; }
  .tile { position: relative; min-width: 0; }
  .tile > button:first-child { display: block; width: 100%; padding: 5px; border-radius: calc(var(--r-s) + 4px); }
  .tile > button:first-child:hover { background: var(--raised); }
  .tile > .on { box-shadow: 0 0 0 2px var(--accent); }
  .x { position: absolute; top: 9px; right: 9px; width: 24px; height: 24px; display: grid; place-items: center; border-radius: 50%; background: var(--float); color: var(--muted); opacity: 0; }
  .tile:hover .x, .x:focus-visible { opacity: 1; }
</style>
