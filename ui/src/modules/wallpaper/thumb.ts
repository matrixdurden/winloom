// Galerideki küçük resimler: tek tek, birer kez çizilir ve saklanır.
import { call } from '$lib/app.svelte'
import { Engine } from './engine'
import { demoFeed } from './feed'
import { filled, parse, type Values } from './format'
import { codeOf, fileUrl } from './list'

const [W, H] = [480, 300]
const done = new Map<string, Promise<string | null>>()
let queue: Promise<unknown> = Promise.resolve()

export function thumb(id: string, key: string, values: Values | undefined): Promise<string | null> {
  const k = `${id}/${key}/${JSON.stringify(values ?? {})}`
  if (!done.has(k)) {
    const p = queue.then(() => draw(id, values).catch(() => null))
    // Aralarda sayfa nefes alsın.
    queue = p.then(() => new Promise((r) => setTimeout(r, 30)))
    done.set(k, p)
  }
  return done.get(k)!
}

const draw = async (id: string, values: Values | undefined) => paint(codeOf(id) ?? (await call<string>('wallpaper', 'shader', { id })), values)

/** Kanal seçicideki hazır dokular. */
export const sample = (code: string) => {
  if (!done.has(code)) done.set(code, (queue = queue.then(() => paint(code, undefined).catch(() => null))) as Promise<string | null>)
  return done.get(code)!
}

async function paint(code: string, values: Values | undefined) {
  const source = parse(code)
  const canvas = document.createElement('canvas')
  const e = new Engine(canvas, source, { url: fileUrl, trouble: () => {} })
  try {
    await e.loaded
    e.resize(W, H)
    e.set(filled(source.params, values))
    const feed = demoFeed()
    // Önceki kareyi okuyanlar (Akış) ancak birikince görünür.
    const frames = source.passes.filter((p) => p.id !== 'sound').length > 1 ? 120 : 1
    for (let i = 0; i < frames; i++) {
      const now = feed()
      e.pull(now)
      e.draw(i * 33 + 1, now, 24 + i * 0.033)
    }
    const flat = Object.assign(document.createElement('canvas'), { width: W, height: H })
    flat.getContext('2d')!.drawImage(canvas, 0, 0)
    const blob = await new Promise<Blob | null>((r) => flat.toBlob(r, 'image/webp', 0.9))
    return blob && URL.createObjectURL(blob)
  } finally {
    e.destroy()
  }
}
