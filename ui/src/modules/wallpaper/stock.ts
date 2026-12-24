// Hazır dokular, küp haritaları ve hacim gürültüsü. Hiçbiri dosya değil: ilk istendiğinde üretilir.
// Hepsi kenarlarından kusursuz eklenir (yazı tipi ve bayer dışında).
import type { Text } from '$lib/types'
import { FACES, finish, start, texture, type Tex } from './gl'

export const textures: Record<string, Text> = {
  'noise-small': { en: 'Colour noise, 64', tr: 'Renkli gürültü, 64' },
  grey: { en: 'Grey noise', tr: 'Gri gürültü' },
  'grey-small': { en: 'Grey noise, 64', tr: 'Gri gürültü, 64' },
  blue: { en: 'Blue noise', tr: 'Mavi gürültü' },
  bayer: { en: 'Bayer 8×8', tr: 'Bayer 8×8' },
  stone: { en: 'Stone', tr: 'Taş' },
  tiles: { en: 'Rock tiles', tr: 'Kaya döşeme' },
  pebbles: { en: 'Pebbles', tr: 'Çakıl' },
  metal: { en: 'Rusty metal', tr: 'Paslı metal' },
  wood: { en: 'Wood', tr: 'Ahşap' },
  fabric: { en: 'Fabric', tr: 'Kumaş' },
  organic: { en: 'Organic', tr: 'Organik' },
  marble: { en: 'Marble', tr: 'Mermer' },
  stars: { en: 'Stars', tr: 'Yıldızlar' },
  font: { en: 'Letters', tr: 'Harfler' },
}
export const cubemaps: Record<string, Text> = {
  studio: { en: 'Studio', tr: 'Stüdyo' },
  sunset: { en: 'Sunset', tr: 'Gün batımı' },
  day: { en: 'Clouds', tr: 'Bulutlu gök' },
  night: { en: 'Night sky', tr: 'Gece göğü' },
}
export const volumes: Record<string, Text> = {
  grey: { en: 'Grey noise 32³', tr: 'Gri gürültü 32³' },
  rgba: { en: 'Colour noise 32³', tr: 'Renkli gürültü 32³' },
}

const LIB = `#version 300 es
precision highp float;
precision highp int;
uniform int mode;
out vec4 result;
uvec3 pcg(uvec3 v) {
    v = v * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> 16u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return v;
}
vec3 h3(ivec3 p) { return vec3(pcg(uvec3(p + 4096)) >> 8u) / 16777216.0; }
int wrap(int a, int n) { return ((a % n) + n) % n; }
// Dönemli gürültü: n hücrede bir yineler.
float vn(vec2 p, ivec2 n, int s) {
    ivec2 i = ivec2(floor(p));
    vec2 f = fract(p), u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    #define H(a, b) h3(ivec3(wrap(i.x + a, n.x), wrap(i.y + b, n.y), s)).x
    return mix(mix(H(0, 0), H(1, 0), u.x), mix(H(0, 1), H(1, 1), u.x), u.y);
}
float fbm(vec2 uv, ivec2 n, int oct, int s) {
    float a = 0.5, r = 0.0, w = 0.0;
    for (int i = 0; i < oct; i++) { r += a * vn(uv * vec2(n), n, s + i); w += a; a *= 0.5; n *= 2; }
    return r / w;
}
// x: en yakın, y: ikinci, z: hücrenin rastgelesi.
vec3 cells(vec2 p, int n, int s) {
    ivec2 i = ivec2(floor(p));
    vec2 f = fract(p);
    vec3 r = vec3(9.0, 9.0, 0.0);
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
        vec3 h = h3(ivec3(wrap(i.x + x, n), wrap(i.y + y, n), s));
        float d = length(vec2(x, y) + 0.15 + 0.7 * h.xy - f);
        if (d < r.x) r = vec3(d, r.x, h.z); else r.y = min(r.y, d);
    }
    return r;
}
`
const TEXTURES = ['stone', 'tiles', 'pebbles', 'metal', 'wood', 'fabric', 'organic', 'marble', 'stars']
const TEXTURE = `${LIB}
vec3 pick(vec2 u) {
    float a = fbm(u, ivec2(4), 7, 1), b = fbm(u + 0.15 * a, ivec2(8), 6, 20), g = fbm(u, ivec2(96), 3, 40);
    if (mode == 0) {
        float c = smoothstep(0.0, 0.05, abs(b - 0.5));
        return mix(vec3(0.24, 0.22, 0.2), vec3(0.66, 0.62, 0.56), 0.6 * a + 0.4 * g) * mix(0.55, 1.0, c);
    }
    if (mode == 1) {
        vec3 v = cells(u * 6.0 + 0.7 * (vec2(a, b) - 0.5), 6, 2);
        float e = smoothstep(0.03, 0.14, v.y - v.x);
        return mix(vec3(0.1), mix(vec3(0.42, 0.36, 0.31), vec3(0.62, 0.6, 0.57), v.z) * (0.55 + 0.6 * b + 0.25 * g), e);
    }
    if (mode == 2) {
        vec3 v = cells(u * 14.0, 14, 5);
        float k = smoothstep(0.0, 0.3, v.y - v.x);
        return (mix(vec3(0.35, 0.3, 0.27), vec3(0.78, 0.74, 0.7), v.z) * (0.8 + 0.4 * g)) * k * (1.1 - 0.7 * v.x);
    }
    if (mode == 3) {
        float r = smoothstep(0.42, 0.62, a * 0.6 + b * 0.4);
        vec3 m = vec3(0.5, 0.52, 0.54) * (0.75 + 0.5 * fbm(u, ivec2(4, 256), 3, 60));
        return mix(m, mix(vec3(0.28, 0.12, 0.06), vec3(0.66, 0.33, 0.13), g * b * 2.0), r);
    }
    if (mode == 4) {
        float s = fbm(u, ivec2(2, 9), 5, 70), f = fbm(u, ivec2(6, 256), 3, 80);
        float r = 0.5 + 0.5 * sin(6.28318 * (9.0 * s + 3.0 * u.y));
        return mix(vec3(0.33, 0.19, 0.1), vec3(0.72, 0.5, 0.31), 0.6 * r + 0.4 * f) * (0.8 + 0.3 * f);
    }
    if (mode == 5) {
        vec2 q = u * 64.0;
        bool over = mod(floor(q.x) + floor(q.y), 2.0) < 1.0;
        vec2 f = fract(q) - 0.5;
        float h = over ? cos(f.x * 3.14159) * (1.0 - 1.6 * f.y * f.y) : cos(f.y * 3.14159) * (1.0 - 1.6 * f.x * f.x);
        return mix(vec3(0.2, 0.24, 0.33), vec3(0.55, 0.6, 0.7), h * 0.75 + 0.25 * g) * (0.8 + 0.4 * a);
    }
    if (mode == 6) {
        vec3 v = cells(u * 9.0 + 0.8 * (vec2(a, b) - 0.5), 9, 7);
        return mix(vec3(0.2, 0.03, 0.04), vec3(0.93, 0.5, 0.3), smoothstep(0.0, 0.7, v.y - v.x) * (0.6 + 0.5 * b));
    }
    if (mode == 7) {
        float v = 1.0 - abs(2.0 * fbm(u + 0.35 * vec2(a, b), ivec2(3), 6, 90) - 1.0);
        return mix(vec3(0.93, 0.92, 0.9), vec3(0.32, 0.34, 0.38), pow(v, 12.0) * 0.9 + 0.12 * g);
    }
    vec3 c = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        int n = 12 << i;
        vec3 v = cells(u * float(n), n, 100 + i);
        c += mix(vec3(1.0, 0.75, 0.55), vec3(0.65, 0.8, 1.0), v.z) * smoothstep(0.11, 0.0, v.x) * pow(v.z, 3.0) * (1.2 - 0.2 * float(i));
    }
    return c + 0.05 * vec3(0.4, 0.5, 0.9) * pow(a, 3.0);
}
void main() { result = vec4(pick(gl_FragCoord.xy / 1024.0), 1.0); }`

const SKIES = ['studio', 'sunset', 'day', 'night']
const SKY = `${LIB}
uniform int face;
uniform sampler2D pano;
uniform float side;
${FACES}
float n3(vec3 p) {
    vec3 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    ivec3 q = ivec3(i);
    #define K(a, b, c) h3(q + ivec3(a, b, c)).x
    return mix(mix(mix(K(0,0,0), K(1,0,0), f.x), mix(K(0,1,0), K(1,1,0), f.x), f.y), mix(mix(K(0,0,1), K(1,0,1), f.x), mix(K(0,1,1), K(1,1,1), f.x), f.y), f.z);
}
float f3(vec3 p) { float r = 0.0, a = 0.5; for (int i = 0; i < 6; i++) { r += a * n3(p); p = p * 2.03 + 7.1; a *= 0.5; } return r; }
float lamp(vec3 d, vec3 n, vec3 up, vec2 half_) {
    float k = dot(d, n);
    if (k <= 0.0) return 0.0;
    vec3 x = normalize(cross(up, n)), y = cross(n, x);
    vec2 q = abs(vec2(dot(d, x), dot(d, y)) / k) - half_;
    return smoothstep(0.03, -0.03, max(q.x, q.y));
}
vec3 sky(vec3 d) {
    if (mode == 4) return texture(pano, vec2(atan(d.x, -d.z) / 6.2831853 + 0.5, asin(clamp(d.y, -1.0, 1.0)) / 3.14159265 + 0.5)).rgb;
    if (mode == 0) {
        vec3 c = mix(vec3(0.05), vec3(0.3, 0.31, 0.34), smoothstep(-0.6, 1.0, d.y));
        c += vec3(1.0, 0.97, 0.92) * lamp(d, normalize(vec3(0.8, 0.7, 0.5)), vec3(0, 1, 0), vec2(0.5, 0.32));
        c += vec3(0.6, 0.75, 1.0) * 0.8 * lamp(d, normalize(vec3(-1.0, 0.25, 0.1)), vec3(0, 1, 0), vec2(0.16, 0.8));
        c += vec3(0.9) * 0.7 * lamp(d, normalize(vec3(0.1, 0.5, -1.0)), vec3(0, 1, 0), vec2(1.0, 0.1));
        return c * (d.y < -0.35 ? 0.7 : 1.0);
    }
    if (mode == 3) {
        vec3 c = mix(vec3(0.02, 0.03, 0.07), vec3(0.005, 0.008, 0.025), smoothstep(-0.1, 0.8, d.y));
        float band = exp(-pow(dot(d, normalize(vec3(0.5, 0.6, -0.4))) * 3.0, 2.0));
        c += band * pow(f3(d * 4.0), 2.0) * vec3(0.55, 0.5, 0.75) * 0.7;
        for (int i = 0; i < 3; i++) {
            vec3 q = d * (60.0 + 50.0 * float(i)), id = floor(q), h = h3(ivec3(id) + i * 97);
            c += step(0.94, h.x) * smoothstep(0.35, 0.0, length(fract(q) - 0.3 - 0.4 * h)) * mix(vec3(1.0, 0.8, 0.6), vec3(0.7, 0.85, 1.0), h.y) * h.z;
        }
        return mix(c, vec3(0.005, 0.006, 0.01), smoothstep(0.02, -0.03, d.y));
    }
    vec3 sun = normalize(mode == 1 ? vec3(0.3, 0.06, -1.0) : vec3(0.5, 0.6, -0.6));
    float s = max(dot(d, sun), 0.0), y = max(d.y, 0.0);
    vec3 c = mode == 1 ? mix(mix(vec3(1.0, 0.52, 0.26), vec3(0.72, 0.36, 0.44), smoothstep(0.0, 0.25, y)), vec3(0.13, 0.17, 0.38), smoothstep(0.12, 0.8, y))
                       : mix(vec3(0.68, 0.8, 0.92), vec3(0.14, 0.33, 0.68), pow(y, 0.6));
    c += (mode == 1 ? vec3(1.0, 0.6, 0.3) : vec3(1.0, 0.95, 0.85)) * (0.35 * pow(s, 8.0) + 0.5 * pow(s, 90.0) + 3.0 * smoothstep(0.9993, 0.9997, s));
    if (d.y > 0.0) {
        vec2 q = d.xz / (d.y + 0.12);
        float k = smoothstep(0.42, 0.75, f3(vec3(q * 1.4, 3.0))), l = f3(vec3(q * 1.4 + sun.xz * 0.25, 3.0));
        vec3 lit = mode == 1 ? mix(vec3(0.42, 0.24, 0.36), vec3(1.0, 0.62, 0.42), 1.0 - l) : mix(vec3(0.62, 0.68, 0.76), vec3(1.0), 1.0 - l * 0.8);
        c = mix(c, lit, k * smoothstep(0.0, 0.18, d.y) * 0.9);
    }
    // Gün batımında yer denizdir: ufkun rengini taşır.
    float deep = smoothstep(0.0, -0.7, d.y);
    vec3 ground = mode == 1 ? mix(vec3(0.62, 0.33, 0.27) + vec3(0.6, 0.35, 0.15) * pow(max(dot(normalize(d.xz), normalize(sun.xz)), 0.0), 60.0), vec3(0.1, 0.09, 0.17), deep) : vec3(0.27, 0.3, 0.28);
    return mix(c, ground * (0.8 + 0.4 * f3(d * 9.0)), smoothstep(0.0, -0.03, d.y));
}
void main() { result = vec4(clamp(sky(winloomFace(face, gl_FragCoord.xy / side * 2.0 - 1.0)), 0.0, 1.0), 1.0); }`

/** Her seferinde aynı sayılar. */
export function bytes(n: number, seed = 1234567) {
  const out = new Uint8Array(n)
  let x = seed
  for (let i = 0; i < n; i++) out[i] = (x = (x * 1103515245 + 12345) & 0x7fffffff) >> 16
  return out
}

/** Mavi gürültü: yavaş değişen kısmı çıkarılıp eşit dağılıma geri sıralanan gürültü. */
function blue(n: number) {
  let v = Float32Array.from(bytes(n * n, 99), (x, i) => x / 255 + i * 1e-7)
  const kernel = [0.06, 0.24, 0.4, 0.24, 0.06]
  for (let round = 0; round < 6; round++) {
    const pass = (src: Float32Array, dx: number, dy: number) =>
      src.map((_, i) => kernel.reduce((a, k, j) => a + k * src[((((i / n) | 0) + (j - 2) * dy + n) % n) * n + (((i % n) + (j - 2) * dx + n) % n)], 0))
    const soft = pass(pass(v, 1, 0), 0, 1)
    const high = v.map((x, i) => x - soft[i])
    const rank = Uint32Array.from(high, (_, i) => i).sort((a, b) => high[a] - high[b])
    v = new Float32Array(n * n)
    rank.forEach((at, i) => (v[at] = i / rank.length))
  }
  return Uint8Array.from(v, (x) => x * 256)
}

/** Shadertoy'un yazı dokusu gibi: 16×16 hücre, x: harf, yz: eğim, w: kenara uzaklık (0,5 kenar, içi küçük). */
function font() {
  const [N, C] = [1024, 64]
  const c = new OffscreenCanvas(N, N).getContext('2d', { willReadFrequently: true })!
  c.fillStyle = '#fff'
  c.font = `600 ${C * 0.82}px "JetBrains Mono Variable", Consolas, monospace`
  c.textAlign = 'center'
  for (let i = 33; i < 256; i++) if (i < 127 || i > 160) c.fillText(String.fromCharCode(i), ((i % 16) + 0.5) * C, ((i >> 4) + 0.74) * C)
  const a = c.getImageData(0, 0, N, N).data
  // Tam uzaklık dönüşümü (Felzenszwalb): önce satırlar, sonra sütunlar.
  const far = (inside: boolean) => {
    const g = new Float64Array(N * N)
    for (let i = 0; i < N * N; i++) g[i] = a[i * 4 + 3] > 127 === inside ? 0 : 1e12
    const [f, v, z] = [new Float64Array(N), new Int32Array(N), new Float64Array(N + 1)]
    const line = (from: number, step: number) => {
      for (let i = 0; i < N; i++) f[i] = g[from + i * step]
      let k = 0
      v[0] = 0
      z[0] = -Infinity
      z[1] = Infinity
      for (let q = 1; q < N; q++) {
        let s: number
        do s = (f[q] + q * q - f[v[k]] - v[k] * v[k]) / (2 * q - 2 * v[k])
        while (s <= z[k] && --k >= 0)
        v[++k] = q
        z[k] = s
        z[k + 1] = Infinity
      }
      k = 0
      for (let q = 0; q < N; q++) {
        while (z[k + 1] < q) k++
        g[from + q * step] = (q - v[k]) ** 2 + f[v[k]]
      }
    }
    for (let y = 0; y < N; y++) line(y * N, 1)
    for (let x = 0; x < N; x++) line(x, N)
    return g
  }
  const [to, away] = [far(true), far(false)]
  const d = (x: number, y: number) => {
    const i = Math.min(N - 1, Math.max(0, y)) * N + Math.min(N - 1, Math.max(0, x))
    return Math.sqrt(to[i]) - Math.sqrt(away[i])
  }
  const out = new Uint8Array(N * N * 4)
  const byte = (x: number) => Math.min(255, Math.max(0, Math.round(x)))
  for (let y = 0; y < N; y++) {
    for (let x = 0; x < N; x++) {
      const o = ((N - 1 - y) * N + x) * 4
      out[o] = a[(y * N + x) * 4 + 3]
      out[o + 1] = byte(128 + (d(x + 1, y) - d(x - 1, y)) * 63)
      out[o + 2] = byte(128 + (d(x, y - 1) - d(x, y + 1)) * 63)
      out[o + 3] = byte(128 + (d(x, y) / C) * 255)
    }
  }
  return out
}

/** Tek renkli veri dört kanala da aynı değerle yazılır: Shadertoy'da `.x` de `.w` de okunabiliyor. */
const grey = (v: Uint8Array) => {
  const out = new Uint8Array(v.length * 4)
  v.forEach((x, i) => out.fill(x, i * 4, i * 4 + 3))
  for (let i = 3; i < out.length; i += 4) out[i] = 255
  return out
}

function data(name: string): [Uint8Array, number] | null {
  if (name === 'noise') return [bytes(256 * 256 * 4), 256]
  if (name === 'noise-small') return [bytes(64 * 64 * 4, 7654321), 64]
  if (name === 'grey') return [grey(bytes(256 * 256, 42)), 256]
  if (name === 'grey-small') return [grey(bytes(64 * 64, 43)), 64]
  if (name === 'blue') return [grey(blue(128)), 128]
  if (name === 'font') return [font(), 1024]
  if (name !== 'bayer') return null
  const at = (x: number, y: number) => [0, 1, 2].reduce((v, b) => v * 4 + (((((x ^ y) >> b) & 1) << 1) | ((y >> b) & 1)), 0)
  return [grey(Uint8Array.from({ length: 64 }, (_, i) => at(i % 8, i >> 3) * 4 + 2)), 8]
}

export function stockTexture(gl: WebGL2RenderingContext, name: string): Tex | null {
  const raw = data(name)
  const mode = TEXTURES.indexOf(name)
  if (!raw && mode < 0) return null
  const n = raw?.[1] ?? 1024
  const t = texture(gl, gl.TEXTURE_2D, [n, n, 1])
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, n, n, 0, gl.RGBA, gl.UNSIGNED_BYTE, raw?.[0] ?? null)
  if (!raw) bake(gl, TEXTURE, n, [[gl.TEXTURE_2D, t.tex]], (at) => gl.uniform1i(at('mode'), mode))
  gl.bindTexture(gl.TEXTURE_2D, t.tex)
  gl.generateMipmap(gl.TEXTURE_2D)
  t.mips = true
  return t
}

/** `pano`: 360° fotoğrafın dokusu; yoksa hazır göklerden biri. */
export function stockCube(gl: WebGL2RenderingContext, name: string, pano?: Tex): Tex | null {
  const mode = pano ? 4 : SKIES.indexOf(name)
  if (mode < 0) return null
  const n = 512
  const t = texture(gl, gl.TEXTURE_CUBE_MAP, [n, n, 1])
  const faces = [0, 1, 2, 3, 4, 5].map((i): [number, WebGLTexture] => [gl.TEXTURE_CUBE_MAP_POSITIVE_X + i, t.tex])
  for (const [f] of faces) gl.texImage2D(f, 0, gl.RGBA8, n, n, 0, gl.RGBA, gl.UNSIGNED_BYTE, null)
  bake(gl, SKY, n, faces, (at, i) => {
    gl.uniform1i(at('mode'), mode)
    gl.uniform1i(at('face'), i)
    gl.uniform1f(at('side'), n)
    if (pano) {
      gl.activeTexture(gl.TEXTURE0)
      gl.bindSampler(0, null)
      gl.bindTexture(gl.TEXTURE_2D, pano.tex)
      gl.uniform1i(at('pano'), 0)
    }
  })
  gl.bindTexture(gl.TEXTURE_CUBE_MAP, t.tex)
  gl.generateMipmap(gl.TEXTURE_CUBE_MAP)
  t.mips = true
  return t
}

export function stockVolume(gl: WebGL2RenderingContext, name: string): Tex {
  const n = 32
  const t = texture(gl, gl.TEXTURE_3D, [n, n, n])
  gl.texImage3D(gl.TEXTURE_3D, 0, gl.RGBA8, n, n, n, 0, gl.RGBA, gl.UNSIGNED_BYTE, name === 'rgba' ? bytes(n * n * n * 4, 11) : grey(bytes(n * n * n, 12)))
  gl.generateMipmap(gl.TEXTURE_3D)
  t.mips = true
  return t
}

function bake(gl: WebGL2RenderingContext, code: string, n: number, targets: [number, WebGLTexture][], set: (at: (n: string) => WebGLUniformLocation | null, i: number) => void) {
  const { program, at } = finish(gl, start(gl, code))
  const f = gl.createFramebuffer()
  gl.bindFramebuffer(gl.FRAMEBUFFER, f)
  gl.viewport(0, 0, n, n)
  gl.useProgram(program)
  targets.forEach(([target, tex], i) => {
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, target, tex, 0)
    set(at, i)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  })
  gl.bindFramebuffer(gl.FRAMEBUFFER, null)
  gl.deleteFramebuffer(f)
  gl.deleteProgram(program)
}
