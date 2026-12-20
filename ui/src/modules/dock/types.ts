import { t } from '$lib/app.svelte'

export type Edge = 'bottom' | 'left' | 'right'
export type Cover = 'clear' | 'window' | 'full'
export type Part = 'start' | 'tray' | 'vpn' | 'net' | 'volume' | 'battery' | 'clock'

export interface Config {
  edge: Edge
  hide: 'never' | 'dodge' | 'always'
  all_screens: boolean
  own_windows: boolean
  replace: boolean
  size: number
  zoom: number
  opacity: number
  radius: number
  gap: number
  margin: number
  indicator: 'line' | 'dot' | 'dots' | 'tile' | 'none'
  labels: boolean
  locked: boolean
  middle: 'new' | 'close'
  wheel: boolean
  previews: boolean
  badges: boolean
  digits: boolean
  corner_tl: boolean
  corner_br: boolean
  verb: boolean
  stack_sort: 'date' | 'name'
  start: boolean
  tray: boolean
  vpn: boolean
  net: boolean
  volume: boolean
  battery: boolean
  clock: boolean
  date: boolean
  running: boolean
  pins: string[] | null
}

export interface Item {
  id: string
  name: string
  icon: string | null
  target: string | null
  pinned: boolean
  folder: boolean
  /** [HWND, ekranın sırası] */
  windows: [number, number][]
  front: boolean
  flash: boolean
  badge: number
  launching: boolean
}

export interface Status {
  net: 'none' | 'wifi' | 'ethernet' | 'other'
  volume: number | null
  muted: boolean
  battery: number | null
  plugged: boolean
}

export interface DockState {
  config: Config
  items: Item[]
  status: Status
  bars: { label: string; cover: Cover }[]
  screens: number
}

export interface Jump {
  title: string
  file: string
  args: string
  dir: string
  own: boolean
}

export interface MenuData {
  windows: { hwnd: number; title: string }[]
  jumps: Jump[]
  admin: string | null
  location: string | null
  open: boolean
  pin: boolean
  unpin: boolean
  kill: boolean
}

/** Simgenin çevresi: kenar tarafında gösterge, öbür yanda boşluk. */
export const INSET = { edge: 11, inner: 7, side: 8 }
export const thickness = (size: number) => size + INSET.edge + INSET.inner

/** Bu dock'ta görünenler. `screen` verilirse yalnızca o ekranın pencereleri sayılır. */
export function visible(s: DockState, screen: number | null): Item[] {
  return s.items
    .map((it) => (screen === null ? it : { ...it, windows: it.windows.filter((w) => w[1] === screen) }))
    .filter((it) => it.pinned || (s.config.running && it.windows.length > 0))
}

export const percent = (v: number) => t(`${Math.round(v * 100)}%`, `%${Math.round(v * 100)}`)

export function netText(s: Status) {
  return { none: t('Not connected', 'Bağlantı yok'), wifi: t('Wi-Fi connected', 'Wi-Fi bağlı'), ethernet: t('Ethernet connected', 'Ethernet bağlı'), other: t('Connected', 'Bağlı') }[s.net]
}

export function volumeText(s: Status) {
  if (s.volume === null) return t('No audio device', 'Ses aygıtı yok')
  return s.muted ? t('Muted', 'Ses kapalı') : t(`Volume ${percent(s.volume)}`, `Ses ${percent(s.volume)}`)
}

export function batteryText(s: Status) {
  const p = percent((s.battery ?? 0) / 100)
  return s.plugged ? t(`${p}, plugged in`, `${p}, prizde`) : p
}
