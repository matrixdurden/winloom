import { t } from './app.svelte'

// Basılan tuşları çekirdeğin anladığı adlara çevirir (crates/core/src/hotkey.rs ile aynı adlar).
const named: Record<string, string> = {
  Space: 'Space', Enter: 'Enter', Tab: 'Tab', Backspace: 'Backspace', Insert: 'Insert', Delete: 'Delete', Home: 'Home', End: 'End',
  PageUp: 'PageUp', PageDown: 'PageDown', ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right',
  PrintScreen: 'PrintScreen', Pause: 'Pause', CapsLock: 'CapsLock', ScrollLock: 'ScrollLock', ContextMenu: 'Menu',
  NumpadMultiply: 'Num*', NumpadAdd: 'Num+', NumpadSubtract: 'Num-', NumpadDecimal: 'Num.', NumpadDivide: 'Num/',
  Semicolon: 'Oem1', Equal: 'OemPlus', Comma: 'OemComma', Minus: 'OemMinus', Period: 'OemPeriod', Slash: 'Oem2', Backquote: 'Oem3',
  BracketLeft: 'Oem4', Backslash: 'Oem5', BracketRight: 'Oem6', Quote: 'Oem7', IntlBackslash: 'Oem102',
}

export function keyName(e: KeyboardEvent): string | null {
  const c = e.code
  if (/^Key[A-Z]$/.test(c)) {
    // Türkçe klavyede harfin yeri değil kendisi önemli: Windows kısayolu harfe bakar.
    const k = e.key.toUpperCase()
    return /^[A-Z]$/.test(k) ? k : String.fromCharCode(e.keyCode)
  }
  if (/^Digit\d$/.test(c)) return c.slice(5)
  if (/^Numpad\d$/.test(c)) return 'Num' + c.slice(6)
  if (/^F\d+$/.test(c)) return c
  return named[c] ?? null
}

export function combo(e: KeyboardEvent): string | null {
  const key = keyName(e)
  if (!key) return null
  return [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Win', key].filter(Boolean).join('+')
}

const arrows: Record<string, string> = { Up: '↑', Down: '↓', Left: '←', Right: '→' }
const words: Record<string, [string, string]> = {
  Space: ['Space', 'Boşluk'], MouseLeft: ['Left click', 'Sol tık'], MouseRight: ['Right click', 'Sağ tık'], MouseMiddle: ['Middle button', 'Orta tuş'],
  Mouse4: ['Mouse 4', 'Fare 4'], Mouse5: ['Mouse 5', 'Fare 5'],
}
export const pretty = (keys: string) => keys.split(/\+(?!$)/).map((k) => arrows[k] ?? (words[k] ? t(...words[k]) : k))
