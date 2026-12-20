// Sürüklenen kaydırıcılar: değer hemen görünür, istekler seyreltilir, yoldaki eski durum geri çekmez.
export class Drafts {
  #values = $state<Record<string, number>>({})
  #timers = new Map<string, { send?: ReturnType<typeof setTimeout>; end?: ReturnType<typeof setTimeout>; next?: () => void }>()

  get = (key: string, real: number) => this.#values[key] ?? real

  set(key: string, value: number, send: (v: number) => void) {
    const x = this.#timers.get(key) ?? {}
    this.#timers.set(key, x)
    this.#values[key] = value
    x.next = () => send(value)
    x.send ??= setTimeout(() => {
      x.send = undefined
      x.next?.()
    }, 40)
    clearTimeout(x.end)
    x.end = setTimeout(() => delete this.#values[key], 900)
  }
}
