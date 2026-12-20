// Uygulamanın durumu. Rust her değişimde bütünü (`app`) ya da tek modülü (`module`) yollar.
import { invoke, listen } from './bridge'
import type { Manifest, Prefs, Snapshot } from './types'
import { applyTheme, readTheme, type Theme } from './theme'

const found = import.meta.glob<{ default: Manifest }>('../modules/*/index.ts', { eager: true })
export const manifests: Record<string, Manifest> = Object.fromEntries(Object.values(found).map((m) => [m.default.id, m.default]))

export const app = $state({
  snap: null as unknown as Snapshot,
  theme: readTheme(null) as Theme,
  page: 'home',
  toasts: [] as { id: number; text: string; bad: boolean }[],
})

type Listener = (payload: any) => void
const listeners = new Map<string, Set<Listener>>()

export async function start(main: boolean) {
  await listen<Snapshot>('app', (s) => {
    app.snap = s
  })
  await listen<{ id: string; event: string; payload: any }>('module', ({ id, event, payload }) => {
    if (event === 'state') {
      const m = app.snap?.modules.find((m) => m.id === id)
      if (m) m.state = payload
    }
    listeners.get(`${id}/${event}`)?.forEach((f) => f(payload))
  })
  app.snap = await invoke<Snapshot>('boot')
  app.theme = readTheme(app.snap.prefs.theme)
  applyTheme(app.theme, main)
  if (!main) {
    // Ek pencereler temayı ana pencereden canlı izler.
    await listen<unknown>('theme', (t) => applyTheme((app.theme = readTheme(t)), false))
    return
  }
  await listen<string>('page', go)
  // İlk açılışta modül seçilir: hepsi kapalı başlar.
  go((await invoke<string | null>('first_page')) ?? (app.snap.prefs.welcomed ? 'home' : 'modules'))
  matchMedia('(prefers-color-scheme: light)').addEventListener('change', () => applyTheme(app.theme, true))
}

export function go(page: string) {
  const special = ['home', 'modules', 'themes', 'settings']
  app.page = special.includes(page) || module(page)?.on ? page : manifests[page] ? 'modules' : 'home'
}

export function t(en: string, tr: string): string {
  return app.snap?.turkish ? tr : en
}

export const module = (id: string) => app.snap?.modules.find((m) => m.id === id)

/** Kenar çubuğunun sırası: kullanıcının sırası, sonra listede olmayanlar. */
export function ordered() {
  const order = app.snap.prefs.order
  const at = (id: string) => (order.includes(id) ? order.indexOf(id) : 1000 + app.snap.modules.findIndex((m) => m.id === id))
  return app.snap.modules.filter((m) => manifests[m.id]).sort((a, b) => at(a.id) - at(b.id))
}

/** Modülün işini çağırır; hata kullanıcıya gösterilir ve `undefined` döner. */
export async function run<T = unknown>(id: string, method: string, args: unknown = {}): Promise<T | undefined> {
  try {
    return await invoke<T>('call', { id, method, args })
  } catch (e) {
    toast(String(e), true)
  }
}

/** Hatayı kendisi işleyecek olan için. */
export const call = <T = unknown>(id: string, method: string, args: unknown = {}) => invoke<T>('call', { id, method, args })

export async function command<T = unknown>(name: string, args: Record<string, unknown> = {}): Promise<T | undefined> {
  try {
    return await invoke<T>(name, args)
  } catch (e) {
    toast(String(e), true)
  }
}

export const setPrefs = (patch: Partial<Prefs>) => command('prefs', { patch })

/** Modülün olayını dinler; dönen işlev bırakır (`$effect` içinden doğrudan döndürülebilir). */
export function on(id: string, event: string, f: Listener): () => void {
  const key = `${id}/${event}`
  if (!listeners.has(key)) listeners.set(key, new Set())
  listeners.get(key)!.add(f)
  return () => listeners.get(key)?.delete(f)
}

let next = 0
export function toast(text: string, bad = false) {
  const id = next++
  app.toasts.push({ id, text: text.charAt(0).toLocaleUpperCase('tr') + text.slice(1), bad })
  setTimeout(() => (app.toasts = app.toasts.filter((x) => x.id !== id)), bad ? 7000 : 3000)
}

let saving: ReturnType<typeof setTimeout> | undefined
export function setTheme(patch: Partial<Theme>) {
  app.theme = { ...app.theme, ...patch }
  applyTheme(app.theme, true)
  clearTimeout(saving)
  const theme = $state.snapshot(app.theme)
  saving = setTimeout(() => {
    command('prefs', { patch: { theme } })
    import('@tauri-apps/api/event').then((e) => e.emit('theme', theme)).catch(() => {})
  }, 250)
}
