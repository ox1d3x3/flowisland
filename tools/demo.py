"""Puts the pictures from `FlowIsland.exe --film DIR` together as an animation: python demo.py DIR out.webp

Needs numpy and Pillow."""
import multiprocessing
import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

W, H = 1000, 620
IW = 700  # How wide the picture of the island is.
folder = pathlib.Path(sys.argv[1])
lines = [list(map(float, s.split())) for s in (folder / "list.txt").read_text().splitlines()]


def wallpaper():
    y, x = np.mgrid[0:H, 0:W]
    t = np.clip(0.62 * x / W + 0.5 * y / H, 0, 1)[..., None]
    a, b, c = (np.array(v, float) for v in [(38, 72, 138), (96, 74, 158), (214, 128, 124)])
    return Image.fromarray(np.where(t < 0.55, a + (b - a) * t / 0.55, b + (c - b) * (t - 0.55) / 0.45).astype(np.uint8))


def mask(size, box, r, k=1):
    m = Image.new("L", (size[0] * k, size[1] * k))
    ImageDraw.Draw(m).rounded_rectangle([v * k for v in box], r * k, fill=255)
    return m.resize(size, Image.LANCZOS) if k > 1 else m


def pointer(k=4):
    p = [(0, 0), (0, 17), (4, 13.4), (6.8, 19.6), (9.6, 18.4), (6.8, 12.4), (12.2, 12.2)]
    i = Image.new("RGBA", (18 * k, 24 * k))
    d = ImageDraw.Draw(i)
    q = [((x + 2) * k, (y + 2) * k) for x, y in p]
    d.polygon(q, fill=(20, 20, 24, 255))
    d.line(q + q[:2], fill=(255, 255, 255, 255), width=int(1.5 * k), joint="curve")
    return i.resize((18, 24), Image.LANCZOS)


WALL, HAND = wallpaper(), pointer()


def picture(n):
    x, y, w, h, r, px, py, press, window = lines[n]
    out = WALL.copy()
    if window >= 0:
        raw = np.frombuffer((folder / f"w{n:04}").read_bytes(), np.uint8).reshape(976, 1408, 4)
        size = (704, 488)
        win = Image.fromarray(raw[..., 2::-1]).resize(size, Image.LANCZOS)
        at = (148, 90 + round((1 - window) * 26))
        shade = Image.new("L", (W, H))
        shade.paste(int(110 * window), (at[0] - 2, at[1] + 10, at[0] + size[0] + 2, at[1] + size[1] + 16))
        out.paste((10, 10, 20), (0, 0), shade.filter(ImageFilter.GaussianBlur(16)))
        m = mask(size, (0, 0, size[0] - 1, size[1] - 1), 11, 2).point(lambda v: int(v * window))
        out.paste(win, at, m)
    raw = np.frombuffer((folder / f"i{n:04}").read_bytes(), np.uint8).reshape(-1, 2 * IW, 4).astype(float)
    # Wine doesn't clip drawing to the island's shape, so it is done here.
    m = np.array(mask((2 * IW, raw.shape[0]), (2 * x - 1, 2 * y - 1, 2 * (x + w) + 1, 2 * (y + h) + 1), 2 * r + 1)) / 255.0
    raw *= m[..., None]
    rows = raw.shape[0] // 2 * 2
    small = raw[:rows].reshape(rows // 2, 2, IW, 2, 4).mean((1, 3))
    a = np.array(out).astype(float)
    left = (W - IW) // 2
    spot = a[: rows // 2, left : left + IW][: H]
    small = small[: spot.shape[0]]
    spot[:] = spot * (1 - small[..., 3:] / 255) + small[..., 2::-1]
    out = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))
    if press:
        ring = Image.new("L", (W * 2, H * 2))
        ImageDraw.Draw(ring).ellipse([2 * px - 26, 2 * py - 26, 2 * px + 26, 2 * py + 26], fill=80)
        out.paste((255, 255, 255), (0, 0), ring.resize((W, H), Image.LANCZOS))
    out.paste(HAND, (round(px) - 2, round(py) - 2), HAND)
    out.save(folder / f"f{n:04}.png", compress_level=1)


if __name__ == "__main__":
    with multiprocessing.Pool() as p:
        p.map(picture, range(len(lines)), 8)
    # Pillow's encoder: the one in ffmpeg leaves ghosts of earlier pictures.
    first, *rest = [Image.open(folder / f"f{n:04}.png").convert("RGB") for n in range(len(lines))]
    first.save(sys.argv[2], save_all=True, append_images=rest, duration=30, loop=0, quality=90, method=2, kmin=7, kmax=12)
