// Shader dosyasının biçimi: Shadertoy gövdesi ve isteğe bağlı açıklama satırları.
//
//   // ad: Aurora            // ad.tr: Kutup ışığı        // fps: 60
//   // param speed "Speed" "Hız": 1.0 [0, 3]              sürgü
//   // param warm "Warm" "Sıcak": #ffb061                 renk (@accent, @back…: temanın rengi)
//   // param real "Like outside" "Dışarısı gibi": off     aç/kapa
//   // param kind "Kind" "Tür": a [a/A, b/B]              seçenek (değeri sırası)
//   // iChannel0: image deniz.jpg linear clamp noflip     kanal (`readChannel`)
//   // mouse: click                                       iMouse.xy yalnızca basılıyken değişir (Shadertoy)
//   // buffers: half                                      arabellekler 16 bit; hızlıdır, iz bırakmaya yeter
//   //--- common | buf A … buf D | cube | image | sound   çok geçişli olanlar
//
// Bölümün içindeki kanal satırı o bölümündür; ilk bölümden önceki hepsine geçerlidir.
import type { Text } from '$lib/types'

export type Value = number | string
export type Values = Record<string, Value>

export interface Param {
  id: string
  name: Text
  kind: 'slider' | 'color' | 'toggle' | 'choice'
  value: Value
  min: number
  max: number
  options: Text[]
  /** Shader'a gitmez, yalnızca ses düzeyi gibi dışarıdaki bir şeyi ayarlar. */
  outside?: boolean
}

export const kinds = ['none', 'noise', 'texture', 'image', 'video', 'webcam', 'music', 'audio', 'mic', 'keyboard', 'buf', 'cube', 'cubemap', 'volume'] as const
export type Kind = (typeof kinds)[number]
export type Filter = 'nearest' | 'linear' | 'mipmap'

export interface Channel {
  kind: Kind
  /** Dosya adı, hazır dokunun adı ya da arabelleğin harfi. */
  arg: string
  filter: Filter
  wrap: 'clamp' | 'repeat'
  flip: boolean
}

/** Shadertoy'daki başlangıç ayarları. */
export function channel(kind: Kind, arg = ''): Channel {
  const tiled = kind === 'noise' || kind === 'texture' || kind === 'image' || kind === 'volume'
  const filter = tiled || kind === 'cubemap' ? 'mipmap' : kind === 'keyboard' ? 'nearest' : 'linear'
  return { kind, arg, filter, wrap: tiled ? 'repeat' : 'clamp', flip: kind === 'image' || kind === 'video' || kind === 'webcam' }
}

export function readChannel(spec: string): Channel | null {
  const [kind, ...rest] = spec.trim().split(/\s+/)
  if (!kinds.includes(kind as Kind)) return null
  const c = channel(kind as Kind)
  for (const w of rest) {
    if (w === 'nearest' || w === 'linear' || w === 'mipmap') c.filter = w
    else if (w === 'clamp' || w === 'repeat') c.wrap = w
    else if (w === 'flip' || w === 'noflip') c.flip = w === 'flip'
    else if (!c.arg) c.arg = w
  }
  return c
}

/** Yalnızca başlangıçtan farklı olan ayarlar yazılır. */
export function writeChannel(c: Channel): string {
  const d = channel(c.kind)
  return [c.kind, c.arg, c.filter !== d.filter && c.filter, c.wrap !== d.wrap && c.wrap, c.flip !== d.flip && (c.flip ? 'flip' : 'noflip')].filter(Boolean).join(' ')
}

export type PassId = 'A' | 'B' | 'C' | 'D' | 'cube' | 'image' | 'sound'
export type SectionId = PassId | 'head' | 'common'

export interface Section {
  id: SectionId
  code: string
  /** Dosyada kodun başladığı satır. */
  line: number
}

export interface Pass {
  id: PassId
  code: string
  line: number
  channels: Channel[]
}

export interface Source {
  name: Text
  fps: number | null
  params: Param[]
  common: { code: string; line: number }
  passes: Pass[]
  half: boolean
  click: boolean
}

/** Satırı bilinen hata; sayfa o satırı gösterir. */
export class ShaderError extends Error {
  constructor(
    public line: number,
    message: string,
  ) {
    super(message)
  }
}

const text = (s: string): Text => {
  const [en, tr] = s.split('/').map((x) => x.trim())
  return { en, tr: tr ?? en }
}

function param(body: string, line: number): Param {
  const m = /^(\w+)\s+"([^"]*)"(?:\s+"([^"]*)")?\s*:\s*([^[]+?)\s*(?:\[(.*)\])?\s*$/.exec(body)
  if (!m || /^\d|^gl_/.test(m[1])) throw new ShaderError(line, 'param? // param speed "Speed" "Hız": 1.0 [0, 3]')
  const [, id, en, tr, raw, list] = m
  const p: Param = { id, name: { en, tr: tr ?? en }, kind: 'slider', value: 0, min: 0, max: 1, options: [] }
  if (/^(@\w+|#[0-9a-f]{6})$/i.test(raw)) return { ...p, kind: 'color', value: raw }
  if (raw === 'on' || raw === 'off') return { ...p, kind: 'toggle', value: raw === 'on' ? 1 : 0 }
  const parts = (list ?? '').split(',').map((x) => x.trim())
  const num = Number(raw)
  if (!Number.isFinite(num) || parts.length > 2) {
    const options = parts.map(text)
    return { ...p, kind: 'choice', options, value: Math.max(0, options.findIndex((o) => o.en === raw)) }
  }
  const [min, max] = parts.length === 2 ? parts.map(Number) : [0, Math.max(1, num * 2)]
  if (!(min < max)) throw new ShaderError(line, `[${list}]?`)
  return { ...p, value: num, min, max }
}

/** Dosyayı bölümlerine ayırır; `join` olduğu gibi geri birleştirir. */
export function split(code: string): Section[] {
  const parts: { id: SectionId; line: number; code: string[] }[] = [{ id: 'head', line: 1, code: [] }]
  code.split(/\r?\n/).forEach((l, i) => {
    const m = /^\/\/---\s*(ortak|common|cube(?:\s*A)?|sound|image|buf(?:fer)?\s+([A-D]))\s*$/i.exec(l.trim())
    if (!m) return void parts.at(-1)!.code.push(l)
    const word = m[1].toLowerCase()
    const id = (m[2]?.toUpperCase() ?? (word === 'ortak' ? 'common' : word.startsWith('cube') ? 'cube' : word)) as SectionId
    parts.push({ id, line: i + 2, code: [] })
  })
  // Başlıksız dosya tek geçiştir.
  if (parts.length === 1) parts[0].id = 'image'
  return parts.map((p) => ({ ...p, code: p.code.join('\n') })).filter((p) => p.id !== 'head' || p.code.trim())
}

const heads: Record<string, string> = { common: 'common', cube: 'cube', image: 'image', sound: 'sound' }
export function join(sections: Section[]): string {
  if (sections.length === 1) return sections[0].code
  return sections.map((s) => (s.id === 'head' ? s.code : `//--- ${heads[s.id] ?? `buf ${s.id}`}\n${s.code}`)).join('\n')
}

const note = /^\/\/\s*(ad|ad\.tr|fps|param|mouse|buffers|iChannel[0-3])\b\s*:?\s*(.+)$/
const order: PassId[] = ['A', 'B', 'C', 'D', 'cube', 'image', 'sound']

/** Bölümün kendi kanal satırları. */
export function ownChannels(code: string): Record<number, Channel> {
  const out: Record<number, Channel> = {}
  for (const l of code.split('\n')) {
    const m = note.exec(l.trim())
    const c = m?.[1].startsWith('iChannel') && readChannel(m[2])
    if (m && c) out[Number(m[1][8])] = c
  }
  return out
}

/** Bölümün `n`. kanal satırını değiştirir; `null` siler. */
export function setChannel(code: string, n: number, c: Channel | null): string {
  const lines = code.split('\n')
  const at = lines.findIndex((l) => note.exec(l.trim())?.[1] === `iChannel${n}`)
  const line = c && `// iChannel${n}: ${writeChannel(c)}`
  if (at >= 0) lines.splice(at, 1, ...(line ? [line] : []))
  else if (line) {
    const after = lines.findLastIndex((l) => note.test(l.trim()))
    lines.splice(after + 1, 0, line)
  }
  return lines.join('\n')
}

/** Yazılmamış kanal: aynı sıradaki arabellek varsa o, yoksa gürültü. */
export const defaultChannel = (n: number, passes: SectionId[]): Channel => (passes.includes('ABCD'[n] as PassId) ? channel('buf', 'ABCD'[n]) : channel('noise'))

export function parse(code: string): Source {
  const sections = split(code)
  const s: Source = { name: { en: '', tr: '' }, fps: null, params: [], common: { code: '', line: 1 }, passes: [], half: false, click: false }
  const ids = sections.map((x) => x.id)
  let all: Record<number, Channel> = {}
  for (const x of sections) {
    x.code.split('\n').forEach((l, i) => {
      const m = note.exec(l.trim())
      if (!m) return
      const [, key, v] = m
      if (key === 'ad') s.name = { en: v, tr: s.name.tr || v }
      else if (key === 'ad.tr') s.name.tr = v
      else if (key === 'fps') s.fps = Number(v) || null
      else if (key === 'param') s.params.push(param(v, x.line + i))
      else if (key === 'mouse') s.click = v.trim() === 'click'
      else if (key === 'buffers') s.half = v.trim() === 'half'
      else if (!readChannel(v)) throw new ShaderError(x.line + i, `${v}? ${kinds.join(' | ')}`)
    })
    const own = ownChannels(x.code)
    if (x.id === 'head') all = own
    else if (x.id === 'common') s.common = { code: x.code, line: x.line }
    else s.passes.push({ id: x.id, code: x.code, line: x.line, channels: [0, 1, 2, 3].map((n) => own[n] ?? all[n] ?? defaultChannel(n, ids)) })
  }
  if (!ids.includes('image')) throw new ShaderError(1, 'image?')
  if (new Set(ids).size !== ids.length) throw new ShaderError(sections.find((x, i) => ids.indexOf(x.id) !== i)!.line - 1, '//---?')
  s.passes.sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id))
  for (const p of s.passes) {
    for (const c of p.channels) if ((c.kind === 'buf' && !ids.includes(c.arg as PassId)) || (c.kind === 'cube' && !ids.includes('cube'))) throw new ShaderError(p.line, `${c.kind} ${c.arg}?`)
  }
  // Kendi sesi olan duvar kâğıdı masaüstünde sessiz başlar.
  const loud = s.passes.some((p) => p.id === 'sound' || p.channels.some((c) => c.kind === 'music' || c.kind === 'video'))
  if (loud && !s.params.some((p) => p.id === 'volume')) {
    s.params.push({ id: 'volume', name: { en: 'Sound', tr: 'Ses' }, kind: 'slider', value: 0, min: 0, max: 1, options: [], outside: true })
  }
  return s
}

/** Ayarların o anki değerleri: kaydedilmeyen dosyadaki gibidir. */
export const filled = (params: Param[], values: Values | undefined): Values => Object.fromEntries(params.map((p) => [p.id, values?.[p.id] ?? p.value]))

export interface Needs { audio: boolean; mouse: boolean; keys: boolean; weather: boolean }
/** Sesi, imleci, tuşları ve havayı gerçekten kullanıyor mu: `music` ya da `mouse` ayarı kapalıysa hayır. */
export function needs(code: string, v: Values): Needs {
  const off = (id: string) => id in v && !v[id]
  return {
    audio: /\biAudio\b|iChannel[0-3]:\s*audio/.test(code) && !off('music'),
    mouse: /\biMouse\b/.test(code) && !off('mouse'),
    keys: /iChannel[0-3]:\s*keyboard/.test(code),
    weather: /\biWeather\b/.test(code) && !off('real') && !(Number(v.conditions) > 0),
  }
}
