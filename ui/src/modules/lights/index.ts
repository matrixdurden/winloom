import { Lightbulb } from '@lucide/svelte'
import type { Manifest } from '$lib/types'

export default {
  id: 'lights',
  name: { en: 'Lights', tr: 'Işıklar' },
  about: { en: 'Bluetooth LED lights: colour, scenes, music, the screen’s colour, weekly schedule', tr: 'Bluetooth LED ışıklar: renk, sahneler, müzik, ekranın rengi, haftalık zamanlama' },
  icon: Lightbulb,
  group: 'device',
  page: () => import('./Page.svelte'),
} satisfies Manifest
