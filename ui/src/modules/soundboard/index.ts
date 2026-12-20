import { Drum } from '@lucide/svelte'
import type { Manifest } from '$lib/types'

export default {
  id: 'soundboard',
  name: { en: 'Soundboard', tr: 'Ses paneli' },
  about: { en: 'Sounds that everyone on the call hears through your microphone', tr: 'Mikrofonundan karşı tarafa da giden sesler' },
  icon: Drum,
  group: 'sound',
  page: () => import('./Page.svelte'),
} satisfies Manifest
