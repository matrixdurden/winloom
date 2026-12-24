// Shader yazmaya başlamak için hazır örnekler.
import type { Text } from '$lib/types'

const files = import.meta.glob<string>('./templates/*.glsl', { query: '?raw', import: 'default', eager: true })

export const templates: { name: Text; code: string }[] = Object.keys(files)
  .sort()
  .map((k) => {
    const code = files[k]
    const line = (key: string) => new RegExp(`^// ${key}: (.+)$`, 'm').exec(code)![1]
    return { name: { en: line('ad'), tr: line('ad\\.tr') }, code: code.replace(/^\/\/ ad(\.tr)?: .+\n/gm, '') }
  })
