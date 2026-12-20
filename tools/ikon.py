#!/usr/bin/env python3
"""winloom'ın simgesi: üç çözgü (dikey, yün) ve üç atkı (yatay: kökboya, safran, çivit) ipliğinden bir dokuma.
Bağımlılığı yok; app/icons/ altına PNG'leri ve icon.ico'yu, ui/public/ altına icon.svg'yi yazar."""
import struct, zlib, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
BG = (0x1d, 0x1b, 0x19)
WOOL = (0xf1, 0xe8, 0xd8)
WEFT = [(0xe2, 0x65, 0x4a), (0xe3, 0xab, 0x3f), (0x6d, 0x8f, 0xf0)]
# 0..1 birim karede: ipliklerin ortaları, kalınlığı ve uçları
MID = [0.29, 0.5, 0.71]
HALF, A, B = 0.073, 0.15, 0.85
GAP = 0.026

def rrect(x, y, x0, y0, x1, y1, r):
    cx = min(max(x, x0 + r), x1 - r); cy = min(max(y, y0 + r), y1 - r)
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r

def color(x, y):
    if not rrect(x, y, 0.02, 0.02, 0.98, 0.98, 0.22):
        return None
    v = next((i for i, m in enumerate(MID) if rrect(x, y, m - HALF, A, m + HALF, B, HALF)), None)
    h = next((i for i, m in enumerate(MID) if rrect(x, y, A, m - HALF, B, m + HALF, HALF)), None)
    # Üstteki ipliğin iki yanında alttaki ince bir boşlukla kesilir: dokuma böyle okunur.
    for i, mv in enumerate(MID):
        for j, mh in enumerate(MID):
            over_h = (i + j) % 2 == 0
            if over_h and h is None and v == i and abs(y - mh) < HALF + GAP: return BG
            if not over_h and v is None and h == j and abs(x - mv) < HALF + GAP: return BG
    if v is not None and h is not None:
        return WEFT[h] if (v + h) % 2 == 0 else WOOL
    if h is not None: return WEFT[h]
    if v is not None: return WOOL
    return BG

def render(n, s=6):
    rows = []
    for py in range(n):
        row = bytearray([0])
        for px in range(n):
            r = g = b = a = 0
            for sy in range(s):
                for sx in range(s):
                    c = color((px + (sx + .5) / s) / n, (py + (sy + .5) / s) / n)
                    if c: r += c[0]; g += c[1]; b += c[2]; a += 1
            row += bytes([r // a, g // a, b // a, a * 255 // (s * s)]) if a else bytes(4)
        rows.append(bytes(row))
    def chunk(t, d): return struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', n, n, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(b''.join(rows), 9)) + chunk(b'IEND', b'')

def svg():
    out = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect x="2" y="2" width="96" height="96" rx="22" fill="#%02x%02x%02x"/>' % BG]
    def bar(x0, y0, x1, y1, c, rx=7.3): out.append('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="%.1f" fill="#%02x%02x%02x"/>' % (x0, y0, x1 - x0, y1 - y0, rx, *c))
    for m in MID: bar(m*100-7.3, 15, m*100+7.3, 85, WOOL)
    for j, m in enumerate(MID):
        bar(15, m*100-7.3, 85, m*100+7.3, WEFT[j])
    for i, mv in enumerate(MID):
        for j, mh in enumerate(MID):
            x, y = mv*100, mh*100
            if (i + j) % 2: 
                bar(x-9.9, y-7.3, x+9.9, y+7.3, BG, 0); bar(x-7.3, y-10.5, x+7.3, y+10.5, WOOL, 0)
            else:
                bar(x-7.3, y-9.9, x+7.3, y+9.9, BG, 0); bar(x-10.5, y-7.3, x+10.5, y+7.3, WEFT[j], 0)
    return ''.join(out) + '</svg>\n'

icons = ROOT / 'app/icons'; icons.mkdir(parents=True, exist_ok=True)
sizes = [16, 20, 24, 32, 48, 64, 128, 256]
png = {n: render(n) for n in sizes}
for n in (32, 128, 256): (icons / f'{n}.png').write_bytes(png[n])
ico = [n for n in sizes if n != 128]
head = struct.pack('<HHH', 0, 1, len(ico)); off = 6 + 16 * len(ico); body = b''
for n in ico:
    head += struct.pack('<BBBBHHII', n % 256, n % 256, 0, 0, 1, 32, len(png[n]), off + len(body)); body += png[n]
(icons / 'icon.ico').write_bytes(head + body)
pub = ROOT / 'ui/public'; pub.mkdir(exist_ok=True); (pub / 'icon.svg').write_text(svg())
