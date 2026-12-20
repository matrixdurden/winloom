import type { AudioState } from '../modules/audio/types'
import type { MockModule } from './index'
import { tr } from './lang'

const device = (id: string, name: string, role: string, kind: AudioState['outputs'][0]['kind'], on = false) => ({ id, name, role, kind, default: on, calls: on, level: 0.6, muted: false })
const app = (key: string, name: string, level: number, active = false) => ({ key, path: `C:\\${key}`, name, level, muted: false, active, output: null as string | null })
const s: AudioState = {
  outputs: [device('o1', 'Kulaklık', 'Kulaklıklar', 'headphones', true), device('o2', 'Realtek(R) Audio', 'Hoparlörler', 'speakers'), device('o3', 'Monitör', 'Ekran', 'screen')],
  inputs: [device('i1', 'Kulaklık mikrofonu', 'Mikrofon', 'headset', true), device('i2', 'Dahili mikrofon', 'Mikrofon Dizisi', 'mic')],
  apps: [app('brave.exe', 'Brave', 0.8, true), app('discord.exe', 'Discord', 1), { ...app('system', 'Windows sesleri', 0.3), path: '' }],
  listening: null,
  waiting: [],
  routing: true,
  active: [],
  config: {
    presets: [{ id: 1, name: 'Oyun', output: { id: 'o1', name: 'Kulaklık' }, output_level: 0.7, input: { id: 'i1', name: 'Kulaklık mikrofonu' }, apps: [{ key: 'discord.exe', name: 'Discord', level: 0.5, muted: false, output: null }], plugged: null }],
    pause: true,
    osd: true,
    calls: false,
    skip: [],
  },
}
let timer: ReturnType<typeof setInterval> | undefined

export default {
  state: () => s,
  summary: () => ({ value: s.outputs.find((d) => d.default)!.name, detail: tr('%60 · mikrofon açık', '60% · mic on'), tone: 'plain' }),
  call(method, args, _push, emit) {
    const list = s.outputs.some((d) => d.id === args.id) ? s.outputs : s.inputs
    const one = list.find((d) => d.id === args.id)
    const a = s.apps.find((a) => a.key === args.key)
    const p = s.config.presets
    if (method === 'watch') {
      clearInterval(timer)
      const peaks = (ids: string[]) => Object.fromEntries(ids.map((id) => [id, Math.random() * 0.4]))
      if (args.on) timer = setInterval(() => emit('levels', { device: peaks(['o1', s.listening ?? '']), app: peaks(['brave.exe']) }), 60)
    } else if (method === 'listen') s.listening = args.id
    else if (method === 'default') list.forEach((d) => ((args.calls ? false : (d.default = d === one)), (d.calls = d === one)))
    else if (method === 'level') one!.level = args.level
    else if (method === 'mute') one!.muted = args.muted
    else if (method === 'mute_mics') {
      const off = !s.inputs.every((d) => d.muted)
      s.inputs.forEach((d) => (d.muted = off))
    } else if (method === 'app') Object.assign(a!, args)
    else if (method === 'app_output') a!.output = args.output
    else if (method === 'config') Object.assign(s.config, args)
    else if (method === 'preset') {
      s.active = [args.id]
      return []
    } else if (method === 'preset_new') p.push({ ...structuredClone(p[0]), id: Date.now(), name: args.name })
    else if (method === 'preset_set') p.splice(p.findIndex((x) => x.id === args.preset.id), 1, args.preset)
    else if (method === 'preset_delete') p.splice(p.findIndex((x) => x.id === args.id), 1)
  },
} satisfies MockModule
