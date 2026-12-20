import { Scan } from '@lucide/svelte'
import type { Manifest } from '$lib/types'

export default {
  id: 'screenshot',
  name: { en: 'Screenshot', tr: 'Ekran görüntüsü' },
  about: { en: 'Select, draw on it, copy, save or pin it', tr: 'Seç, üstüne çiz; kopyala, kaydet ya da ekrana iğnele' },
  icon: Scan,
  group: 'desktop',
  page: () => import('./Page.svelte'),
} satisfies Manifest
