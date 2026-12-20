import type { Component } from 'svelte'

export interface Text {
  en: string
  tr: string
}

export interface Summary {
  value: string
  detail: string
  tone: 'plain' | 'good' | 'warn' | 'bad'
}

export interface Action {
  method: string
  args: unknown
  title: Text
  tray: boolean
}

export interface ModuleInfo {
  id: string
  on: boolean
  error: string | null
  state: any
  summary: Summary | null
  actions: Action[]
}

export interface Shortcut {
  module: string
  method: string
  args: unknown
  keys: string
}

export interface Prefs {
  language: 'system' | 'en' | 'tr'
  on: string[]
  order: string[]
  autostart: boolean
  auto_update: boolean
  theme: unknown
  shortcuts: Shortcut[]
  welcomed: boolean
}

export interface Update {
  phase: 'idle' | 'checking' | 'latest' | 'available' | 'downloading' | 'ready' | 'error'
  latest: string | null
  notes: string | null
  url: string | null
  error: string | null
  checked: number | null
  enabled: boolean
}

export interface Snapshot {
  version: string
  turkish: boolean
  installed: boolean
  dir: string
  prefs: Prefs
  shortcut_errors: (string | null)[]
  modules: ModuleInfo[]
  update: Update
}

/** Modülün arayüzdeki tanımı: `src/modules/<id>/index.ts`. */
export interface Manifest {
  id: string
  name: Text
  /** Ne işe yaradığı, tek cümle. */
  about: Text
  icon: Component<any>
  group: 'network' | 'sound' | 'desktop' | 'device'
  page: () => Promise<{ default: Component<any> }>
  /** Ana sayfada kutucuk yerine geniş görünüm. */
  tile?: () => Promise<{ default: Component<any> }>
}
