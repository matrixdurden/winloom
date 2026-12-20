import type { Decision, Mode, Plan, Schedule, TunnelState } from '../modules/tunnel/types'
import type { MockModule } from './index'
import { tr } from './lang'

const config: TunnelState['config'] = {
  schedule: {
    on: true,
    days: ['vpn', 'vpn', 'dpi', 'vpn', 'vpn', 'dpi', null],
    rules: [
      { id: 1, name: 'Okul', on: true, days: [true, true, true, true, true, false, false], start: 510, end: 930, mode: 'dpi' },
      { id: 2, name: '', on: true, days: [false, false, false, false, true, true, false], start: 1380, end: 180, mode: 'off' },
    ],
    exceptions: [{ id: 1, name: 'Yılbaşı', on: true, from: '2026-12-31', to: '2027-01-02', mode: 'vpn' }],
    networks: [{ id: 1, target: 'Okul-WiFi', on: true, mode: 'dpi' }],
    apps: [{ id: 1, target: 'VALORANT.exe', on: true, mode: 'off' }],
  },
  hold_for: 'next',
  hold: null,
  fallback: true,
  notify: true,
  test_site: 'discord.com',
}
let mode: Mode = 'dpi'
let busy: Mode | null = null
let granted = false
const speed: [number, number][] = Array.from({ length: 120 }, (_, i) => [2e6 + 1.5e6 * Math.sin(i / 9) + 8e5 * Math.random(), 3e5 + 1e5 * Math.random()])
let carried = 4.2e9
let test: TunnelState['test'] = []
let testing = false

// crates/modules/tunnel/src/schedule.rs'deki hesabın küçük kopyası: yalnızca önizleme için.
function planned(s: Schedule, day: number, date: string, m: number): Decision | null {
  const e = s.exceptions.find((e) => e.on && date >= e.from && date <= e.to)
  if (e) return { mode: e.mode, why: 'exception', name: e.name, id: e.id }
  const r = s.rules.find((r) => {
    const a = r.days[day]
    const b = r.days[(day + 6) % 7]
    return r.on && (r.start < r.end ? a && m >= r.start && m < r.end : (a && m >= r.start) || (b && m < r.end))
  })
  if (r) return { mode: r.mode, why: 'rule', name: r.name, id: r.id }
  const d = s.days[day]
  return d && { mode: d, why: 'day', name: '', id: 0 }
}
type Slice = Plan['days'][0]['slices'][0]
const merge = (list: Slice[]) =>
  list.reduce<Slice[]>((out, x) => {
    const last = out.at(-1)
    if (last && JSON.stringify(last.decision) === JSON.stringify(x.decision)) last.to = x.to
    else out.push(x)
    return out
  }, [])
function plan(): Plan {
  const s = config.schedule
  const now = new Date()
  const today = (now.getDay() + 6) % 7
  const edges = [...new Set([0, ...s.rules.flatMap((r) => [r.start, r.end])])].sort((a, b) => a - b)
  const days = Array.from({ length: 7 }, (_, i) => {
    const d = new Date(now)
    d.setDate(d.getDate() - today + i)
    const date = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
    return { date, slices: merge(edges.map((from, n) => ({ from, to: edges[n + 1] ?? 1440, decision: planned(s, i, date, from) }))) }
  })
  const minute = now.getHours() * 60 + now.getMinutes()
  return { days, now: { day: today, minute }, next: { in: 754, date: days[Math.min(6, today + 1)].date, minute: 510, decision: { mode: 'dpi', why: 'rule', name: 'Okul', id: 1 } } }
}

export default {
  state: (): TunnelState => ({
    status: { installed: true, phase: mode === 'off' ? 'off' : 'on', mode, since: 1766200000, server: 'vpn.example.com:443', serving: false },
    counts: mode === 'off' ? null : { down: carried, up: carried / 9, open: 109 },
    speed,
    version: '0.1.12',
    latest: null,
    granted,
    networks: ['Ev', 'Okul-WiFi'],
    busy,
    error: null,
    decision: null,
    retry: null,
    testing,
    test,
    server_link: null,
    config,
    plan: plan(),
  }),
  summary: () => ({ value: mode === 'off' ? tr('Kapalı', 'Off') : mode.toUpperCase(), detail: tr('Okul', 'School'), tone: mode === 'off' ? 'plain' : 'good' }),
  actions: (['vpn', 'dpi', 'off'] as const).map((m) => ({ method: 'mode', args: { mode: m }, title: { en: `Tunnel: ${m}`, tr: `Tünel: ${m === 'off' ? 'kapat' : m.toUpperCase()}` }, tray: true })),
  tick() {
    const x = mode === 'off' ? 0 : 1
    speed.push([x * (2e6 + 3e6 * Math.random()), x * 4e5 * Math.random()])
    speed.shift()
    carried += 3e6 * x
  },
  async call(method, args, push) {
    const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
    if (method === 'mode') {
      busy = args.mode
      push()
      await wait(900)
      busy = null
      mode = args.mode
      config.hold = config.schedule.on ? { mode, until: { day: 0, minute: 930 } } : null
    } else if (method === 'resume') config.hold = null
    else if (method === 'config') Object.assign(config, args)
    else if (method === 'grant') granted = true
    else if (method === 'revoke') granted = false
    else if (method === 'ping') return 38
    else if (method === 'apps') return ['chrome.exe', 'VALORANT.exe']
    else if (method === 'log') return ['2026-12-20 17:38:52Z ready']
    else if (method === 'history') return [{ at: Date.now() / 1000 - 4000, mode: 'dpi', by: 'Okul', error: null }, { at: Date.now() / 1000 - 90000, mode: 'vpn', by: 'günün modu', error: 'sunucu cevap vermiyor (vpn.example.com:443)' }]
    else if (method === 'usage') {
      const out: Record<string, unknown> = {}
      for (let i = 0; i < 30; i++) {
        const d = new Date()
        d.setDate(d.getDate() - i)
        out[`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`] = { dpi: [1e9 * Math.random() * 6, 3e8], vpn: [1e9 * Math.random() * 9, 5e8] }
      }
      return out
    } else if (method === 'test') {
      testing = true
      test = []
      for (const x of [
        { id: 'internet', verdict: 'ok', detail: '', ms: 12 },
        { id: 'dns', verdict: 'ok', detail: '162.159.138.232', ms: 31 },
        { id: 'site', verdict: 'ok', detail: '84 KB', ms: 240 },
        { id: 'server', verdict: 'bad', detail: 'bağlantı zaman aşımına uğradı', ms: null },
      ] as TunnelState['test']) {
        push()
        await wait(400)
        test.push(x)
      }
      testing = false
    }
  },
} satisfies MockModule
