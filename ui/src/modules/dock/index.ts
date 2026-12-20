import { PanelBottom } from '@lucide/svelte'
import type { Manifest } from '$lib/types'

export default {
  id: 'dock',
  name: { en: 'Dock', tr: 'Dock' },
  about: { en: 'A dock at the edge of the screen, in place of the taskbar', tr: 'Ekranın kenarında, görev çubuğunun yerine bir dock' },
  icon: PanelBottom,
  group: 'desktop',
  page: () => import('./Page.svelte'),
} satisfies Manifest
