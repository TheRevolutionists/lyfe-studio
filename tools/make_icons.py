"""Draw the Lyfe Studio app icons from brand/brand.json.

Each app gets a rounded-square gradient tile with a white letter, in the soft style of the
Lyfe Sync icon. Output: brand/icons/<id>/<id>-<size>.png, <id>.ico, <id>.icns, <id>.svg.
The launcher uses the Lyfe Sync mark (brand/lyfe-studio-512.png).

Run: python -I tools/make_icons.py
"""

import json
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
BRAND = json.loads((ROOT / "brand" / "brand.json").read_text())
FONT = ROOT / "brand" / "fonts" / "Inter-Variable.ttf"
OUT = ROOT / "brand" / "icons"
SIZES = [16, 24, 32, 48, 64, 128, 256, 512, 1024]


def hex_rgb(h: str) -> tuple[int, int, int]:
    h = h.lstrip("#")
    return tuple(int(h[i : i + 2], 16) for i in (0, 2, 4))


def tile(size: int, c1: str, c2: str, glyph: str) -> Image.Image:
    s = 1024  # draw large, scale down
    a, b = hex_rgb(c1), hex_rgb(c2)
    grad = Image.new("RGBA", (s, s))
    px = grad.load()
    for y in range(s):
        for x in range(s):
            t = (x + y) / (2 * (s - 1))
            px[x, y] = tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3)) + (255,)

    inset, radius = 100, 190
    mask = Image.new("L", (s, s), 0)
    ImageDraw.Draw(mask).rounded_rectangle((inset, inset, s - inset, s - inset), radius, fill=255)

    shadow = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle((inset, inset + 18, s - inset, s - inset + 18), radius, fill=(40, 20, 90, 90))
    shadow = shadow.filter(ImageFilter.GaussianBlur(28))

    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    img.alpha_composite(shadow)
    img.paste(grad, (0, 0), mask)

    # soft top highlight: white fading out down the top half of the tile
    fade = Image.new("L", (1, s))
    for y in range(s):
        fade.putpixel((0, y), max(0, round(70 * (1 - (y - inset) / (s * 0.55)))) if y >= inset else 0)
    fade = fade.resize((s, s))
    white = Image.new("RGBA", (s, s), (255, 255, 255, 255))
    img.paste(white, (0, 0), Image.composite(fade, Image.new("L", (s, s), 0), mask))

    font = ImageFont.truetype(str(FONT), 520 if len(glyph) == 1 else 400)
    axes = font.get_variation_axes()
    font.set_variation_by_axes([800 if a["name"] == b"Weight" else a["maximum"] for a in axes])
    d = ImageDraw.Draw(img)
    box = d.textbbox((0, 0), glyph, font=font)
    w, h = box[2] - box[0], box[3] - box[1]
    d.text(((s - w) / 2 - box[0], (s - h) / 2 - box[1]), glyph, font=font, fill=(255, 255, 255, 255))
    return img.resize((size, size), Image.LANCZOS)


def svg(c1: str, c2: str, glyph: str) -> str:
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
  <defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="{c1}"/><stop offset="1" stop-color="{c2}"/></linearGradient></defs>
  <rect x="100" y="100" width="824" height="824" rx="190" fill="url(#g)"/>
  <text x="512" y="512" dy="0.36em" text-anchor="middle" font-family="Inter, Segoe UI, sans-serif"
        font-weight="800" font-size="520" fill="#fff">{glyph}</text>
</svg>
"""


def write_set(dest: Path, stem: str, big: Image.Image, svg_text: str | None) -> None:
    dest.mkdir(parents=True, exist_ok=True)
    for n in SIZES:
        big.resize((n, n), Image.LANCZOS).save(dest / f"{stem}-{n}.png")
    big.save(dest / f"{stem}.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
    big.resize((1024, 1024), Image.LANCZOS).save(dest / f"{stem}.icns")
    if svg_text:
        (dest / f"{stem}.svg").write_text(svg_text)


def main() -> None:
    for app in BRAND["apps"]:
        if "glyph" not in app:
            continue
        c1, c2 = app["colors"]
        big = tile(1024, c1, c2, app["glyph"])
        write_set(OUT / app["id"], app["id"], big, svg(c1, c2, app["glyph"]))
        print("icons:", app["id"])
    mark = Image.open(ROOT / "brand" / "lyfe-studio-512.png").convert("RGBA").resize((1024, 1024), Image.LANCZOS)
    write_set(OUT / "lyfe-studio", "lyfe-studio", mark, None)
    print("icons: lyfe-studio")


if __name__ == "__main__":
    main()
