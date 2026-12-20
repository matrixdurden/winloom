import type { BoardState, Sound } from '../modules/soundboard/types'
import type { MockModule } from './index'
import { tr } from './lang'

const sound = (id: number, name: string, more: Partial<Sound> = {}): Sound => ({ id, name, file: `${name}.mp3`, key: '', category: '', volume: 1, start: 0, end: 0, looped: false, duration: 1 + (id % 7) * 1.7, even: 1, ...more })
const s: BoardState = {
  config: {
    sounds: [sound(2, 'Vine boom', { key: 'Ctrl+Alt+1', category: 'Tepki' }), sound(3, 'Alkış'), sound(4, 'Davul', { looped: true }), sound(5, 'Çok uzun adı olan, iki satıra sığmayan bir ses', { key: 'F8' }), sound(6, 'Kapı zili', { category: 'Tepki' })],
    categories: ['Tepki', 'Müzik'],
    mic: 70, ear: 50, hear: true, device: '', stop_key: '', clip: true, clip_key: 'Ctrl+Alt+L', seconds: 10, again: 'stop', together: true, level: false, talk_key: '',
  },
  playing: [],
  mic: { link: 'detached', name: 'Mikrofon Dizisi', installed: false, current: false, active: false, busy: false },
  outputs: [['o1', 'Kulaklık'], ['o2', 'Hoparlör']],
  errors: { 5: 'başka bir uygulama kullanıyor' },
}
const all = s.config.sounds

export default {
  state: () => s,
  summary: () => ({ value: tr(`${all.length} ses`, `${all.length} sounds`), detail: tr('Mikrofona bağlı değil', 'Not on the mic'), tone: 'plain' }),
  async call(method, args, push) {
    const at = all.findIndex((x) => x.id === args.id)
    const stop = (id: number) => (s.playing = s.playing.filter((p) => p.id !== id))
    if (method === 'play') {
      if (s.playing.some((p) => p.id === args.id)) return void stop(args.id)
      s.playing.push({ id: args.id, elapsed: 0, length: all[at].duration })
      setTimeout(() => (stop(args.id), push()), all[at].duration * 1000)
    } else if (method === 'stop') stop(args.id)
    else if (method === 'stop_all') s.playing = []
    else if (method === 'set') Object.assign(all[at], args)
    else if (method === 'key') {
      if (args.id > 1) all[at].key = args.key
      else s.config[args.id ? 'clip_key' : 'stop_key'] = args.key
    } else if (method === 'delete') all.splice(at, 1)
    else if (method === 'reorder') {
      const [x] = all.splice(at, 1)
      const to = all.findIndex((y) => y.id === args.before)
      all.splice(to < 0 ? all.length : to, 0, x)
    } else if (method === 'category') {
      const c = s.config.categories
      if (!args.name) c.push(args.to)
      else c.splice(c.indexOf(args.name), 1, ...(args.to ? [args.to] : []))
    } else if (method === 'config') Object.assign(s.config, args)
    else if (method === 'shape') return { duration: all[at].duration, peaks: Array.from({ length: 400 }, (_, i) => Math.abs(Math.sin(i / 23) * Math.random())) }
    else if (method === 'search') return ['Vine boom', 'Bruh', 'Ta-da'].map((name) => ({ name, url: `https://example.com/${name}.mp3` }))
    else if (method === 'add') return { added: [], errors: [] }
    else if (method === 'connect') {
      s.mic.busy = true
      push()
      await new Promise((r) => setTimeout(r, 1500))
      Object.assign(s.mic, { busy: false, installed: true, current: true, link: 'attached' })
    } else if (method === 'remove') Object.assign(s.mic, { installed: false, link: 'detached' })
    else if (method === 'test') return []
  },
} satisfies MockModule
