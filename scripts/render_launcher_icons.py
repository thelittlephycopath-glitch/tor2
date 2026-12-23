#!/usr/bin/env python3
"""Renders the gtor legacy launcher icons (one onion mark) as anti-aliased PNGs.

The adaptive icon (API 26+) is a vector drawable; this script only produces the
pre-26 raster fallbacks. Pure stdlib (zlib/struct), no image libraries needed.
"""
import math
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DENSITIES = {
    "mdpi": 48,
    "hdpi": 72,
    "xhdpi": 96,
    "xxhdpi": 144,
    "xxxhdpi": 192,
}
SS = 4  # supersampling factor


def rgb(hex_color):
    hex_color = hex_color.lstrip("#")
    return tuple(int(hex_color[i:i + 2], 16) for i in (0, 2, 4))


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


BG = rgb("120C1F")
BULB = rgb("1E1330")
RING_OUT = rgb("8B35FF")
RING_IN = rgb("C79BFF")
LEAF = rgb("B47CFF")


def sample(u, v):
    """Color at normalized point (u, v), topmost shape wins."""
    color = BG
    # Circular background plate, inset so the icon never touches its square bounds.
    if (u - 0.5) ** 2 + (v - 0.5) ** 2 > 0.46 ** 2:
        return (0, 0, 0, 0)
    color = BG
    # Onion bulb.
    cx, cy, rx, ry = 0.5, 0.55, 0.30, 0.37
    d = ((u - cx) / rx) ** 2 + ((v - cy) / ry) ** 2
    if d <= 1.0:
        color = BULB
        # Nested rings as normalized ellipse bands.
        for index, (scale, width) in enumerate(((0.86, 0.075), (0.60, 0.07), (0.34, 0.065))):
            inner = scale - width
            if inner <= d**0.5 <= scale:
                color = lerp(RING_OUT, RING_IN, index / 2)
    # Leaf/stem above the bulb.
    lx, ly, lrx, lry = 0.5, 0.20, 0.05, 0.09
    if ((u - lx) / lrx) ** 2 + ((v - ly) / lry) ** 2 <= 1.0:
        color = LEAF
    return (color[0], color[1], color[2], 255)


def render(size):
    pixels = []
    for y in range(size):
        row = bytearray()
        for x in range(size):
            acc = [0, 0, 0, 0]
            for sy in range(SS):
                for sx in range(SS):
                    u = (x + (sx + 0.5) / SS) / size
                    v = (y + (sy + 0.5) / SS) / size
                    r, g, b, a = sample(u, v)
                    acc[0] += r
                    acc[1] += g
                    acc[2] += b
                    acc[3] += a
            n = SS * SS
            row.extend((acc[0] // n, acc[1] // n, acc[2] // n, acc[3] // n))
        pixels.append(bytes(row))
    return b"".join(b"\x00" + row for row in pixels)


def write_png(path, size):
    raw = render(size)
    def chunk(kind, data):
        return (
            struct.pack(">I", len(data))
            + kind
            + data
            + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
        )
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )
    path.write_bytes(png)


def main():
    for density, size in DENSITIES.items():
        out_dir = ROOT / "app/src/main/res" / f"mipmap-{density}"
        out_dir.mkdir(parents=True, exist_ok=True)
        path = out_dir / "ic_launcher.png"
        write_png(path, size)
        print(f"wrote {path} ({size}x{size})")


if __name__ == "__main__":
    main()
