// Görüntünün üstüne çizilenler. Koordinatlar donmuş görüntünün pikselleri; aynı çizim hem ekranda
// hem dışa verilen resimde kullanılır.

export type Tool = 'pen' | 'marker' | 'line' | 'arrow' | 'box' | 'circle' | 'text' | 'step' | 'blur'

export interface Mark {
  tool: Tool
  color: string
  width: number
  /** Serbest çizimde bütün yol, öbürlerinde iki uç. */
  points: [number, number][]
  text?: string
}

export type Rect = [x: number, y: number, w: number, h: number]

export const rectOf = (a: [number, number], b: [number, number]): Rect => [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1])]

/** Shift: kutu kareye, çizgi 45 derecenin katına oturur. */
export function straight(tool: Tool, a: [number, number], b: [number, number]): [number, number] {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]]
  if (tool === 'line' || tool === 'arrow') {
    const step = Math.PI / 4
    const angle = Math.round(Math.atan2(dy, dx) / step) * step
    const len = Math.hypot(dx, dy)
    return [a[0] + Math.cos(angle) * len, a[1] + Math.sin(angle) * len]
  }
  const size = Math.max(Math.abs(dx), Math.abs(dy))
  return [a[0] + Math.sign(dx || 1) * size, a[1] + Math.sign(dy || 1) * size]
}

export const fontSize = (width: number) => 10 + width * 4
/** Açık rengin üstüne koyu, koyunun üstüne açık yazı. */
export const inkOn = (hex: string) => {
  const n = parseInt(hex.slice(1), 16)
  return ((n >> 16) * 299 + ((n >> 8) & 255) * 587 + (n & 255) * 114) / 1000 > 150 ? '#111' : '#fff'
}

function path(c: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D, m: Mark) {
  const [a, b] = [m.points[0], m.points.at(-1)!]
  c.beginPath()
  c.moveTo(...a)
  // Noktaların ortalarından geçen eğri: köşeli değil, elle çizilmiş gibi durur.
  for (let i = 1; i < m.points.length - 1; i++) {
    const [p, q] = [m.points[i], m.points[i + 1]]
    c.quadraticCurveTo(p[0], p[1], (p[0] + q[0]) / 2, (p[1] + q[1]) / 2)
  }
  c.lineTo(b[0] + 0.01, b[1])
}

export function paint(c: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D, base: CanvasImageSource, marks: Mark[]) {
  let step = 0
  for (const m of marks) {
    const [a, b] = [m.points[0], m.points.at(-1)!]
    const r = rectOf(a, b)
    c.save()
    c.strokeStyle = c.fillStyle = m.color
    c.lineWidth = m.width
    c.lineCap = c.lineJoin = 'round'
    switch (m.tool) {
      case 'pen':
        path(c, m)
        c.stroke()
        break
      case 'marker': {
        // Alttaki yazı okunsun: çizginin geçtiği yerde ekranın kendisi renkle çarpılır.
        c.lineWidth = m.width * 5
        const pad = c.lineWidth
        const xs = m.points.map((p) => p[0])
        const ys = m.points.map((p) => p[1])
        const [x, y] = [Math.floor(Math.min(...xs) - pad), Math.floor(Math.min(...ys) - pad)]
        const [w, h] = [Math.ceil(Math.max(...xs) + pad) - x, Math.ceil(Math.max(...ys) + pad) - y]
        const s = new OffscreenCanvas(w, h).getContext('2d')!
        s.translate(-x, -y)
        s.strokeStyle = m.color
        s.lineWidth = m.width * 5
        s.lineJoin = 'round'
        path(s, m)
        s.stroke()
        s.globalCompositeOperation = 'multiply'
        s.drawImage(base, x, y, w, h, x, y, w, h)
        s.globalCompositeOperation = 'destination-in'
        path(s, m)
        s.stroke()
        c.drawImage(s.canvas, x, y)
        break
      }
      case 'line':
        c.beginPath()
        c.moveTo(...a)
        c.lineTo(...b)
        c.stroke()
        break
      case 'arrow': {
        const angle = Math.atan2(b[1] - a[1], b[0] - a[0])
        const head = Math.min(8 + m.width * 3.2, Math.hypot(b[0] - a[0], b[1] - a[1]))
        c.beginPath()
        c.moveTo(...a)
        c.lineTo(b[0] - Math.cos(angle) * head * 0.8, b[1] - Math.sin(angle) * head * 0.8)
        c.stroke()
        c.beginPath()
        c.moveTo(...b)
        for (const side of [-0.45, 0.45]) c.lineTo(b[0] - Math.cos(angle + side) * head, b[1] - Math.sin(angle + side) * head)
        c.closePath()
        c.fill()
        break
      }
      case 'box':
        c.beginPath()
        c.roundRect(...r, Math.min(4, r[2] / 2, r[3] / 2))
        c.stroke()
        break
      case 'circle':
        c.beginPath()
        c.ellipse(r[0] + r[2] / 2, r[1] + r[3] / 2, r[2] / 2, r[3] / 2, 0, 0, Math.PI * 2)
        c.stroke()
        break
      case 'text': {
        const size = fontSize(m.width)
        c.font = `600 ${size}px "Hanken Grotesk Variable", "Segoe UI", sans-serif`
        c.textBaseline = 'top'
        c.lineWidth = Math.max(2, size / 8)
        c.strokeStyle = inkOn(m.color) === '#fff' ? 'rgba(255,255,255,.85)' : 'rgba(0,0,0,.7)'
        m.text?.split('\n').forEach((line, i) => {
          c.strokeText(line, a[0], a[1] + i * size * 1.25)
          c.fillText(line, a[0], a[1] + i * size * 1.25)
        })
        break
      }
      case 'step': {
        step++
        const radius = 9 + m.width * 2
        c.beginPath()
        c.arc(...a, radius, 0, Math.PI * 2)
        c.fill()
        c.fillStyle = inkOn(m.color)
        c.font = `700 ${radius * 1.15}px "Hanken Grotesk Variable", "Segoe UI", sans-serif`
        c.textAlign = 'center'
        c.textBaseline = 'middle'
        c.fillText(String(step), a[0], a[1] + radius * 0.06)
        break
      }
      case 'blur': {
        const [x, y, w, h] = r.map(Math.round)
        if (w < 2 || h < 2) break
        // İri kareler: bulanıklık geri çözülebilir, ortalaması alınmış kare çözülemez.
        const cell = Math.max(8, Math.min(w, h) / 8)
        const small = new OffscreenCanvas(Math.max(1, Math.round(w / cell)), Math.max(1, Math.round(h / cell)))
        const s = small.getContext('2d')!
        s.imageSmoothingQuality = 'high'
        s.drawImage(base, x, y, w, h, 0, 0, small.width, small.height)
        c.imageSmoothingEnabled = false
        c.drawImage(small, x, y, w, h)
        break
      }
    }
    c.restore()
  }
}
