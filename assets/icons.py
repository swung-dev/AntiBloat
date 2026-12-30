"""Draws antibloat.ico, files.ico, folder.ico, view.ico, tasks.ico, notepad.ico, clip.ico, term.ico, board.ico, web.ico, music.ico, cord.ico, gram.ico and antibloat.png. Run it from the project folder: python assets/icons.py (needs Pillow)."""
import io, struct
from PIL import Image, ImageChops, ImageDraw

ORANGE, K = (255, 107, 26), 8  # K: drawn this many times larger, then made smaller for soft edges

def canvas(n): return Image.new('RGBA', (n * K, n * K))
def box(n, x, y, w, h, r):
    m = Image.new('L', (n * K, n * K)); ImageDraw.Draw(m).rounded_rectangle([x * K, y * K, (x + w) * K - 1, (y + h) * K - 1], r * K, fill=255); return m
def fall(n, y, h, a, b):
    """From colour a at y down to colour b at y + h."""
    c = Image.new('RGBA', (1, n * K))
    for i in range(n * K): p = min(max((i / K - y) / h, 0), 1); c.putpixel((0, i), tuple(round(s + (e - s) * p) for s, e in zip(a, b)) + (255,))
    return c.resize((n * K, n * K))
def put(img, mask, fill): img.paste(fill if isinstance(fill, Image.Image) else Image.new('RGBA', img.size, fill + (255,)), (0, 0), mask)
def rim(img, outer, inner, light):
    """A thin line of light along the inside of a shape."""
    line = ImageChops.subtract(outer, inner).point(lambda v: v * light // 100); img.alpha_composite(Image.merge('RGBA', [Image.new('L', img.size, 255)] * 3 + [line]))
def done(img, n): return img.convert('RGBa').resize((n, n), Image.BOX).convert('RGBA')

# size: (large square, gap, small square), chosen so that every edge lies between two pixels
MARK = {16: (4, 2, 2), 20: (5, 2, 3), 24: (7, 2, 3), 32: (9, 2, 5), 40: (12, 2, 6), 48: (14, 4, 6), 64: (18, 6, 8), 128: (38, 10, 16), 256: (76, 20, 32)}
def antibloat(n):
    s, g, small = MARK[n]; out = {64: 1, 128: 3, 256: 6}.get(n, 0); w = n - 2 * out; r = w * 0.225
    img = canvas(n); tile = box(n, out, out, w, w, r); put(img, tile, fall(n, out, w, (52, 52, 54), (14, 14, 15)))
    thin = max(1, n / 128); rim(img, tile, box(n, out + thin, out + thin, w - 2 * thin, w - 2 * thin, r - thin), 26)
    m = (n - 2 * s - g) // 2
    for x, y in ((m, m), (m + s + g, m), (m, m + s + g)): put(img, box(n, x, y, s, s, s * 0.27), (255, 255, 255))
    c = m + s + g + (s - small) / 2; put(img, box(n, c, c, small, small, small * 0.27), ORANGE)
    return done(img, n)

def files(n): return folder(n, True)
def folder(n, spot=False):
    p = lambda v: max(1, round(v * n)) if n < 128 else v * n
    img = canvas(n); x, w = p(0.055), n - 2 * p(0.055); top, body, front, low = p(0.15), p(0.245), p(0.375), n - p(0.13); r = max(1.2, n * 0.055)
    back = ImageChops.lighter(box(n, x, top, p(0.4), low - top, r), box(n, x, body, w, low - body, r)); put(img, back, fall(n, top, front - top, (112, 112, 116), (84, 84, 88)))
    i = p(0.05); put(img, box(n, x + i, front - p(0.075), w - 2 * i, p(0.2), max(1, r * 0.6)), (240, 240, 242))
    f = box(n, x, front, w, low - front, r); put(img, f, fall(n, front, low - front, (158, 158, 163), (104, 104, 109)))
    if n >= 24: t = max(1, n / 110); rim(img, f, box(n, x, front + t, w, low - front + 9, r), 34)
    s = max(3, p(0.125)); e = max(2, p(0.085))
    if spot: put(img, box(n, x + w - e - s, low - e - s, s, s, s * 0.27), ORANGE)
    return done(img, n)

def view(n):
    """A picture in the colours of the folder: hills, and the orange square as the sun."""
    p = lambda v: max(1, round(v * n)) if n < 128 else v * n
    img = canvas(n); x, w = p(0.055), n - 2 * p(0.055); top, h = p(0.13), n - 2 * p(0.13); r = max(1.5, n * 0.09)
    tile = box(n, x, top, w, h, r); put(img, tile, fall(n, top, h, (158, 158, 163), (104, 104, 109)))
    if n >= 24: t = max(1, n / 110); rim(img, tile, box(n, x, top + t, w, h + 9, r), 34)
    hills = Image.new('L', img.size); d = ImageDraw.Draw(hills); low = (top + h) * K
    d.polygon([(x * K, low), (x * K, (top + h * 0.74) * K), ((x + w * 0.3) * K, (top + h * 0.42) * K), ((x + w * 0.56) * K, (top + h * 0.78) * K), ((x + w * 0.72) * K, (top + h * 0.6) * K), ((x + w) * K, (top + h * 0.86) * K), ((x + w) * K, low)], fill=255)
    put(img, ImageChops.multiply(hills, tile), (240, 240, 242))
    s = max(3, p(0.15)); put(img, box(n, x + w - s - p(0.13), top + p(0.11), s, s, s * 0.27), ORANGE)
    return done(img, n)

def tasks(n):
    """A heartbeat on a tile like the others, and the orange square at its end."""
    p = lambda v: max(1, round(v * n)) if n < 128 else v * n
    img = canvas(n); x, w = p(0.055), n - 2 * p(0.055); top, h = p(0.13), n - 2 * p(0.13); r = max(1.5, n * 0.09)
    tile = box(n, x, top, w, h, r); put(img, tile, fall(n, top, h, (158, 158, 163), (104, 104, 109)))
    if n >= 24: t = max(1, n / 110); rim(img, tile, box(n, x, top + t, w, h + 9, r), 34)
    line = Image.new('L', img.size); d = ImageDraw.Draw(line); wide = max(1.4, n * 0.062) * K
    pts = [((x + w * a) * K, (top + h * b) * K) for a, b in ((0.12, 0.56), (0.3, 0.56), (0.42, 0.24), (0.56, 0.8), (0.66, 0.5))]
    d.line(pts, fill=255, width=round(wide), joint='curve')
    for a in (pts[0], pts[-1]): d.ellipse([a[0] - wide / 2, a[1] - wide / 2, a[0] + wide / 2, a[1] + wide / 2], fill=255)
    put(img, line, (240, 240, 242))
    s = max(3, p(0.15)); put(img, box(n, x + w * 0.76, top + h * 0.5 - s / 2, s, s, s * 0.27), ORANGE)
    return done(img, n)

def notepad(n):
    """Lines of text on a tile like the others, and the orange square where one writes."""
    p = lambda v: max(1, round(v * n)) if n < 128 else v * n
    img = canvas(n); x, w = p(0.055), n - 2 * p(0.055); top, h = p(0.13), n - 2 * p(0.13); r = max(1.5, n * 0.09)
    tile = box(n, x, top, w, h, r); put(img, tile, fall(n, top, h, (158, 158, 163), (104, 104, 109)))
    if n >= 24: t = max(1, n / 110); rim(img, tile, box(n, x, top + t, w, h + 9, r), 34)
    thick, s, left = p(0.07), max(3, p(0.15)), x + p(0.14)
    for a, long in ((0.2, 0.62), (0.44, 0.5), (0.68, 0.3)):
        y = top + (round(h * a) if n < 128 else h * a); put(img, box(n, left, y, p(long), thick, thick / 2), (240, 240, 242))
        if a == 0.68: put(img, box(n, left + p(long) + p(0.06), y + (thick - s) / 2, s, s, s * 0.27), ORANGE)
    return done(img, n)

def clip(n):
    """The moment that was just there: an arrow that turns back, on a tile like the others, and the orange square as its record button."""
    p = lambda v: max(1, round(v * n)) if n < 128 else v * n
    img = canvas(n); x, w = p(0.055), n - 2 * p(0.055); top, h = p(0.13), n - 2 * p(0.13); r = max(1.5, n * 0.09)
    tile = box(n, x, top, w, h, r); put(img, tile, fall(n, top, h, (158, 158, 163), (104, 104, 109)))
    if n >= 24: t = max(1, n / 110); rim(img, tile, box(n, x, top + t, w, h + 9, r), 34)
    line = Image.new('L', img.size); d = ImageDraw.Draw(line); cx, cy, q, wide = n / 2 * K, (top + h / 2) * K, h * 0.335 * K, max(1.4, n * 0.066) * K
    d.arc([cx - q, cy - q, cx + q, cy + q], -128, 178, fill=255, width=round(wide))
    import math
    a = math.radians(-128); e = q - wide / 2; tx, ty = cx + e * math.cos(a), cy + e * math.sin(a); s = max(1.9, n * 0.092) * K
    d.polygon([(tx - s * 1.15, ty + s * 0.1), (tx + s * 0.55, ty - s * 1.0), (tx + s * 0.5, ty + s * 0.95)], fill=255)
    put(img, line, (240, 240, 242))
    s = max(3, p(0.145)); put(img, box(n, (n - s) / 2, top + (h - s) / 2, s, s, s * 0.27), ORANGE)
    return done(img, n)

def term(n):
    """The sign where one writes in a terminal, on a tile like the others, and the orange square as its cursor."""
    p = lambda v: max(1, round(v * n)) if n < 128 else v * n
    img = canvas(n); x, w = p(0.055), n - 2 * p(0.055); top, h = p(0.13), n - 2 * p(0.13); r = max(1.5, n * 0.09)
    tile = box(n, x, top, w, h, r); put(img, tile, fall(n, top, h, (158, 158, 163), (104, 104, 109)))
    if n >= 24: t = max(1, n / 110); rim(img, tile, box(n, x, top + t, w, h + 9, r), 34)
    line = Image.new('L', img.size); d = ImageDraw.Draw(line); wide = max(1.5, n * 0.07) * K
    pts = [((x + w * a) * K, (top + h * b) * K) for a, b in ((0.18, 0.27), (0.4, 0.5), (0.18, 0.73))]
    d.line(pts, fill=255, width=round(wide), joint='curve')
    for a in pts: d.ellipse([a[0] - wide / 2, a[1] - wide / 2, a[0] + wide / 2, a[1] + wide / 2], fill=255)
    put(img, line, (240, 240, 242))
    s = max(3, p(0.15)); y = top + h * 0.73 - s / 2; put(img, box(n, x + w * 0.54, round(y) if n < 128 else y, s * 2, s, s * 0.27), ORANGE)
    return done(img, n)

def board(n):
    """Four keys on a tile like the others, and one of them is pressed."""
    p = lambda v: max(1, round(v * n)) if n < 128 else v * n
    img = canvas(n); x, w = p(0.055), n - 2 * p(0.055); top, h = p(0.13), n - 2 * p(0.13); r = max(1.5, n * 0.09)
    tile = box(n, x, top, w, h, r); put(img, tile, fall(n, top, h, (158, 158, 163), (104, 104, 109)))
    if n >= 24: t = max(1, n / 110); rim(img, tile, box(n, x, top + t, w, h + 9, r), 34)
    s, g = max(3, p(0.2)), max(1, p(0.07)); a, b = (n - 2 * s - g) / 2, top + (h - 2 * s - g) / 2
    if n < 128: a, b = round(a), round(b)
    for i, (dx, dy) in enumerate(((0, 0), (1, 0), (0, 1), (1, 1))): put(img, box(n, a + dx * (s + g), b + dy * (s + g), s, s, s * 0.27), ORANGE if i == 1 else (240, 240, 242))
    return done(img, n)

def web(n):
    """A globe on a tile like the others, and the orange square as the place on it one looks at."""
    p = lambda v: max(1, round(v * n)) if n < 128 else v * n
    img = canvas(n); x, w = p(0.055), n - 2 * p(0.055); top, h = p(0.13), n - 2 * p(0.13); r = max(1.5, n * 0.09)
    tile = box(n, x, top, w, h, r); put(img, tile, fall(n, top, h, (158, 158, 163), (104, 104, 109)))
    if n >= 24: t = max(1, n / 110); rim(img, tile, box(n, x, top + t, w, h + 9, r), 34)
    line = Image.new('L', img.size); d = ImageDraw.Draw(line); cx, cy, q, wide = n / 2 * K, (top + h / 2) * K, h * 0.36 * K, round(max(1.1, n * 0.05) * K)
    d.ellipse([cx - q, cy - q, cx + q, cy + q], outline=255, width=wide)
    d.ellipse([cx - q * 0.46, cy - q, cx + q * 0.46, cy + q], outline=255, width=wide)
    d.rectangle([cx - q + wide / 2, cy - wide / 2, cx + q - wide / 2, cy + wide / 2], fill=255)
    put(img, line, (240, 240, 242))
    s = max(3, p(0.17)); a, b = n / 2 + h * 0.36 * 0.72 - s / 2, top + h / 2 + h * 0.36 * 0.72 - s / 2
    if n < 128: a, b = round(a), round(b)
    put(img, box(n, a, b, s, s, s * 0.27), ORANGE)
    return done(img, n)

def music(n):
    """A record on a tile like the others, with the orange square as its label."""
    p = lambda v: max(1, round(v * n)) if n < 128 else v * n
    img = canvas(n); x, w = p(0.055), n - 2 * p(0.055); top, h = p(0.13), n - 2 * p(0.13); r = max(1.5, n * 0.09)
    tile = box(n, x, top, w, h, r); put(img, tile, fall(n, top, h, (158, 158, 163), (104, 104, 109)))
    if n >= 24: t = max(1, n / 110); rim(img, tile, box(n, x, top + t, w, h + 9, r), 34)
    disc = Image.new('L', img.size); d = ImageDraw.Draw(disc); cx, cy, q = n / 2 * K, (top + h / 2) * K, h * 0.38 * K
    d.ellipse([cx - q, cy - q, cx + q, cy + q], fill=255); put(img, disc, (36, 36, 39))
    if n >= 24:
        line = Image.new('L', img.size); d = ImageDraw.Draw(line)
        for part in (0.62, 0.81): d.ellipse([cx - q * part, cy - q * part, cx + q * part, cy + q * part], outline=255, width=max(1, round(n * 0.012 * K)))
        put(img, line, (92, 92, 97))
    s = max(3, p(0.17)); a, b = n / 2 - s / 2, top + h / 2 - s / 2
    if n < 128: a, b = round(a), round(b)
    put(img, box(n, a, b, s, s, s * 0.27), ORANGE)
    return done(img, n)

def cord(n):
    """A speech bubble on a tile like the others, and the orange square as the one who speaks."""
    p = lambda v: max(1, round(v * n)) if n < 128 else v * n
    img = canvas(n); x, w = p(0.055), n - 2 * p(0.055); top, h = p(0.13), n - 2 * p(0.13); r = max(1.5, n * 0.09)
    tile = box(n, x, top, w, h, r); put(img, tile, fall(n, top, h, (158, 158, 163), (104, 104, 109)))
    if n >= 24: t = max(1, n / 110); rim(img, tile, box(n, x, top + t, w, h + 9, r), 34)
    bw, bh = p(0.56), p(0.36); bx, by = (n - bw) / 2, top + (h - bh) / 2 - p(0.045)
    if n < 128: bx, by = round(bx), round(by)
    bubble = box(n, bx, by, bw, bh, bh * 0.3); tip = p(0.11); ImageDraw.Draw(bubble).polygon([((bx + bw * 0.22) * K, (by + bh - 1) * K), ((bx + bw * 0.22 + tip * 1.25) * K, (by + bh - 1) * K), ((bx + bw * 0.22) * K, (by + bh + tip) * K)], fill=255)
    put(img, bubble, (240, 240, 242))
    s = max(3, p(0.17)); a, b = n / 2 - s / 2, by + (bh - s) / 2
    if n < 128: a, b = round(a), round(b)
    put(img, box(n, a, b, s, s, s * 0.27), ORANGE)
    return done(img, n)

def gram(n):
    """Two speech bubbles on a tile like the others, and the orange square as what is said."""
    p = lambda v: max(1, round(v * n)) if n < 128 else v * n
    img = canvas(n); x, w = p(0.055), n - 2 * p(0.055); top, h = p(0.13), n - 2 * p(0.13); r = max(1.5, n * 0.09)
    tile = box(n, x, top, w, h, r); put(img, tile, fall(n, top, h, (158, 158, 163), (104, 104, 109)))
    if n >= 24: t = max(1, n / 110); rim(img, tile, box(n, x, top + t, w, h + 9, r), 34)
    bw, bh = p(0.46), p(0.31); ax, ay = p(0.16), top + p(0.1); bx, by = n - p(0.16) - bw, top + h - p(0.17) - bh
    put(img, box(n, ax, ay, bw, bh, bh * 0.3), (202, 202, 206))
    bubble = box(n, bx, by, bw, bh, bh * 0.3); tip = p(0.1); ImageDraw.Draw(bubble).polygon([((bx + bw * 0.78) * K, (by + bh - 1) * K), ((bx + bw * 0.78 - tip * 1.25) * K, (by + bh - 1) * K), ((bx + bw * 0.78) * K, (by + bh + tip) * K)], fill=255)
    put(img, bubble, (240, 240, 242))
    s = max(3, p(0.15)); a, b = bx + (bw - s) / 2, by + (bh - s) / 2
    if n < 128: a, b = round(a), round(b)
    put(img, box(n, a, b, s, s, s * 0.27), ORANGE)
    return done(img, n)

def ico(path, draw):
    l = []
    for n in sorted(MARK): b = io.BytesIO(); draw(n).save(b, 'PNG', optimize=True); l.append((n, b.getvalue()))
    at = 6 + 16 * len(l); head = struct.pack('<HHH', 0, 1, len(l)); data = b''
    for n, b in l: head += struct.pack('<BBBBHHII', n % 256, n % 256, 0, 0, 1, 32, len(b), at + len(data)); data += b
    open(path, 'wb').write(head + data)

if __name__ == '__main__':
    ico('assets/antibloat.ico', antibloat); ico('assets/files.ico', files); ico('assets/folder.ico', folder); ico('assets/view.ico', view); ico('assets/tasks.ico', tasks); ico('assets/notepad.ico', notepad); ico('assets/clip.ico', clip); ico('assets/term.ico', term); ico('assets/board.ico', board); ico('assets/web.ico', web); ico('assets/music.ico', music); ico('assets/cord.ico', cord); ico('assets/gram.ico', gram)
    antibloat(256).save('assets/antibloat.png', optimize=True)
