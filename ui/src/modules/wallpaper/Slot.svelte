<!-- Bir kanalın içindeki: küçük resim ve ad. Kutularda da seçme penceresinde de aynısı. -->
<script lang="ts">
  import { AudioLines, Ban, Box, Camera, Film, Keyboard, Layers, Mic, Music } from '@lucide/svelte'
  import { t } from '$lib/app.svelte'
  import { writeChannel, type Channel } from './format'
  import { fileUrl } from './list'
  import { cubemaps, textures, volumes } from './stock'
  import { sample } from './thumb'
  let { c }: { c: Channel } = $props()

  const icons = { none: Ban, music: Music, audio: AudioLines, mic: Mic, webcam: Camera, keyboard: Keyboard, buf: Layers, cube: Box, video: Film, image: Ban, noise: Ban, texture: Ban, cubemap: Ban, volume: Ban }
  const Icon = $derived(icons[c.kind])
  const url = $derived(fileUrl(c.arg))
  const stock = $derived(c.kind === 'noise' || c.kind === 'texture' || c.kind === 'volume' || (c.kind === 'cubemap' && (!c.arg || c.arg in cubemaps)))
  const read = $derived(c.kind === 'cubemap' ? 'normalize(vec3(u.x - 0.8, u.y - 0.42, -0.8))' : c.kind === 'volume' ? 'vec3(u, 0.2)' : c.arg === 'font' ? 'u).xxxx * vec4(1.0' : 'u')
  const code = $derived(`// iChannel0: ${writeChannel(c)}\nvoid mainImage(out vec4 c, in vec2 p) { vec2 u = p / iResolution.y; c = texture(iChannel0, ${read}); }`)
  const both = (x: { en: string; tr: string } | undefined) => x && t(x.en, x.tr)
  const name = $derived.by(() => {
    switch (c.kind) {
      case 'none': return t('Empty', 'Boş')
      case 'noise': return t('Colour noise', 'Renkli gürültü')
      case 'texture': return both(textures[c.arg]) ?? c.arg
      case 'cubemap': return both(cubemaps[c.arg || 'studio']) ?? c.arg
      case 'volume': return both(volumes[c.arg || 'grey']) ?? c.arg
      case 'buf': return `Buf ${c.arg}`
      case 'cube': return 'Cube A'
      case 'audio': return t('What is playing', 'Çalan ses')
      case 'mic': return t('Microphone', 'Mikrofon')
      case 'webcam': return t('Camera', 'Kamera')
      case 'keyboard': return t('Keyboard', 'Klavye')
      default: return c.arg
    }
  })
</script>

<span class="view">
  {#if stock}
    {#await sample(code) then src}{#if src}<img {src} alt="" />{/if}{/await}
  {:else if c.kind === 'video' && url}
    <video src="{url}#t=1" muted preload="metadata"></video>
  {:else if url && c.kind !== 'music'}
    <img src={url} alt="" loading="lazy" />
  {:else}
    <Icon size={22} strokeWidth={1.5} />
  {/if}
</span>
<span class="name" title={name}>{name}</span>

<style>
  .view { display: grid; place-items: center; aspect-ratio: 16 / 10; border-radius: var(--r-s); overflow: hidden; background: var(--raised); color: var(--muted); box-shadow: inset 0 0 0 1px var(--line); }
  img, video { width: 100%; height: 100%; object-fit: cover; display: block; }
  .name { display: block; padding-top: 5px; font-size: 0.85rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
