"""Draws the app and tray icons: the same mark as src/components/icons/AppMark.tsx.

    python scripts/make-icons.py      (needs Pillow; run from the repository)

Writes every file in src-tauri/icons and the PNG files in src-tauri/resources.
"""

from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

TAURI = Path(__file__).resolve().parent.parent / "src-tauri"
ICONS, TRAY = TAURI / "icons", TAURI / "resources"
SCALE = 32  # drawing units are the mark's 64 x 64; shrunk afterwards

PETROL, BRIGHT = "#14615c", "#1a7a73"
MARIGOLD, IVORY, INK, WARN = "#f2b53c", "#eaf3f0", "#10201f", "#e5484d"


def mask(draw_shapes):
    image = Image.new("L", (64 * SCALE, 64 * SCALE))
    draw_shapes(ImageDraw.Draw(image))
    return image


def line(draw, x1, y1, x2, y2, width, fill=255):
    """A line with round ends, along one axis."""
    r = width / 2
    box = (x1 - r, y1 - r, x2 + r, y2 + r)
    draw.rounded_rectangle([v * SCALE for v in box], r * SCALE, fill=fill)


def disc(draw, x, y, r, fill=255):
    draw.ellipse([v * SCALE for v in (x - r, y - r, x + r, y + r)], fill=fill)


def tile(draw):
    draw.rounded_rectangle([v * SCALE for v in (3, 3, 61, 61)], 11 * SCALE, fill=255)


def lines(draw):
    line(draw, 36, 23, 50, 23, 5)
    line(draw, 14, 38, 50, 38, 5)
    line(draw, 14, 49, 37, 49, 5)


def lamp(draw):
    disc(draw, 20, 23, 8.5)


def big_mark(draw):
    """The mark without its tile, drawn to the edges for the tray's 16 pixels."""
    disc(draw, 17, 17, 12)
    line(draw, 41, 17, 57, 17, 7.5)
    line(draw, 8, 38, 57, 38, 7.5)
    line(draw, 8, 54, 39, 54, 7.5)


def levels(draw):
    for x, half in ((16, 5), (26.7, 14), (37.3, 9), (48, 17)):
        line(draw, x, 32 - half, x, 32 + half, 6)


def badge(draw):
    disc(draw, 47, 47, 16)


def badge_gap(draw):
    disc(draw, 47, 47, 20)


def bang(draw):
    line(draw, 47, 38.5, 47, 47.5, 5)
    disc(draw, 47, 55.5, 2.9)


def paint(*layers):
    """Colored masks on a clear ground, first one at the back."""
    image = Image.new("RGBA", (64 * SCALE, 64 * SCALE), (0, 0, 0, 0))
    for color, shape in layers:
        image.paste(Image.new("RGBA", image.size, color), (0, 0), shape)
    return image


def without(shape, *holes):
    for hole in holes:
        shape = ImageChops.subtract(shape, hole)
    return shape


def resized(image, size):
    return image.resize((size, size), Image.Resampling.LANCZOS)


def main():
    app = paint((PETROL, mask(tile)), (MARIGOLD, mask(lamp)), (IVORY, mask(lines)))
    sizes = {"32x32": 32, "64x64": 64, "128x128": 128, "128x128@2x": 256}
    sizes |= {f"Square{n}x{n}Logo": n for n in (30, 44, 71, 89, 107, 142, 150, 284, 310)}
    sizes |= {"StoreLogo": 50, "icon": 512, "logo": 1024}
    for name, size in sizes.items():
        resized(app, size).save(ICONS / f"{name}.png", optimize=True)
    ico = [16, 24, 32, 48, 64, 256]
    resized(app, 256).save(
        ICONS / "icon.ico",
        sizes=[(n, n) for n in ico],
        append_images=[resized(app, n) for n in ico[:-1]],
    )
    resized(app, 1024).save(ICONS / "icon.icns")

    full, glyph, bars = mask(tile), mask(big_mark), mask(levels)
    small = mask(lambda d: (lamp(d), lines(d)))
    mark, sign = mask(badge), mask(bang)
    tray = {
        "handy": app,
        "handy_warning": paint(
            (PETROL, without(full, mask(badge_gap))),
            (MARIGOLD, without(mask(lamp), mask(badge_gap))),
            (IVORY, without(mask(lines), mask(badge_gap))),
            (WARN, mark),
            ("#ffffff", sign),
        ),
        "recording": paint((MARIGOLD, full), (INK, small)),
        "transcribing": paint((BRIGHT, full), (IVORY, bars)),
    }
    for suffix, color in (("", "#ffffff"), ("_dark", "#000000")):
        tray[f"tray_idle{suffix}"] = paint((color, glyph))
        tray[f"tray_idle_warning{suffix}"] = paint(
            (color, without(glyph, mask(badge_gap))), (color, without(mark, sign))
        )
        tray[f"tray_recording{suffix}"] = paint((color, without(full, small)))
        tray[f"tray_transcribing{suffix}"] = paint((color, without(full, bars)))
    for name, image in tray.items():
        resized(image, 64).save(TRAY / f"{name}.png", optimize=True)


if __name__ == "__main__":
    main()
