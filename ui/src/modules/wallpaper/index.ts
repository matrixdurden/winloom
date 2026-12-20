import { Wallpaper } from '@lucide/svelte'
import type { Manifest } from '$lib/types'

export default {
  id: 'wallpaper',
  name: { en: 'Wallpaper', tr: 'Duvar kâğıdı' },
  about: { en: 'Live wallpapers behind your icons: shaders, photos, video, and a clock if you like', tr: 'Simgelerin arkasında canlı duvar kâğıdı: shader, fotoğraf, video; istersen üstünde saat' },
  icon: Wallpaper,
  group: 'desktop',
  page: () => import('./Page.svelte'),
} satisfies Manifest
