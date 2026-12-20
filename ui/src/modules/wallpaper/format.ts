// Shader dosyasının biçimi: Shadertoy gövdesi ve isteğe bağlı açıklama satırları.
//
//   // ad: Aurora            // ad.tr: Kutup ışığı        // fps: 60
//   // param speed "Speed" "Hız": 1.0 [0, 3]              sürgü
//   // param warm "Warm" "Sıcak": #ffb061                 renk (@accent, @back…: temanın rengi)
//   // param real "Like outside" "Dışarısı gibi": off     aç/kapa
//   // param kind "Kind" "Tür": a [a/A, b/B]              seçenek (değeri sırası)
//   // iChannel0: noise | audio
//   //--- ortak | buf A … buf D | image                   çok geçişli olanlar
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
}

export interface Pass {
  id: 'A' | 'B' | 'C' | 'D' | 'image'
  code: string
  /** Dosyada kodun başladığı satır. */
  line: number
}

export interface Source {
  name: Text
  fps: number | null
  params: Param[]
  common: { code: string; line: number }
  passes: Pass[]
  channels: Record<number, 'noise' | 'audio'>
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

export function parse(code: string): Source {
  const s: Source = { name: { en: '', tr: '' }, fps: null, params: [], common: { code: '', line: 1 }, passes: [], channels: {} }
  let part: { code: string[]; line: number; id: string } = { code: [], line: 1, id: 'image' }
  const parts = [part]
  code.split(/\r?\n/).forEach((l, i) => {
    const head = /^\/\/---\s*(ortak|common|image|buf(?:fer)?\s+([A-D]))\s*$/i.exec(l.trim())
    if (head) {
      const id = head[2]?.toUpperCase() ?? (head[1].toLowerCase() === 'image' ? 'image' : 'common')
      parts.push((part = { code: [], line: i + 2, id }))
      return
    }
    part.code.push(l)
    const note = /^\/\/\s*(ad|ad\.tr|fps|param|iChannel[0-3])\b\s*:?\s*(.+)$/.exec(l.trim())
    if (!note) return
    const [, key, v] = note
    if (key === 'ad') s.name = { en: v, tr: s.name.tr || v }
    else if (key === 'ad.tr') s.name.tr = v
    else if (key === 'fps') s.fps = Number(v) || null
    else if (key === 'param') s.params.push(param(v, i + 1))
    else if (v === 'noise' || v === 'audio') s.channels[Number(key[8])] = v
  })
  // Bölüm başlığı olan dosyada ilk başlıktan öncesi yalnızca açıklamadır.
  const used = parts.length > 1 ? parts.slice(1) : parts
  for (const p of used) {
    const x = { code: p.code.join('\n'), line: p.line }
    if (p.id === 'common') s.common = x
    else s.passes.push({ ...x, id: p.id as Pass['id'] })
  }
  if (!s.passes.some((p) => p.id === 'image')) throw new ShaderError(1, 'image?')
  s.passes.sort((a, b) => (a.id === 'image' ? 1 : b.id === 'image' ? -1 : a.id < b.id ? -1 : 1))
  return s
}

/** Ayarların o anki değerleri: kaydedilmeyen dosyadaki gibidir. */
export const filled = (params: Param[], values: Values | undefined): Values => Object.fromEntries(params.map((p) => [p.id, values?.[p.id] ?? p.value]))

/** Sesi, imleci ve havayı gerçekten kullanıyor mu: `music` ya da `mouse` ayarı kapalıysa hayır. */
export function needs(code: string, v: Values) {
  const off = (id: string) => id in v && !v[id]
  return {
    audio: /\biAudio\b|iChannel[0-3]:\s*audio/.test(code) && !off('music'),
    mouse: /\biMouse\b/.test(code) && !off('mouse'),
    weather: /\biWeather\b/.test(code) && !off('real') && !(Number(v.conditions) > 0),
  }
}
