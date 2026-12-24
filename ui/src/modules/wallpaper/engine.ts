// Shadertoy uyumlu WebGL2 çizici: Common, Buf A–D, Cube A, Image ve Sound geçişleri. Arabellekler çift
// dokuludur: her geçiş öncekilerin bu karesini, kendisinin önceki karesini okur.
import { Bank, type Inputs, type Options } from './channels'
import { ShaderError, type Channel, type Pass, type Source, type Values } from './format'
import { FACES, finish, sampler, start, texture, type At, type Tex } from './gl'
import { SoundPass } from './soundpass'

export type { Inputs } from './channels'

export interface Photo {
  image: ImageBitmap
  seed: number
  since: number
}

const CUBE = 1024
const typeOf = (c: Channel) => (c.kind === 'cube' || c.kind === 'cubemap' ? 'samplerCube' : c.kind === 'volume' ? 'sampler3D' : 'sampler2D')
const HEAD = (p: Pass) => `#version 300 es
#define HW_PERFORMANCE 1
precision highp float;
precision highp int;
precision highp sampler3D;
precision highp samplerCube;
uniform vec3 iResolution;
uniform float iTime, iTimeDelta, iFrameRate, iSampleRate;
uniform int iFrame;
uniform vec4 iMouse, iDate, iWeather;
uniform vec3 iChannelResolution[4];
uniform float iChannelTime[4];
${p.channels.map((c, i) => `uniform ${typeOf(c)} iChannel${i};`).join(' ')}
uniform sampler2D iAudio, iPhoto0, iPhoto1;
uniform vec4 iPhotoInfo0, iPhotoInfo1;
uniform float iPhotoMix, iPhotoAge0, iPhotoAge1, iPhotoHold;
`
const TAIL = (p: Pass) => {
  if (p.id === 'cube') return `
uniform int winloomSide;
out vec4 winloomColor;
${FACES}
void main() { vec4 c = vec4(0.0); mainCubemap(c, gl_FragCoord.xy, vec3(0.0), winloomFace(winloomSide, gl_FragCoord.xy / ${CUBE}.0 * 2.0 - 1.0)); winloomColor = c; }
`
  if (p.id === 'sound') return `
uniform int winloomSample;
out vec4 winloomColor;
void main() { int i = winloomSample + int(gl_FragCoord.x) + int(gl_FragCoord.y) * 512; float t = float(i) / iSampleRate; winloomColor = vec4(mainSound(${/mainSound\s*\(\s*(in\s+)?float/.test(p.code) ? '' : 'i, '}t), 0.0, 1.0); }
`
  return `
out vec4 winloomColor;
void main() { vec4 c = vec4(0.0, 0.0, 0.0, 1.0); mainImage(c, gl_FragCoord.xy); winloomColor = ${p.id === 'image' ? 'vec4(clamp(c.rgb, 0.0, 1.0), 1.0)' : 'c'}; }
`
}
const ENTRY: Partial<Record<Pass['id'], [name: string, shape: string]>> = { cube: ['mainCubemap', 'void mainCubemap(out vec4, in vec2, in vec3, in vec3)?'], sound: ['mainSound', 'vec2 mainSound(in int, float)?'] }

interface Prog {
  pass: Pass
  program: WebGLProgram
  at: At
  /** Çift doku: [okunan, yazılan]. */
  pair?: [Tex, Tex]
}

/** Temanın rengi ya da `#rrggbb` → 0..1 üçlüsü. */
const pixel = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!
export function rgb(v: string): [number, number, number] {
  const roles: Record<string, string> = { '@accent': '--accent', '@vpn': '--vpn', '@dpi': '--dpi', '@back': '--solid', '@raised': '--raised', '@text': '--text' }
  pixel.fillStyle = v.startsWith('@') ? getComputedStyle(document.documentElement).getPropertyValue(roles[v] ?? '--accent') : v
  pixel.fillRect(0, 0, 1, 1)
  const d = pixel.getImageData(0, 0, 1, 1).data
  return [d[0] / 255, d[1] / 255, d[2] / 255]
}

export class Engine {
  private gl: WebGL2RenderingContext
  private progs: Prog[] = []
  private bank: Bank
  private sound: SoundPass | null = null
  private fbo: WebGLFramebuffer
  private samplers = new Map<string, WebGLSampler>()
  private half: boolean
  private photos: (Tex | null)[] = [null, null]
  private info: number[][] = [[0, 0, 0, 0], [0, 0, 0, 0]]
  private since = [0, 0]
  private values: [string, number | number[]][] = []
  private volume = 0
  private frame = 0
  private last = 0
  private mouse = { at: [0, 0], from: [0, 0], down: false, fresh: false }
  size = [0, 0]
  time = 0
  photoMix = 0
  hold = 300
  /** Kanalların dosyaları yüklendi; yavaş bir dosya ekranı sonsuza dek bekletmez. */
  loaded: Promise<unknown>

  constructor(
    private canvas: HTMLCanvasElement,
    private source: Source,
    options: Options = { url: () => undefined, trouble: () => {} },
  ) {
    const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, powerPreference: 'low-power', preserveDrawingBuffer: false })
    if (!gl) throw new ShaderError(0, 'WebGL2?')
    this.gl = gl
    const full = gl.getExtension('EXT_color_buffer_float')
    if (!full) gl.getExtension('EXT_color_buffer_half_float')
    this.half = source.half || !gl.getExtension('OES_texture_float_linear') || !full
    this.fbo = gl.createFramebuffer()!
    // Sürücü paralel derleyebiliyorsa bütün geçişler birden başlar.
    const started = source.passes.map((p) => start(gl, this.code(p)))
    this.progs = source.passes.map((pass, i) => {
      try {
        return { pass, ...finish(gl, started[i]) }
      } catch (e) {
        const [name, shape] = ENTRY[pass.id] ?? ['mainImage', 'void mainImage(out vec4, in vec2)?']
        const all = `${source.common.code}\n${pass.code}`
        if (e instanceof ShaderError && !new RegExp(`\\b${name}\\s*\\(`).test(all)) throw new ShaderError(pass.line, shape)
        throw e
      }
    })
    for (const p of this.progs) if (p.pass.id === 'cube') p.pair = this.pair(gl.TEXTURE_CUBE_MAP, CUBE, CUBE)
    this.bank = new Bank(gl, options)
    for (const p of source.passes) for (const c of p.channels) if (c.kind !== 'buf' && c.kind !== 'cube') this.bank.get(c)
    this.loaded = Promise.race([this.bank.ready(), new Promise((r) => setTimeout(r, 5000))])
  }

  private code(p: Pass) {
    const { params, common } = this.source
    const uniforms = params.filter((x) => !x.outside).map((x) => `uniform ${x.kind === 'color' ? 'vec3' : 'float'} ${x.id};`).join(' ')
    return `${HEAD(p)}${uniforms}\n#line ${common.line}\n${common.code}\n#line ${p.line}\n${p.code}\n${TAIL(p)}`
  }

  private pair(target: number, w: number, h: number): [Tex, Tex] {
    const { gl } = this
    const make = () => {
      const t = texture(gl, target, [w, h, 1])
      const faces = target === gl.TEXTURE_CUBE_MAP ? [0, 1, 2, 3, 4, 5].map((i) => gl.TEXTURE_CUBE_MAP_POSITIVE_X + i) : [target]
      const half = this.half || faces.length > 1
      for (const f of faces) gl.texImage2D(f, 0, half ? gl.RGBA16F : gl.RGBA32F, w, h, 0, gl.RGBA, half ? gl.HALF_FLOAT : gl.FLOAT, null)
      t.mips = this.source.passes.some((p) => p.channels.some((c) => c.filter === 'mipmap' && (c.kind === 'cube' ? faces.length > 1 : c.kind === 'buf' && faces.length === 1)))
      if (t.mips) gl.generateMipmap(target)
      return t
    }
    return [make(), make()]
  }

  set(values: Values) {
    this.values = this.source.params.filter((p) => !p.outside).map((p) => [p.id, p.kind === 'color' ? rgb(String(values[p.id])) : Number(values[p.id])])
    this.volume = Number(values.volume ?? 0)
    this.bank.tune(this.volume, Number(values.rate ?? 1) || 1)
  }

  /** Video, müzik, kamera ve üretilen ses. */
  play(on: boolean) {
    this.bank.play(on)
    if (!on) this.sound?.stop()
  }

  restart() {
    this.time = this.frame = 0
    this.bank.rewind()
    this.sound?.seek(0)
    for (const p of this.progs) if (p.pair) p.pair = this.renew(p.pair)
  }

  private renew(old: [Tex, Tex]) {
    old.forEach((t) => this.gl.deleteTexture(t.tex))
    return this.pair(old[0].target, old[0].size[0], old[0].size[1])
  }

  /** Yer 0: ekrandaki, 1: gelen. */
  photo(slot: 0 | 1, p: Photo | null) {
    const { gl } = this
    if (this.photos[slot]) gl.deleteTexture(this.photos[slot].tex)
    this.photos[slot] = null
    this.info[slot] = [0, 0, 0, 0]
    if (!p) return
    const t = (this.photos[slot] = texture(gl, gl.TEXTURE_2D, [p.image.width, p.image.height, 1]))
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, p.image)
    gl.generateMipmap(gl.TEXTURE_2D)
    t.mips = true
    this.info[slot] = [p.image.width, p.image.height, 1, p.seed]
    this.since[slot] = p.since
  }

  /** Geçiş bitti: gelen, ekrandakinin yerine geçer. */
  settle() {
    if (this.photos[0]) this.gl.deleteTexture(this.photos[0].tex)
    ;[this.photos[0], this.photos[1]] = [this.photos[1], null]
    ;[this.info[0], this.info[1]] = [this.info[1], [0, 0, 0, 0]]
    this.since[0] = this.since[1]
    this.photoMix = 0
  }

  resize(w: number, h: number) {
    ;[w, h] = [Math.max(1, Math.round(w)), Math.max(1, Math.round(h))]
    if (w === this.size[0] && h === this.size[1]) return
    this.size = [w, h]
    ;[this.canvas.width, this.canvas.height] = [w, h]
    for (const p of this.progs) {
      if (p.pass.id === 'image' || p.pass.id === 'cube' || p.pass.id === 'sound') continue
      p.pair?.forEach((t) => this.gl.deleteTexture(t.tex))
      p.pair = this.pair(this.gl.TEXTURE_2D, w, h)
    }
    this.frame = 0
  }

  /** Canlı kaynakları ekran kartına taşır; yeni bir şey geldiyse `true`. */
  pull(i: Inputs) {
    if (i.audio) this.bank.sound(this.bank.audio, i.audio)
    return this.bank.pull(i) || !!i.audio
  }

  private point(i: Inputs) {
    const m = this.mouse
    const [w, h] = this.size
    const k = w / Math.max(1, this.canvas.clientWidth)
    const at = i.mouse && [i.mouse[0] * k, h - i.mouse[1] * k]
    const down = i.down && (m.down || !!at)
    m.fresh = down && !m.down
    if (at && (down || !this.source.click)) m.at = at
    else if (!at && !this.source.click && !down) m.at = [0, 0]
    if (m.fresh) m.from = m.at
    m.down = down
    // Shadertoy: z basılıyken artı, w yalnızca basıldığı karede artı.
    return [m.at[0], m.at[1], down ? m.from[0] : -m.from[0], m.fresh ? m.from[1] : -m.from[1]]
  }

  private sampler(c: { filter: string; wrap: string }, t: Tex) {
    const filter = c.filter === 'mipmap' && !t.mips ? 'linear' : c.filter
    const key = `${filter} ${c.wrap}`
    if (!this.samplers.has(key)) this.samplers.set(key, sampler(this.gl, filter, c.wrap))
    return this.samplers.get(key)!
  }

  /** `now`: ms. Uzun aradan sonra zaman sıçramaz, kaldığı yerden sürer. */
  draw(now: number, inputs: Inputs, at?: number) {
    const { gl } = this
    const dt = Math.min(0.1, this.last ? (now - this.last) / 1000 : 0.016)
    this.last = now
    this.time = at ?? this.time + dt
    const [w, h] = this.size
    const d = new Date()
    const date = [d.getFullYear(), d.getMonth(), d.getDate(), d.getHours() * 3600 + d.getMinutes() * 60 + d.getSeconds() + d.getMilliseconds() / 1000]
    const mouse = this.point(inputs)

    const bind = ({ pass, at }: Prog) => {
      let unit = 0
      const put = (name: string, t: Tex, c = { filter: 'mipmap', wrap: 'clamp' }) => {
        const u = at(name)
        if (!u) return
        gl.activeTexture(gl.TEXTURE0 + unit)
        gl.bindTexture(t.target, t.tex)
        gl.bindSampler(unit, this.sampler(c, t))
        gl.uniform1i(u, unit++)
      }
      const sizes: number[] = []
      const times: number[] = []
      pass.channels.forEach((c, i) => {
        const from = c.kind === 'buf' ? c.arg : c.kind === 'cube' ? 'cube' : null
        const feed = from ? null : this.bank.get(c)
        const t = feed?.tex ?? this.progs.find((x) => x.pass.id === from)!.pair![0]
        put(`iChannel${i}`, t, c)
        sizes.push(...t.size)
        times.push(feed?.time?.() ?? this.time)
      })
      const none = this.photos[0] ?? this.bank.audio
      put('iAudio', this.bank.audio)
      put('iPhoto0', none)
      put('iPhoto1', this.photos[1] ?? none)
      gl.activeTexture(gl.TEXTURE0)
      if (pass.id === 'cube') gl.uniform3f(at('iResolution'), CUBE, CUBE, 1)
      else gl.uniform3f(at('iResolution'), w, h, 1)
      gl.uniform1f(at('iTime'), this.time)
      gl.uniform1f(at('iTimeDelta'), dt)
      gl.uniform1f(at('iFrameRate'), 1 / Math.max(dt, 0.001))
      gl.uniform1f(at('iSampleRate'), 48000)
      gl.uniform1i(at('iFrame'), this.frame)
      gl.uniform4fv(at('iMouse'), mouse)
      gl.uniform4fv(at('iDate'), date)
      gl.uniform4fv(at('iWeather'), inputs.weather)
      gl.uniform3fv(at('iChannelResolution'), sizes)
      gl.uniform1fv(at('iChannelTime'), times)
      gl.uniform4fv(at('iPhotoInfo0'), this.info[0])
      gl.uniform4fv(at('iPhotoInfo1'), this.photos[1] ? this.info[1] : this.info[0])
      gl.uniform1f(at('iPhotoMix'), this.photoMix)
      gl.uniform1f(at('iPhotoAge0'), (now - this.since[0]) / 1000)
      gl.uniform1f(at('iPhotoAge1'), (now - this.since[1]) / 1000)
      gl.uniform1f(at('iPhotoHold'), this.hold)
      for (const [name, v] of this.values) {
        if (typeof v === 'number') gl.uniform1f(at(name), v)
        else gl.uniform3fv(at(name), v)
      }
    }

    for (const p of this.progs) {
      if (p.pass.id === 'sound') {
        if (!this.volume || this.half) continue
        this.sound ??= new SoundPass(gl, p, this.bank.speaker)
        this.bank.speaker.gain.gain.value = this.volume
        this.sound.fill(this.time, () => bind(p))
        continue
      }
      gl.useProgram(p.program)
      bind(p)
      const to = p.pair?.[1]
      gl.bindFramebuffer(gl.FRAMEBUFFER, to ? this.fbo : null)
      if (to?.target === gl.TEXTURE_CUBE_MAP) {
        gl.viewport(0, 0, CUBE, CUBE)
        for (let i = 0; i < 6; i++) {
          gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_CUBE_MAP_POSITIVE_X + i, to.tex, 0)
          gl.uniform1i(p.at('winloomSide'), i)
          gl.drawArrays(gl.TRIANGLES, 0, 3)
        }
      } else {
        if (to) gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, to.tex, 0)
        gl.viewport(0, 0, w, h)
        gl.drawArrays(gl.TRIANGLES, 0, 3)
      }
      if (to?.mips) {
        gl.bindTexture(to.target, to.tex)
        gl.generateMipmap(to.target)
      }
      p.pair?.reverse()
    }
    this.frame++
  }

  destroy() {
    this.sound?.stop()
    this.bank.destroy()
    this.gl.getExtension('WEBGL_lose_context')?.loseContext()
  }
}
