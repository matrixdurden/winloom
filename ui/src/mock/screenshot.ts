import type { MockModule } from './index'
import { tr } from './lang'

const config: any = { always_save: false, always_copy: true, cursor: false, notify: true, delay: 0 }
function picture(w: number, h: number, hue: number) {
  const c = document.createElement('canvas')
  ;[c.width, c.height] = [w, h]
  const x = c.getContext('2d')!
  x.fillStyle = `hsl(${hue} 30% 22%)`
  x.fillRect(0, 0, w, h)
  for (let i = 0; i < 9; i++) {
    x.fillStyle = `hsl(${hue + i * 24} 55% 55%)`
    x.fillRect(w * 0.1 + i * w * 0.08, h * 0.2 + i * h * 0.05, w * 0.12, h * 0.3)
  }
  return c.toDataURL('image/png')
}
export default {
  state: () => ({ config, folder: 'C:\\Users\\sen\\Pictures\\Ekran görüntüleri', again: true, pins: 1 }),
  summary: () => ({ value: tr('Hazır', 'Ready'), detail: tr('Ekran görüntüleri', 'Screenshots'), tone: 'plain' }),
  call(method, args) {
    if (method === 'config') Object.assign(config, args)
    if (method === 'recent') return [10, 120, 220].map((h, i) => ({ path: `C:\\${i}.png`, name: `2026-12-20 1${i}.04.11`, url: picture(480, 300, h) }))
    if (method === 'pin') return picture(480, 300, 200)
    if (method === 'frozen') {
      const [w, h] = [innerWidth * devicePixelRatio, innerHeight * devicePixelRatio].map(Math.round)
      return { url: picture(w, h, 210), tools: null, scene: { size: [w, h], cursor: [w / 2, h / 2], monitors: [[0, 0, w, h]], windows: [[w * 0.1, h * 0.15, w * 0.5, h * 0.6]].map((r) => r.map(Math.round)) } }
    }
  },
} satisfies MockModule
