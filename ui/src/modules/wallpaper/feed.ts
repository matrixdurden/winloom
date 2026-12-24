// Çizime giren canlı şeyler: imleç, ses, hava.
import { module, on } from '$lib/app.svelte'
import type { Inputs } from './channels'
import type { Screen, WallpaperState } from './list'

const weather = () => (module('wallpaper')?.state as WallpaperState | undefined)?.weather?.sky ?? [0, 0, 0, 0]

/** Masaüstü penceresi: Rust'ın gönderdikleri. */
export function desktopFeed(screen: () => Screen | undefined) {
  let mouse: Inputs['mouse'] = null
  let audio: Inputs['audio'] = null
  let down = false
  let keys: Inputs['keys'] = new Set()
  const stop = [
    on('wallpaper', 'mouse', (p: [number, number, boolean] | null) => {
      const s = screen()
      down = !!p?.[2]
      mouse = p && s && p[0] >= s.x && p[0] < s.x + s.w && p[1] >= s.y && p[1] < s.y + s.h ? [(p[0] - s.x) / devicePixelRatio, (p[1] - s.y) / devicePixelRatio] : null
    }),
    on('wallpaper', 'keys', (k: number[]) => (keys = new Set(k))),
    on('wallpaper', 'audio', ({ freq, wave }: { freq: number[]; wave: number[] }) => {
      audio = new Uint8Array(1024)
      audio.set(freq)
      for (let i = 0; i < 512; i++) audio[512 + i] = wave[i >> 2]
    }),
  ]
  return {
    read(): Inputs {
      const r = { mouse, down, keys, audio, weather: weather() }
      // Aynı ses karesi ekran kartına bir kez yüklenir.
      audio = null
      return r
    },
    stop: () => stop.forEach((f) => f()),
  }
}

const none: Inputs['keys'] = new Set()
/** Önizleme: müziğe tepki görünsün diye dakikada 112 vuruşluk örnek ses. */
export function demoFeed(hand: () => Partial<Inputs> = () => ({})) {
  return (): Inputs => {
    const t = performance.now() / 1000
    const beat = Math.exp(-((t * 112) / 60 % 1) * 5)
    const audio = new Uint8Array(1024)
    for (let i = 0; i < 512; i++) {
      const x = i / 512
      audio[i] = Math.max(0, 215 * Math.exp(-x * 3.2) * (0.62 + 0.38 * beat * Math.exp(-x * 24) + 0.16 * Math.sin(t * 3 + i * 0.35) * Math.exp(-x * 2)))
      audio[512 + i] = 128 + 60 * Math.sin(i * 0.09 + t * 9) * (0.3 + 0.7 * beat)
    }
    return { mouse: null, down: false, keys: none, audio, weather: weather(), ...hand() }
  }
}
