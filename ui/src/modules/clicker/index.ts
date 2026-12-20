import { MousePointerClick } from '@lucide/svelte'
import type { Manifest } from '$lib/types'

export default {
  id: 'clicker',
  name: { en: 'Clicker', tr: 'Tıklayıcı' },
  about: { en: 'Repeats clicks, keys or a recording while you hold a key', tr: 'Bir tuşa bastıkça tıklamayı, tuşu ya da kaydını yineler' },
  icon: MousePointerClick,
  group: 'device',
  page: () => import('./Page.svelte'),
} satisfies Manifest
