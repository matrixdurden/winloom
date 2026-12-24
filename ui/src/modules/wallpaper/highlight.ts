// GLSL renklendirme: yazı alanının arkasındaki kopya için HTML.
const token = /(\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$))|(^[ \t]*#[^\n]*)|\b(\d+\.?\d*(?:e[+-]?\d+)?[fu]?|0x[\da-f]+u?)\b|(\.\d+f?)|\b(void|float|int|uint|bool|u?vec[234]|[ib]vec[234]|mat[234](?:x[234])?|sampler(?:2D|3D|Cube)|struct)\b|\b(if|else|for|while|do|switch|case|default|break|continue|return|discard|const|in|out|inout|uniform|true|false|highp|mediump|lowp|precision)\b|\b(i(?:Time|Resolution|Mouse|Date|Frame|TimeDelta|FrameRate|SampleRate|Audio|Weather|Channel[0-3]|ChannelTime|ChannelResolution)|gl_\w+|main(?:Image|Sound|Cubemap))\b|\b([a-z]\w*)(?=\s*\()|[&<>]/gim
const kinds = ['note', 'pre', 'num', 'num', 'type', 'word', 'own', 'call']
const safe = (s: string) => s.replace(/[&<>]/g, (c) => `&#${c.charCodeAt(0)};`)

export const highlight = (code: string) =>
  code.replace(token, (all, ...g) => {
    const i = kinds.findIndex((_, i) => g[i] !== undefined)
    return i < 0 ? safe(all) : `<i class="${kinds[i]}">${safe(all)}</i>`
  }) + '\n'
