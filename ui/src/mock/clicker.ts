import type { MockModule } from './index'
import { tr } from './lang'

const base = { name: '', on: true, mode: 'hold', kind: 'click', button: 'left', double: false, up: false, send: '', steps: [], rate: 10, jitter: 0, press: 0, limit: 0, place: null, app: '' }
const s: any = {
  config: { on: true, triggers: [{ ...base, id: 1, key: 'F6' }, { ...base, id: 2, key: 'Mouse4', name: 'Balık tut', kind: 'key', send: 'E', mode: 'toggle', rate: 2, app: 'RobloxPlayerBeta.exe' }, { ...base, id: 3, key: 'F8', kind: 'wheel' }] },
  errors: { 3: 'bu kısayolu başka bir program kullanıyor' }, running: { 2: 148 }, recording: false,
}
export default {
  state: () => s,
  summary: () => ({ value: tr('Hazır', 'Ready'), detail: 'F6, Mouse4', tone: 'plain' }),
  async call(method, args, push) {
    if (method === 'on') s.config.on = args.on
    if (method === 'save') s.config.triggers = args.id ? s.config.triggers.map((x: any) => (x.id === args.id ? args : x)) : [...s.config.triggers, { ...args, id: 9 }]
    if (method === 'remove') s.config.triggers = s.config.triggers.filter((x: any) => x.id !== args.id)
    if (method === 'apps') return ['chrome.exe', 'RobloxPlayerBeta.exe']
    if (method === 'record' || method === 'pick') {
      s.recording = true
      push()
      await new Promise((r) => setTimeout(r, 1200))
      s.recording = false
      return method === 'pick' ? [812, 440] : Array.from({ length: 14 }, () => ({ wait: 180 }))
    }
  },
} satisfies MockModule
