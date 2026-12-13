"""Draws the app icon (limit ring + Claude symbol) and writes assets/*.png and *.ico.

python tools/make_icon.py  -> assets/icon.ico (dark tile), assets/icon-transparent.ico
"""
import math, re, sys
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets"
S = 1024  # drawing size; downscaled for each icon size

# Claude symbol (Wikimedia Commons, CC0), same path as the header in ui/app.slint, viewBox 0..100
SYMBOL = re.search(r'Claude symbol.*?commands: "([^"]+)"', (ROOT / "ui/app.slint").read_text(encoding="utf-8"), re.S).group(1)


def path_points(d):
    """Polygon for an SVG path made of m/l/h/v/c (+ upper case) and Z."""
    toks = re.findall(r"[A-Za-z]|-?(?:\d*\.\d+|\d+\.?)", d)
    pts, x, y, cmd, i = [], 0.0, 0.0, None, 0
    num = lambda: float(toks[i])
    while i < len(toks):
        if re.match(r"[A-Za-z]", toks[i]):
            cmd = toks[i]; i += 1
            if cmd in "Zz":
                continue
        rel = cmd.islower()
        c = cmd.lower()
        if c in "ml":
            nx, ny = float(toks[i]), float(toks[i + 1]); i += 2
            x, y = (x + nx, y + ny) if rel else (nx, ny)
            pts.append((x, y))
            if c == "m":
                cmd = "l" if rel else "L"
        elif c == "h":
            v = float(toks[i]); i += 1
            x = x + v if rel else v; pts.append((x, y))
        elif c == "v":
            v = float(toks[i]); i += 1
            y = y + v if rel else v; pts.append((x, y))
        elif c == "c":
            a = [float(t) for t in toks[i:i + 6]]; i += 6
            if rel:
                a = [a[k] + (x if k % 2 == 0 else y) for k in range(6)]
            p0 = (x, y)
            for s in range(1, 9):
                t = s / 8
                bx = (1-t)**3*p0[0] + 3*(1-t)**2*t*a[0] + 3*(1-t)*t*t*a[2] + t**3*a[4]
                by = (1-t)**3*p0[1] + 3*(1-t)**2*t*a[1] + 3*(1-t)*t*t*a[3] + t**3*a[5]
                pts.append((bx, by))
            x, y = a[4], a[5]
        else:
            sys.exit(f"unsupported path command {cmd}")
    return pts


def hexa(h):
    h = h.lstrip("#")
    return tuple(int(h[k:k + 2], 16) for k in range(0, len(h), 2)) + ((255,) if len(h) == 6 else ())


def ring(draw, cx, cy, r, w, color, frac=1.0):
    box = (cx - r, cy - r, cx + r, cy + r)
    if frac >= 1:
        draw.ellipse(box, outline=color, width=w)
        return
    start, end = -90, -90 + 360 * frac
    draw.arc(box, start, end, fill=color, width=w)
    for ang in (start, end):  # round caps
        a = math.radians(ang)
        px, py = cx + (r - w / 2) * math.cos(a), cy + (r - w / 2) * math.sin(a)
        draw.ellipse((px - w / 2, py - w / 2, px + w / 2, py + w / 2), fill=color)


def draw_icon(transparent):
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    k = S / 256
    if transparent:
        cx = cy = S / 2
        r, w = 116 * k, 26 * k          # ring fills the canvas, no tile
        track = hexa("#8a8a96") [:3] + (110,)
        sym, sym_off = 1.02 * k, 77 * k
    else:
        d.rounded_rectangle((8 * k, 8 * k, 248 * k, 248 * k), radius=56 * k, fill=hexa("#1b1b1f"))
        cx = cy = S / 2
        r, w = (84 + 11) * k, 22 * k     # outer radius = centre radius + half stroke
        track = hexa("#34343a")          # #ffffff1c over the tile, pre-blended (PIL draws don't blend)
        sym, sym_off = 0.8 * k, 88 * k
    ring(d, cx, cy, r, int(w), track)
    ring(d, cx, cy, r, int(w), hexa("#e8916f"), 0.70)
    pts = [(sym_off + px * sym, sym_off + py * sym) for px, py in path_points(SYMBOL)]
    d.polygon(pts, fill=hexa("#d97757"))
    return img


OUT.mkdir(exist_ok=True)
sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
for name, transparent in (("icon", False), ("icon-transparent", True)):
    big = draw_icon(transparent)
    big.resize((256, 256), Image.LANCZOS).save(OUT / f"{name}.png")
    big.save(OUT / f"{name}.ico", sizes=[(s, s) for s in sizes])
    print("wrote", OUT / f"{name}.ico")
