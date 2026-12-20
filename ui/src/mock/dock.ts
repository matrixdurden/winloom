// Sahte dock: sayfa ve `?view=dock` penceresi tarayıcıda denenebilsin.
import type { DockState, Item } from '../modules/dock/types'
import type { MockModule } from './index'
import { tr } from './lang'

const art = (hue: number, letter: string) =>
  'data:image/svg+xml,' +
  encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="5" y="5" width="54" height="54" rx="14" fill="hsl(${hue} 60% 48%)"/><text x="32" y="43" font-family="Segoe UI" font-weight="700" font-size="30" text-anchor="middle" fill="white">${letter}</text></svg>`,
  )
const item = (name: string, hue: number, more: Partial<Item> = {}): Item => ({
  id: name.toLowerCase(), name, icon: art(hue, name[0]), target: `C:\\${name}.lnk`, pinned: true, folder: false, windows: [], front: false, flash: false, badge: 0, launching: false, ...more,
})

const state: DockState = {
  config: {
    edge: 'bottom', hide: 'dodge', all_screens: false, own_windows: false, replace: true, size: 48, zoom: 1.5, opacity: 0.94, radius: 16, gap: 6, margin: 8,
    indicator: 'line', labels: true, locked: false, middle: 'new', wheel: true, previews: true, badges: true, digits: true, corner_tl: false, corner_br: false,
    verb: false, stack_sort: 'date', start: true, tray: true, vpn: true, net: true, volume: true, battery: true, clock: true, date: false, running: true, pins: null,
  },
  items: [
    item('Tarayıcı', 22, { windows: [[1, 0], [2, 0]], front: true }),
    item('Kod', 210, { windows: [[3, 0]] }),
    item('Müzik', 140),
    item('Mesajlar', 265, { windows: [[4, 0]], badge: 3 }),
    item('İndirilenler', 45, { folder: true, target: 'C:\\Downloads' }),
    item('Terminal', 0, { pinned: false, windows: [[5, 0]] }),
  ],
  status: { net: 'wifi', volume: 0.42, muted: false, battery: 76, plugged: false },
  bars: [{ label: 'dock-0', cover: 'clear' }],
  screens: 2,
}

/** Sabitlenmemiş olanlar sonda kalır. */
const rank = (pins: string[], it: Item) => (pins.indexOf(it.target!) + 100) % 100
const names: Record<number, string> = { 1: 'Haberler', 2: 'Posta kutusu', 3: 'winloom', 4: 'Mesajlar', 5: 'bash' }

export default {
  state: () => structuredClone(state),
  summary: () => ({ value: tr('4 uygulama açık', '4 apps open'), detail: tr('görev çubuğunun yerinde', 'in place of the taskbar'), tone: 'plain' }),
  actions: [{ method: 'taskbar', args: {}, title: { en: 'Dock: show or hide the Windows taskbar', tr: 'Dock: Windows görev çubuğunu göster ya da sakla' }, tray: true }],
  call(method, args) {
    const it = state.items.find((i) => i.id === args.id)
    switch (method) {
      case 'config':
        return void Object.assign(state.config, args)
      case 'click':
        return void state.items.forEach((i) => (i.front = i.id === args.id))
      case 'unpin':
        return void (state.items = state.items.filter((i) => i.id !== args.id || i.windows.length))
      case 'order':
        return void state.items.sort((a, b) => rank(args.pins, a) - rank(args.pins, b))
      case 'installed':
        return ['Hesap Makinesi', 'Not Defteri', 'Paint', 'Takvim'].map((name) => ({ name, target: `shell:AppsFolder\\${name}` }))
      case 'pin':
        return void state.items.splice(5, 0, item(args.target.split('\\').at(-1), 320, { target: args.target }))
      case 'preview':
        return it?.windows.map(([hwnd]) => ({ hwnd, title: names[hwnd], w: 1600, h: hwnd === 2 ? 1200 : 900 }))
      case 'folder':
        return { total: 70, items: ['Rapor.pdf', 'Fotoğraflar', 'ekran görüntüsü 12.png', 'kurulum.exe', 'notlar.txt', 'fatura.pdf'].map((name) => ({ name, path: name, dir: !name.includes('.') })) }
      case 'menu':
        return {
          windows: it?.windows.map(([hwnd]) => ({ hwnd, title: names[hwnd] })),
          jumps: [{ title: 'Yeni gizli pencere', file: '', args: '', dir: '', own: true }, { title: 'Rapor.pdf', file: 'Rapor.pdf', args: '', dir: '', own: false }],
          admin: 'x', location: 'x', open: true, pin: !it?.pinned, unpin: it?.pinned, kill: !!it?.windows.length,
        }
    }
  },
} satisfies MockModule
