import { Waypoints } from '@lucide/svelte'
import type { Manifest } from '$lib/types'

export default {
  id: 'tunnel',
  name: { en: 'VPN', tr: 'VPN' },
  about: { en: 'Past network blocks, on the days and hours you choose', tr: 'Ağ engellerinin ötesine, seçtiğin günlerde ve saatlerde' },
  icon: Waypoints,
  group: 'network',
  page: () => import('./Page.svelte'),
  tile: () => import('./Tile.svelte'),
} satisfies Manifest
