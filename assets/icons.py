"""Draws the icons of Hyper, all black and white: a dark tile, and one white sign made of round bars. Run it from the project folder: python assets/icons.py (needs Pillow)."""
import io, math, struct, sys
from PIL import Image, ImageChops, ImageDraw

K = 8  # drawn this many times larger, then made smaller for soft edges
WHITE, GREY = (244, 244, 245), (128, 128, 134)
SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)

class Pen:
    """Draws on a field of 256 x 256, whatever size comes out of it."""
    def __init__(self, n):
        self.n, self.f = n, n * K / 256
        self.img = Image.new('RGBA', (n * K, n * K))
    def mask(self): return Image.new('L', self.img.size)
    def put(self, m, fill): self.img.paste(Image.new('RGBA', self.img.size, fill + (255,)) if isinstance(fill, tuple) else fill, (0, 0), m)
    def at(self, v): return v * self.f
    def snap(self, v):
        """On small sizes every edge lies between two pixels."""
        return round(v * self.n / 256) * 256 / self.n if self.n <= 48 else v
    def bar(self, x, y, w, h, r=None, fill=WHITE):
        m = self.mask(); x, y, w, h = self.snap(x), self.snap(y), max(self.snap(w), 256 / self.n), max(self.snap(h), 256 / self.n); r = min(w, h) / 2 if r is None else min(r, min(w, h) / 2)
        ImageDraw.Draw(m).rounded_rectangle([self.at(x), self.at(y), self.at(x + w) - 1, self.at(y + h) - 1], self.at(r), fill=255); self.put(m, fill); return m
    def line(self, pts, w, fill=WHITE, close=False):
        m = self.mask(); d = ImageDraw.Draw(m); w = max(w, 1.5 * 256 / self.n); p = [(self.at(x), self.at(y)) for x, y in pts]
        if close: p = p + p[:1]
        d.line(p, fill=255, width=round(self.at(w)), joint='curve')
        for x, y in p: r = self.at(w) / 2; d.ellipse([x - r, y - r, x + r, y + r], fill=255)
        self.put(m, fill); return m
    def disc(self, x, y, r, fill=WHITE, w=None):
        m = self.mask(); d = ImageDraw.Draw(m); d.ellipse([self.at(x - r), self.at(y - r), self.at(x + r), self.at(y + r)], fill=255)
        if w: w = max(w, 1.5 * 256 / self.n); d.ellipse([self.at(x - r + w), self.at(y - r + w), self.at(x + r - w), self.at(y + r - w)], fill=0)
        self.put(m, fill); return m
    def shape(self, pts, fill=WHITE):
        m = self.mask(); ImageDraw.Draw(m).polygon([(self.at(x), self.at(y)) for x, y in pts], fill=255); self.put(m, fill); return m
    def fall(self, a, b):
        c = Image.new('RGBA', (1, 256)); [c.putpixel((0, i), tuple(round(s + (e - s) * i / 255) for s, e in zip(a, b)) + (255,)) for i in range(256)]
        return c.resize(self.img.size, Image.BILINEAR)
    def tile(self):
        """A square whose sides run into each other without a corner, dark, with a thin line of light at its upper edge."""
        def squircle(inset):
            r, m = 128 - inset, self.mask(); e = 5.2
            pts = [(128 + math.copysign(abs(math.cos(t)) ** (2 / e), math.cos(t)) * r, 128 + math.copysign(abs(math.sin(t)) ** (2 / e), math.sin(t)) * r) for t in (i * math.tau / 720 for i in range(720))]
            ImageDraw.Draw(m).polygon([(self.at(x), self.at(y)) for x, y in pts], fill=255); return m
        edge = 0 if self.n < 48 else 5
        out = squircle(edge); self.put(out, self.fall((58, 58, 62), (20, 20, 22)))
        if self.n >= 32:
            t = max(1.6, 256 / self.n); line = ImageChops.subtract(out, squircle(edge + t)); fade = Image.linear_gradient('L').resize(self.img.size).point(lambda v: 74 - v * 58 // 255)
            self.img.alpha_composite(Image.merge('RGBA', [Image.new('L', self.img.size, 255)] * 3 + [ImageChops.multiply(line, fade)]))
        return self
    def done(self): return self.img.convert('RGBa').resize((self.n, self.n), Image.BOX).convert('RGBA')

def lean(p, x, y, w, h, fill=WHITE, r=5):
    """A bar that leans forward, with corners that are just not sharp."""
    k = 22 / 136; f = lambda x, y: (x + (196 - y) * k, y)
    if p.n < 40: r = 0
    pts = [f(x + r, y + r), f(x + w - r, y + r), f(x + w - r, y + h - r), f(x + r, y + h - r)]
    p.shape(pts, fill)
    if r: p.line(pts, 2 * r, fill, True)

def hyper(n):
    """An H that leans forward, its crossbar cut free."""
    p = Pen(n).tile(); lean(p, 50, 58, 41, 140); lean(p, 143, 58, 41, 140); lean(p, 102, 113, 30, 30, r=3); return p.done()
def folder_on(p, y=0):
    p.bar(56, 72 + y, 62, 60, 12, GREY); p.bar(56, 90 + y, 144, 96, 14, GREY); p.bar(56, 104 + y, 144, 84, 14)
def files(n):
    p = Pen(n).tile(); folder_on(p); return p.done()
def folder(n):
    """What a folder looks like in Files, without a tile."""
    p = Pen(n); p.put(p.bar(14, 38, 108, 100, 20), (96, 96, 101)); p.put(p.bar(14, 64, 228, 150, 20), (96, 96, 101)); m = p.bar(14, 88, 228, 132, 20); p.put(m, p.fall((236, 236, 238), (168, 168, 173))); return p.done()
def view(n):
    """A picture: two hills and the sun."""
    p = Pen(n).tile(); p.bar(54, 66, 148, 124, 20); hole = (30, 30, 32)
    p.bar(68, 80, 120, 96, 9, hole); p.disc(156, 106, 12); p.shape([(68, 176), (68, 160), (104, 118), (134, 152), (150, 136), (188, 172), (188, 176)]); return p.done()
def tasks(n):
    """A heartbeat."""
    p = Pen(n).tile(); p.line([(50, 134), (88, 134), (110, 80), (142, 178), (162, 134), (206, 134)], 17); return p.done()
def notepad(n):
    """Lines of a text, the last one still being written."""
    p = Pen(n).tile(); [p.bar(60, y, w, 19) for y, w in ((70, 136), (105, 136), (140, 136))]; p.bar(60, 175, 74, 19, None, GREY); return p.done()
def clip(n):
    """The moment that was just there: back, and in the middle what is recorded."""
    p = Pen(n).tile(); m = p.mask(); d = ImageDraw.Draw(m); r, w = 66, max(17, 1.6 * 256 / n); d.arc([p.at(128 - r), p.at(130 - r), p.at(128 + r), p.at(130 + r)], -58, 236, fill=255, width=round(p.at(w))); p.put(m, WHITE)
    p.shape([(66, 52), (66, 104), (116, 84)]); p.disc(128, 130, 22); return p.done()
def term(n):
    """What waits for a command."""
    p = Pen(n).tile(); p.line([(68, 86), (112, 128), (68, 170)], 20); p.bar(126, 160, 66, 20, None, GREY); return p.done()
def board(n):
    """Pads, and one of them is pressed."""
    p = Pen(n).tile(); [p.bar(x, y, 62, 62, 15, f) for x, y, f in ((62, 62, WHITE), (132, 62, GREY), (62, 132, GREY), (132, 132, GREY))]; return p.done()
def web(n):
    """The world, as a ring with a way around it."""
    p = Pen(n).tile(); p.disc(128, 128, 72, WHITE, 16); m = p.mask(); d = ImageDraw.Draw(m); w = max(14, 1.4 * 256 / n)
    d.ellipse([p.at(98), p.at(56), p.at(158), p.at(200)], fill=255); d.ellipse([p.at(98 + w), p.at(56 + w * .6), p.at(158 - w), p.at(200 - w * .6)], fill=0); p.put(m, WHITE); p.bar(60, 128 - w / 2, 136, w, 0); return p.done()
def music(n):
    """Four bars of a song."""
    p = Pen(n).tile(); [p.bar(x, 128 - h / 2, 22, h, None, f) for x, h, f in ((56, 60, GREY), (97, 132, WHITE), (138, 88, WHITE), (179, 44, GREY))]; return p.done()
def cord(n):
    """Somebody speaks: a bubble, and a voice in it."""
    p = Pen(n).tile(); p.shape([(84, 160), (84, 212), (136, 170)]); p.bar(50, 58, 156, 118, 34); hole = (26, 26, 28); [p.bar(x, 117 - h / 2, 17, h, None, hole) for x, h in ((85, 30), (119, 58), (153, 30))]; return p.done()

ALL = dict(hyper=hyper, files=files, folder=folder, view=view, tasks=tasks, notepad=notepad, clip=clip, term=term, board=board, web=web, music=music, cord=cord)
def ico(path, draw):
    l = []
    for n in SIZES: b = io.BytesIO(); draw(n).save(b, 'PNG', optimize=True); l.append((n, b.getvalue()))
    at = 6 + 16 * len(l); head = struct.pack('<HHH', 0, 1, len(l)); data = b''
    for n, b in l: head += struct.pack('<BBBBHHII', n % 256, n % 256, 0, 0, 1, 32, len(b), at + len(data)); data += b
    open(path, 'wb').write(head + data)

if __name__ == '__main__':
    if len(sys.argv) > 1:
        o = Image.new('RGB', (1080, 780), (14, 14, 14)); o.paste((225, 225, 228), (0, 390, 1080, 780))
        for i, f in enumerate(ALL.values()):
            for y in (0, 390):
                x, t = 14 + i % 6 * 178, y + 14 + i // 6 * 190; a = f(112); o.paste(a, (x, t), a); k = x
                for s in (40, 32, 24, 16): a = f(s); o.paste(a, (k, t + 122), a); k += s + 8
        o.save(sys.argv[1])
    else:
        for k, f in ALL.items(): ico(f'assets/{k}.ico', f)
        hyper(256).save('assets/hyper.png', optimize=True)
