// Rust tarafıyla konuşma. Tarayıcıda (geliştirirken) yerine sahte bir arka uç geçer: src/mock/.
import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import { listen as tauriListen } from '@tauri-apps/api/event'

export const inApp = '__TAURI_INTERNALS__' in window

type Mock = typeof import('../mock/index')
let mock: Promise<Mock> | undefined
const fake = () => (mock ??= import('../mock/index'))

export async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (inApp) return tauriInvoke<T>(command, args)
  if (import.meta.env.DEV) return (await fake()).invoke(command, args) as Promise<T>
  throw new Error('winloom')
}

export async function listen<T>(event: string, f: (payload: T) => void): Promise<() => void> {
  if (inApp) return tauriListen<T>(event, (e) => f(e.payload))
  if (import.meta.env.DEV) return (await fake()).listen(event, f as (p: unknown) => void)
  return () => {}
}
