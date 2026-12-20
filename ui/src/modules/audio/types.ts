export interface DeviceRef { id: string; name: string }
export interface Device extends DeviceRef {
  role: string
  kind: 'headphones' | 'headset' | 'mic' | 'screen' | 'line' | 'speakers'
  default: boolean
  calls: boolean
  level: number
  muted: boolean
}
export interface App { key: string; path: string; name: string; level: number; muted: boolean; active: boolean; output: string | null }
export interface AppLevel { key: string; name: string; level: number; muted: boolean; output: DeviceRef | null }
export interface Preset {
  id: number
  name: string
  output: DeviceRef | null
  output_level: number | null
  input: DeviceRef | null
  apps: AppLevel[]
  plugged: DeviceRef | null
}
export interface AudioState {
  outputs: Device[]
  inputs: Device[]
  apps: App[]
  listening: string | null
  /** Düzende olup açılması beklenen uygulamalar. */
  waiting: string[]
  routing: boolean
  active: number[]
  config: { presets: Preset[]; pause: boolean; osd: boolean; calls: boolean; skip: string[] }
}
export interface Levels { device: Record<string, number>; app: Record<string, number> }
export const percent = (v: number) => `%${Math.round(v * 100)}`
