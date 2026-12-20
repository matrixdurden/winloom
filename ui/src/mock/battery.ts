import type { MockModule } from './index'
import { tr } from './lang'

const config: any = {
  gear: 1, auto: true, low: 30, high: 80, heavy: ['RobloxPlayerBeta.exe'], gpu: [{ exe: 'C:\\Program Files\\BraveSoftware\\Brave-Browser\\Application\\brave.exe' }],
  gears: [
    { overlay: null, hz: null, brightness: null, cpu: null, lid: null },
    { overlay: 'balanced', hz: null, brightness: null, cpu: null, lid: 2 },
    { overlay: 'efficiency', hz: 60, brightness: 30, cpu: 40, lid: 2 },
  ],
}
export default {
  state: () => ({
    status: { ac: false, percent: 63 }, watts: 9.8, left: 214, to_full: null, full_minutes: [null, 342, 571], health: { full: 58704, design: 70070, cycles: 125 },
    rates: [48, 60, 120, 144], hz: 144, heavy_now: ['RobloxPlayerBeta'], top: [['brave', 6.2], ['claude', 2.4], ['explorer', 0.6]], config,
  }),
  summary: () => ({ value: tr('%63', '63%'), detail: tr('Dışarıda', 'On battery'), tone: 'plain' }),
  call(method, args) {
    if (method === 'gear') config.gear = args.gear
    if (method === 'config') Object.assign(config, args)
    if (method === 'apps') return [['brave.exe', 'C:\\Program Files\\Brave\\brave.exe'], ['Spotify.exe', 'C:\\Users\\sen\\AppData\\Roaming\\Spotify\\Spotify.exe']]
    if (method === 'samples') {
      const now = Math.floor(Date.now() / 60000)
      return Array.from({ length: 288 }, (_, i) => [now - (288 - i) * 5, Math.round(60 + 38 * Math.sin(i / 32)), Math.cos(i / 32) > 0]).filter((_, i) => i < 90 || i > 130)
    }
  },
} satisfies MockModule
