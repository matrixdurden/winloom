import { Volume2 } from '@lucide/svelte'
import type { Manifest } from '$lib/types'

export default {
  id: 'audio',
  name: { en: 'Sound', tr: 'Ses' },
  about: { en: 'Outputs, microphones, the volume of every app, and saved presets', tr: 'Çıkışlar, mikrofonlar, her uygulamanın sesi ve kayıtlı düzenler' },
  icon: Volume2,
  group: 'sound',
  page: () => import('./Page.svelte'),
} satisfies Manifest
