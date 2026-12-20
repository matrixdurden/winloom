import { BatteryMedium } from '@lucide/svelte'
import type { Manifest } from '$lib/types'

export default {
  id: 'battery',
  name: { en: 'Battery', tr: 'Pil' },
  about: { en: 'Three gears for a laptop: plugged in, out, survival', tr: 'Dizüstü için üç vites: prizde, dışarıda, hayatta kalma' },
  icon: BatteryMedium,
  group: 'device',
  page: () => import('./Page.svelte'),
} satisfies Manifest
