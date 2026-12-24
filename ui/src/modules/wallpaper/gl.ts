// WebGL2'nin tekrar eden işleri: derleme, tek üçgenle çizim, doku.
import { ShaderError } from './format'

export interface Tex {
  target: number
  tex: WebGLTexture
  size: [number, number, number]
  mips: boolean
}

export const VERTEX = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID == 1 ? 3 : -1, gl_VertexID == 2 ? 3 : -1), 0, 1); }`

export interface Started { program: WebGLProgram; fragment: WebGLShader }
export type At = (name: string) => WebGLUniformLocation | null

export function start(gl: WebGL2RenderingContext, code: string): Started {
  const program = gl.createProgram()!
  const make = (type: number, src: string) => {
    const s = gl.createShader(type)!
    gl.shaderSource(s, src)
    gl.compileShader(s)
    gl.attachShader(program, s)
    return s
  }
  make(gl.VERTEX_SHADER, VERTEX)
  const fragment = make(gl.FRAGMENT_SHADER, code)
  gl.linkProgram(program)
  return { program, fragment }
}

export function finish(gl: WebGL2RenderingContext, { program, fragment }: Started): { program: WebGLProgram; at: At } {
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    const log = (gl.getShaderInfoLog(fragment) || gl.getProgramInfoLog(program) || '').replaceAll('\0', '')
    const m = /ERROR:\s*\d+:(\d+):\s*(.*)/.exec(log)
    throw new ShaderError(Number(m?.[1] ?? 0), (m?.[2] ?? log).trim())
  }
  const cache = new Map<string, WebGLUniformLocation | null>()
  const at = (name: string) => {
    if (!cache.has(name)) cache.set(name, gl.getUniformLocation(program, name))
    return cache.get(name)!
  }
  return { program, at }
}

export function texture(gl: WebGL2RenderingContext, target: number = gl.TEXTURE_2D, size: Tex['size'] = [1, 1, 1]): Tex {
  const tex = gl.createTexture()!
  gl.bindTexture(target, tex)
  for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(target, k, gl.LINEAR)
  return { target, tex, size, mips: false }
}

/** Küpün altı yüzünün yönleri; `uv` -1..1. */
export const FACES = `
vec3 winloomFace(int f, vec2 uv) {
    vec3 d = f == 0 ? vec3(1, -uv.y, -uv.x) : f == 1 ? vec3(-1, -uv.y, uv.x) : f == 2 ? vec3(uv.x, 1, uv.y)
           : f == 3 ? vec3(uv.x, -1, -uv.y) : f == 4 ? vec3(uv.x, -uv.y, 1) : vec3(-uv.x, -uv.y, -1);
    return normalize(d);
}
`

/** Örnekleyici: süzme ve sarma dokunun değil kanalın ayarı. */
export function sampler(gl: WebGL2RenderingContext, filter: string, wrap: string): WebGLSampler {
  const s = gl.createSampler()!
  const near = filter === 'nearest'
  gl.samplerParameteri(s, gl.TEXTURE_MIN_FILTER, near ? gl.NEAREST : filter === 'mipmap' ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR)
  gl.samplerParameteri(s, gl.TEXTURE_MAG_FILTER, near ? gl.NEAREST : gl.LINEAR)
  for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T, gl.TEXTURE_WRAP_R]) gl.samplerParameteri(s, k, wrap === 'repeat' ? gl.REPEAT : gl.CLAMP_TO_EDGE)
  return s
}
