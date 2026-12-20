// Büyüteç: imlecin çevresindeki simgeler büyür, imlecin altındaki nokta yerinde kalır.

/** Etkinin her iki yana uzandığı mesafe (simge cinsinden). */
export const REACH = 2.4

/**
 * `n` simgenin ölçekleri ve dock'un kayması. `start`: ilk yuvanın büyümemiş başlangıcı, `x`: imleç, `k`: 0–1
 * etkinin açılması. Dock ortalı durduğundan büyüme iki yana eşit dağılır; `shift` imlecin altını yerine getirir.
 */
export function magnify(n: number, size: number, gap: number, start: number, x: number, zoom: number, k: number) {
  const unit = size + gap
  const at = Math.min(Math.max(x, start), start + n * unit)
  const scales: number[] = []
  let left = 0
  let right = 0
  for (let i = 0; i < n; i++) {
    const far = Math.abs(at - (start + (i + 0.5) * unit)) / (unit * REACH)
    const s = far >= 1 ? 1 : 1 + (zoom - 1) * k * Math.cos((far * Math.PI) / 2) ** 2
    scales.push(s)
    const grown = size * (s - 1)
    const before = Math.min(1, Math.max(0, (at - start - i * unit) / unit))
    left += grown * before
    right += grown * (1 - before)
  }
  return { scales, shift: (right - left) / 2 }
}

/** Büyütmenin dock'u en çok ne kadar uzattığı. */
export const growth = (size: number, zoom: number) => size * (zoom - 1) * (REACH + 1) * 2

/** Uzun listede simgeler ekrana sığacak kadar küçülür. */
export function fit(size: number, n: number, gap: number, rest: number, room: number) {
  return n ? Math.max(20, Math.min(size, Math.floor((room - rest) / n - gap))) : size
}
