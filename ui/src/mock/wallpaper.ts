import type { WallpaperState } from '../modules/wallpaper/list'
import type { MockModule } from './index'
import { tr } from './lang'

const s: WallpaperState = {
  plan: 'one',
  picks: { all: 'aurora', night: 'galaxy' },
  values: {},
  widgets: [{ id: 1, kind: 'clock', x: 0.5, y: 0.38, size: 1.2, style: 'plain', font: 'modern', color: '', seconds: false, twelve: false, text: '', turn: 'off', until: '' }],
  fps: 30, scale: 0.75, paused: false, battery: true, covered: true, place: '',
  photos: { folder: '', hold: 300, fade: 1.6, shuffle: true, deep: true },
  show: { now: null, next: null, count: 0 },
  own: [{ id: 'own:Halka', name: 'Halka', at: 1 }],
  media: [],
  screens: [{ id: 'a', x: 0, y: 0, w: 1920, h: 1200, primary: true }],
  windows: [{ label: 'wallpaper-1', screen: 'a', wallpaper: 'aurora', run: 'on', why: null, shown: true, error: null }],
  weather: { temp: 11.4, code: 61, day: true, sky: [0.8, 0.4, 0, 0] },
  sun: [502, 1058],
  error: null,
}
let code = 'void mainImage(out vec4 c, in vec2 p) { vec2 u = p / iResolution.xy; c = vec4(u, 0.5 + 0.5 * sin(iTime), 1.0); }'

export default {
  state: () => s,
  summary: () => ({ value: tr('Canlı', 'Live'), detail: '30 fps', tone: 'good' }),
  call(method, a) {
    if (method === 'config') Object.assign(s, a)
    if (method === 'pick') s.picks[a.slot] = a.id
    if (method === 'values') s.values[a.id] = a.values
    if (method === 'pause') s.paused = !s.paused
    if (method === 'speed') return { a: 30 }
    if (method === 'beat') return true
    if (method === 'shader') return code
    if (method === 'shader_save') return (code = a.code) && 'own:Halka'
  },
} satisfies MockModule
