import type { LightsState, Look } from '../modules/lights/types'
import type { MockModule } from './index'
import { tr } from './lang'

const look = (color: string, brightness: number, effect = 0, speed = 0.5): Look => ({ on: true, color, brightness, effect, speed, reverse: false })
const scene = (id: string, en: string, tr: string, l: Look, own = false) => ({ id, name: { en, tr }, look: l, own })
const s: LightsState = {
  lights: [
    { address: 1, name: 'STARLIGHT', look: look('#ff7a00', 0.6), state: 'connected', reachable: true, error: null },
    { address: 2, name: 'Masa', look: look('#8a2bff', 0.4), state: 'off', reachable: false, error: 'ışık cevap vermiyor' },
  ],
  scenes: [scene('read', 'Reading', 'Okuma', look('#ffb070', 0.9)), scene('film', 'Film', 'Film', look('#ff6a1a', 0.14)), scene('sea', 'Sea', 'Deniz', look('#1060ff', 0.6, 62, 0.2)), scene('s1', 'Akşam', 'Akşam', look('#ff3060', 0.4), true)],
  scanning: false,
  fade: null,
  next: { in: 154, day: 6, minute: 1380, rule: 1 },
  sun: [502, 1058],
  auto: true, restore: false, lock_off: false, exit_off: false,
  mode: 'plain',
  music: { only_music: false, react: 'colors', source: 'drums', threshold: 1.5, delay: 0, bass: '#ff2020', snare: '#1060ff' },
  screen: { vivid: 0.6, smooth: 0.5, dim: true },
  colors: ['#ff3060'],
  stars: [3],
  plan: true,
  rules: [
    { id: 1, on: true, days: [true, true, true, true, true, false, false], when: 'time', minute: 1380, act: { kind: 'off' }, fade: 15 },
    { id: 2, on: true, days: [true, true, true, true, true, true, true], when: 'sunset', minute: -30, act: { kind: 'scene', id: 'read' }, fade: 0 },
  ],
  place: '',
}
const effects = ['Magic', 'Red wave', 'Blue wave', 'Rainbow', 'Meteor'].map((en, i) => ({ id: i + 1, name: { en, tr: ['sihir', 'kırmızı dalga', 'mavi dalga', 'gökkuşağı', 'meteor'][i] } }))

export default {
  state: () => s,
  summary: () => ({ value: tr('Açık', 'On'), detail: '60%', tone: 'good' }),
  actions: [{ method: 'toggle', args: null, title: { en: 'Lights: on / off', tr: 'Işıklar: aç / kapa' }, tray: true }],
  call(method, a) {
    const some = s.lights.filter((x) => a?.address == null || x.address === a.address)
    if (method === 'effects') return effects
    if (method === 'config') Object.assign(s, a)
    if (method === 'look') some.forEach((x) => Object.assign(x.look, a.look))
    if (method === 'scene') some.forEach((x) => (x.look = { ...s.scenes.find((y) => y.id === a.id)!.look }))
    if (method === 'mode') s.mode = a.mode
    if (method === 'sleep') s.fade = { up: false, left: a.minutes * 60 }
    if (method === 'sleep_stop') s.fade = null
  },
} satisfies MockModule
