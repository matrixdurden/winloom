// Tarayıcıda arayüz geliştirmek için sahte arka uç (`npm run dev`). Uygulamaya girmez.
// Her modül kendi sahtesini `src/mock/<id>.ts`'de verir.
import type { Prefs, Snapshot, Summary } from '$lib/types'

export interface MockModule {
  state: () => any
  summary: () => Summary | null
  actions?: { method: string; args: unknown; title: { en: string; tr: string }; tray: boolean }[]
  call: (method: string, args: any, push: () => void, emit: (event: string, payload: unknown) => void) => unknown
  /** Saniyede bir. */
  tick?: () => void
}

const files = import.meta.glob<{ default: MockModule }>(['./*.ts', '!./index.ts', '!./lang.ts'], { eager: true })
const mocks = Object.fromEntries(Object.entries(files).map(([path, m]) => [path.slice(2, -3), m.default]))
const listeners = new Map<string, ((p: unknown) => void)[]>()
const emit = (event: string, p: unknown) => listeners.get(event)?.forEach((f) => f(structuredClone(p)))

const params = new URLSearchParams(location.search)
const prefs: Prefs = {
  language: params.get('lang') === 'en' ? 'en' : 'tr',
  on: params.has('empty') ? [] : Object.keys(mocks),
  order: [],
  autostart: true,
  auto_update: true,
  theme: JSON.parse(localStorage.theme ?? 'null'),
  shortcuts: [{ module: 'tunnel', method: 'mode', args: { mode: 'vpn' }, keys: 'Ctrl+Alt+V' }],
  welcomed: !params.has('first'),
}
const update = {
  phase: params.has('update') ? 'ready' : 'latest',
  latest: params.has('update') ? '1.1.0' : null,
  notes: '- VPN: haftalık düzende yeni gün görünümü\n- Ses paneli: ses aramada önizleme',
  url: 'https://github.com/matrixdurden/winloom/releases/latest',
  error: null,
  checked: Math.floor(Date.now() / 1000) - 3600,
  enabled: true,
} as Snapshot['update']
const snapshot = (): Snapshot => ({
  version: '1.0.0',
  turkish: prefs.language !== 'en',
  installed: true,
  dir: 'C:\\Users\\sen\\AppData\\Roaming\\winloom',
  prefs,
  shortcut_errors: prefs.shortcuts.map(() => null),
  update: { ...update },
  modules: Object.entries(mocks).map(([id, m]) => {
    const on = prefs.on.includes(id)
    return { id, on, error: null, state: on ? m.state() : null, summary: on ? m.summary() : null, actions: on ? (m.actions ?? []) : [] }
  }),
})
const push = (id: string) => emit('module', { id, event: 'state', payload: mocks[id].state() })

setInterval(() => {
  for (const [id, m] of Object.entries(mocks)) {
    if (m.tick && prefs.on.includes(id)) {
      m.tick()
      push(id)
    }
  }
}, 1000)

export async function invoke(command: string, args: any): Promise<unknown> {
  await new Promise((r) => setTimeout(r, 30))
  switch (command) {
    case 'boot':
      return structuredClone(snapshot())
    case 'first_page':
      return params.get('page')
    case 'summaries':
      return Object.fromEntries(prefs.on.map((id) => [id, mocks[id].summary()]))
    case 'call': {
      const r = await mocks[args.id].call(args.method, args.args, () => push(args.id), (event, payload) => emit('module', { id: args.id, event, payload }))
      push(args.id)
      return structuredClone(r ?? null)
    }
    case 'module_set':
      prefs.on = prefs.on.filter((x) => x !== args.id)
      if (args.on) prefs.on.push(args.id)
      return emit('app', snapshot())
    case 'prefs':
      Object.assign(prefs, args.patch)
      if (args.patch.theme) localStorage.theme = JSON.stringify(args.patch.theme)
      return emit('app', snapshot())
    case 'update_check':
      Object.assign(update, { phase: 'checking' })
      emit('app', snapshot())
      await new Promise((r) => setTimeout(r, 800))
      Object.assign(update, { phase: 'ready', latest: '1.1.0', checked: Math.floor(Date.now() / 1000) })
      return emit('app', snapshot())
    case 'update_restart':
      return location.reload()
    case 'logs':
      return ['2026-12-20 18:00:00 winloom 1.0.0 açıldı']
    case 'backup':
      return '{}'
  }
}

export function listen(event: string, f: (p: unknown) => void) {
  listeners.set(event, [...(listeners.get(event) ?? []), f])
  return () => listeners.set(event, (listeners.get(event) ?? []).filter((x) => x !== f))
}
