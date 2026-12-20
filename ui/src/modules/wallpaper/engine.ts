// Shadertoy uyumlu WebGL2 çizici. Arabellekler (buf A–D) yarım duyarlıklı, çift dokulu: her geçiş
// öncekilerin bu karesini, kendisinin önceki karesini okur.
import { ShaderError, type Source, type Values } from './format'

export interface Inputs {
  /** Fare, CSS pikseli (sol üstten); yoksa `null`. */
  mouse: [number, number] | null
  audio: Uint8Array<ArrayBuffer> | null
  weather: number[]
}

export interface Photo {
  image: ImageBitmap
  seed: number
  since: number
}

const HEAD = `#version 300 es
precision highp float;
precision highp int;
uniform vec3 iResolution;
uniform float iTime, iTimeDelta, iFrameRate, iSampleRate;
uniform int iFrame;
uniform vec4 iMouse, iDate, iWeather;
uniform vec3 iChannelResolution[4];
uniform float iChannelTime[4];
uniform sampler2D iChannel0, iChannel1, iChannel2, iChannel3, iAudio, iPhoto0, iPhoto1;
uniform vec4 iPhotoInfo0, iPhotoInfo1;
uniform float iPhotoMix, iPhotoAge0, iPhotoAge1, iPhotoHold;
`
const TAIL = `
out vec4 winloomColor;
void main() { vec4 c = vec4(0.0, 0.0, 0.0, 1.0); mainImage(c, gl_FragCoord.xy); winloomColor = OUT; }
`
const VERTEX = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID == 1 ? 3 : -1, gl_VertexID == 2 ? 3 : -1), 0, 1); }`

interface Prog {
  id: string
  program: WebGLProgram
  at: (name: string) => WebGLUniformLocation | null
  /** Çift doku: [okunan, yazılan]. */
  tex?: [WebGLTexture, WebGLTexture]
  fbo?: [WebGLFramebuffer, WebGLFramebuffer]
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
  private noise: WebGLTexture
  private audio: WebGLTexture
  private photos: (WebGLTexture | null)[] = [null, null]
  private info: number[][] = [[0, 0, 0, 0], [0, 0, 0, 0]]
  private since = [0, 0]
  private values: [string, number | number[]][] = []
  private size = [0, 0]
  private frame = 0
  private time = 0
  private last = 0
  photoMix = 0
  hold = 300

  constructor(
    private canvas: HTMLCanvasElement,
    private source: Source,
  ) {
    const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, powerPreference: 'low-power', preserveDrawingBuffer: false })
    if (!gl) throw new ShaderError(0, 'WebGL2?')
    this.gl = gl
    gl.getExtension('EXT_color_buffer_float') ?? gl.getExtension('EXT_color_buffer_half_float')
    gl.getExtension('OES_texture_float_linear')
    // Sürücü paralel derleyebiliyorsa bütün geçişler birden başlar.
    const started = source.passes.map((p) => this.start(p.code, p.line, p.id === 'image'))
    this.progs = source.passes.map((p, i) => ({ id: p.id, ...this.finish(started[i]) }))
    this.noise = this.texture(gl.REPEAT)
    const n = new Uint8Array(256 * 256 * 4)
    let x = 1234567
    for (let i = 0; i < n.length; i++) n[i] = (x = (x * 1103515245 + 12345) & 0x7fffffff) >> 16
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 256, 256, 0, gl.RGBA, gl.UNSIGNED_BYTE, n)
    gl.generateMipmap(gl.TEXTURE_2D)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
    this.audio = this.texture(gl.CLAMP_TO_EDGE)
    this.sound(null)
  }

  private start(code: string, line: number, image: boolean) {
    const { gl, source } = this
    const uniforms = source.params.map((p) => `uniform ${p.kind === 'color' ? 'vec3' : 'float'} ${p.id};`).join(' ')
    const full = `${HEAD}${uniforms}\n#line ${source.common.line}\n${source.common.code}\n#line ${line}\n${code}\n${TAIL.replace('OUT', image ? 'vec4(clamp(c.rgb, 0.0, 1.0), 1.0)' : 'c')}`
    const make = (type: number, src: string) => {
      const s = gl.createShader(type)!
      gl.shaderSource(s, src)
      gl.compileShader(s)
      return s
    }
    const program = gl.createProgram()!
    const fragment = make(gl.FRAGMENT_SHADER, full)
    gl.attachShader(program, make(gl.VERTEX_SHADER, VERTEX))
    gl.attachShader(program, fragment)
    gl.linkProgram(program)
    return { program, fragment }
  }

  private finish({ program, fragment }: { program: WebGLProgram; fragment: WebGLShader }) {
    const { gl } = this
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      const log = (gl.getShaderInfoLog(fragment) || gl.getProgramInfoLog(program) || '').replaceAll('\0', '')
      const m = /ERROR:\s*\d+:(\d+):\s*(.*)/.exec(log)
      const missing = /mainImage/.test(m?.[2] ?? '') && !/void\s+mainImage/.test(this.source.passes.map((p) => p.code).join('\n'))
      throw new ShaderError(missing ? 1 : Number(m?.[1] ?? 0), missing ? 'void mainImage(out vec4, in vec2)?' : (m?.[2] ?? log).trim())
    }
    const cache = new Map<string, WebGLUniformLocation | null>()
    const at = (name: string) => {
      if (!cache.has(name)) cache.set(name, gl.getUniformLocation(program, name))
      return cache.get(name)!
    }
    return { program, at }
  }

  private texture(wrap: number) {
    const { gl } = this
    const t = gl.createTexture()!
    gl.bindTexture(gl.TEXTURE_2D, t)
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, wrap], [gl.TEXTURE_WRAP_T, wrap]]) gl.texParameteri(gl.TEXTURE_2D, k, v)
    return t
  }

  set(values: Values) {
    this.values = this.source.params.map((p) => [p.id, p.kind === 'color' ? rgb(String(values[p.id])) : Number(values[p.id])])
  }

  /** 512 tayf, 512 dalga değeri. */
  sound(data: Uint8Array<ArrayBuffer> | null) {
    const { gl } = this
    gl.bindTexture(gl.TEXTURE_2D, this.audio)
    const quiet = () => new Uint8Array(1024).fill(128, 512)
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, 512, 2, 0, gl.RED, gl.UNSIGNED_BYTE, data ?? quiet())
  }

  /** Yer 0: ekrandaki, 1: gelen. */
  photo(slot: 0 | 1, p: Photo | null) {
    const { gl } = this
    if (this.photos[slot]) gl.deleteTexture(this.photos[slot])
    this.photos[slot] = null
    this.info[slot] = [0, 0, 0, 0]
    if (!p) return
    const t = (this.photos[slot] = this.texture(gl.CLAMP_TO_EDGE))
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, p.image)
    gl.generateMipmap(gl.TEXTURE_2D)
    this.photos[slot] = t
    this.info[slot] = [p.image.width, p.image.height, 1, p.seed]
    this.since[slot] = p.since
  }

  /** Geçiş bitti: gelen, ekrandakinin yerine geçer. */
  settle() {
    if (this.photos[0]) this.gl.deleteTexture(this.photos[0])
    ;[this.photos[0], this.photos[1]] = [this.photos[1], null]
    ;[this.info[0], this.info[1]] = [this.info[1], [0, 0, 0, 0]]
    this.since[0] = this.since[1]
    this.photoMix = 0
  }

  resize(w: number, h: number) {
    const { gl } = this
    ;[w, h] = [Math.max(1, Math.round(w)), Math.max(1, Math.round(h))]
    if (w === this.size[0] && h === this.size[1]) return
    this.size = [w, h]
    ;[this.canvas.width, this.canvas.height] = [w, h]
    for (const p of this.progs.filter((p) => p.id !== 'image')) {
      const pair = [0, 1].map(() => {
        const t = this.texture(gl.CLAMP_TO_EDGE)
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, w, h, 0, gl.RGBA, gl.HALF_FLOAT, null)
        const f = gl.createFramebuffer()!
        gl.bindFramebuffer(gl.FRAMEBUFFER, f)
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0)
        gl.clearColor(0, 0, 0, 0)
        gl.clear(gl.COLOR_BUFFER_BIT)
        return [t, f] as const
      })
      p.tex?.forEach((t) => gl.deleteTexture(t))
      p.fbo?.forEach((f) => gl.deleteFramebuffer(f))
      p.tex = [pair[0][0], pair[1][0]]
      p.fbo = [pair[0][1], pair[1][1]]
    }
    this.frame = 0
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
    const k = w / Math.max(1, this.canvas.clientWidth)
    const mouse = inputs.mouse ? [inputs.mouse[0] * k, h - inputs.mouse[1] * k, 0, 0] : [0, 0, 0, 0]
    if (inputs.audio) this.sound(inputs.audio)
    gl.viewport(0, 0, w, h)
    for (const p of this.progs) {
      const { at } = p
      gl.useProgram(p.program)
      let unit = 0
      const bind = (name: string, t: WebGLTexture | null) => {
        const u = at(name)
        if (!u) return
        gl.activeTexture(gl.TEXTURE0 + unit)
        gl.bindTexture(gl.TEXTURE_2D, t)
        gl.uniform1i(u, unit++)
      }
      const sizes: number[] = []
      for (let c = 0; c < 4; c++) {
        const buf = this.progs.find((x) => x.id === 'ABCD'[c])
        const kind = this.source.channels[c] ?? (buf ? null : 'noise')
        bind(`iChannel${c}`, kind === 'audio' ? this.audio : kind === 'noise' ? this.noise : buf!.tex![0])
        sizes.push(...(kind === 'audio' ? [512, 2, 1] : kind === 'noise' ? [256, 256, 1] : [w, h, 1]))
      }
      bind('iAudio', this.audio)
      bind('iPhoto0', this.photos[0] ?? this.noise)
      bind('iPhoto1', this.photos[1] ?? this.photos[0] ?? this.noise)
      gl.uniform3f(at('iResolution'), w, h, 1)
      gl.uniform1f(at('iTime'), this.time)
      gl.uniform1f(at('iTimeDelta'), dt)
      gl.uniform1f(at('iFrameRate'), 1 / Math.max(dt, 0.001))
      gl.uniform1f(at('iSampleRate'), 48000)
      gl.uniform1i(at('iFrame'), this.frame)
      gl.uniform4fv(at('iMouse'), mouse)
      gl.uniform4fv(at('iDate'), date)
      gl.uniform4fv(at('iWeather'), inputs.weather)
      gl.uniform3fv(at('iChannelResolution'), sizes)
      gl.uniform1fv(at('iChannelTime'), [this.time, this.time, this.time, this.time])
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
      gl.bindFramebuffer(gl.FRAMEBUFFER, p.fbo?.[1] ?? null)
      gl.drawArrays(gl.TRIANGLES, 0, 3)
      p.tex?.reverse()
      p.fbo?.reverse()
    }
    this.frame++
  }

  destroy() {
    this.gl.getExtension('WEBGL_lose_context')?.loseContext()
  }
}
