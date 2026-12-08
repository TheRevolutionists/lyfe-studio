"""Make the Lyfe Studio apps from the upstream Craft apps.

upstream/<app>   clean clones of the open-source apps (never edited, `git pull` to update)
apps/<id>        the rebranded copy this script writes (rebuilt from scratch on every run)

What it changes, so re-running after an upstream update gives the same result:
  * display names (WordCraft -> Lyfe Write, ArtCraft -> Lyfe Studio, ...) in code and packaging,
    but not in LICENSE / NOTICE / ATTRIBUTION files or copyright lines ("ArtCraft Team" stays,
    because the licence requires their copyright notices to be kept);
  * bundle ids (ai.storyteller.wordcraft -> com.lyfesync.lyfe-write), including file names;
  * links to getartcraft.com and ArtCraft's Discord -> the Lyfe Sync website;
  * Windows installer GUIDs, so Lyfe Studio apps never upgrade or replace a real Craft install;
  * every app icon -> the Lyfe Studio icon (brand/icons, from tools/make_icons.py);
  * removes the upstream trademark files their licences say forks must remove;
  * then applies the hand-written patches in patches/<id>/*.py (code-level changes).

Run: python tools/rebrand.py [app-id ...]
"""

import importlib.util
import json
import re
import shutil
import sys
import uuid
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
BRAND = json.loads((ROOT / "brand" / "brand.json").read_text())
SUITE = BRAND["suite"]
APPS = [app for app in BRAND["apps"] if app["upstream"] != app["id"]]

TEXT_EXT = {
    ".rs", ".toml", ".wxs", ".wxl", ".wxi", ".ps1", ".json", ".md", ".desktop", ".plist", ".xml",
    ".rc", ".sh", ".py", ".html", ".tsv", ".ftl", ".yml", ".yaml", ".txt", ".in", ".css", ".js",
    ".appdata", ".metainfo", ".manifest", ".iss", ".nsi",
}
# Files whose text must stay as upstream wrote it (licences, notices, credits).
KEEP_NAMES = re.compile(r"^(LICEN[CS]ES?|NOTICE|ATTRIBUTION|COPYING|CLA|AUTHORS)(-[A-Za-z0-9-]+)?(\.(md|txt|toml))?$")
# Lines that carry a copyright or licence notice are kept word for word.
KEEP_LINE = re.compile(r"copyright|SPDX-|\u00a9\s|\(c\) 20", re.I)
KEEP_DIRS = {".git", "target", "contributors", "licenses", ".github", "node_modules"}
SKIP_FILES = {"Cargo.lock"}
TRADEMARK_DIRS = ["docs/brand", "assets/trademarks"]
GUID = re.compile(r"\b[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}\b")


def replacements() -> list[tuple[re.Pattern, str]]:
    site = SUITE["website"]
    rules: list[tuple[str, str]] = [
        # Links first, before the names inside them change.
        (r"https?://(www\.)?getartcraft\.com[^\s\"'<>)\]]*", site),
        (r"https?://discord\.gg/artcraft\b", site),
        # The same site written as text ("getartcraft.com/apps/gridcraft").
        (r"\b(www\.)?getartcraft\.com(/[\w/-]*)?", site.split("://", 1)[-1]),
    ]
    for a in APPS:
        rules.append((re.escape(a["upstream_bundle"]) + r"(?![\w-])", SUITE["bundle_prefix"] + a["id"]))
        rules.append((r"\b" + re.escape(a["upstream_name"]) + r"\b", a["name"]))
    rules += [
        (r"\bthe Craft App Suite\b", SUITE["name"]),
        (r"\bCraft App Suite\b", SUITE["name"]),
        # "ArtCraft" as a product name, but not the copyright holder "ArtCraft Team".
        (r"\bArtCraft\b(?! Team)", SUITE["name"]),
        # ArtCraft's Discord links now open our website, so their labels say so.
        (r"Join the Lyfe Studio Discord \(discord\.gg/artcraft\)", "Visit lyfesynch.com"),
        (r"Join the Lyfe Studio Discord", "Visit the Lyfe Sync website"),
        (r"Join the Lyfe Studio community on Discord", "Visit the Lyfe Sync website"),
        (r"Join (our|us on) Discord", "Visit Lyfe Sync"),
        (r"Discord community", "Lyfe Sync website"),
        (r"follow development on Discord", "follow updates at lyfesynch.com"),
        (r"discord\.gg/artcraft", "lyfesynch.com"),
        (r'"Discord"', '"Website"'),
    ]
    return [(re.compile(p), r) for p, r in rules]


RULES = replacements()


def rename_path_part(name: str) -> str:
    # Same rule as the text replacement: only the bundle id on its own, so a file the code names
    # "ai.storyteller.soundcraft-nightly.png" keeps that name and the code still finds it.
    for a in APPS:
        name = re.sub(re.escape(a["upstream_bundle"]) + r"(?![\w-])", SUITE["bundle_prefix"] + a["id"], name)
    return name


def copy_tree(src: Path, dst: Path) -> None:
    # apps/<id>/.git is the app's own GitHub repo (TheRevolutionists/<id>): keep it across rebuilds,
    # so each rebrand shows up there as an ordinary commit.
    git, kept = dst / ".git", dst.parent / f".{dst.name}.git"
    if git.exists():
        git.rename(kept)
    if dst.exists():
        shutil.rmtree(dst)
    try:
        _copy(src, dst)
    finally:
        if kept.exists():
            dst.mkdir(parents=True, exist_ok=True)
            kept.rename(git)


def _copy(src: Path, dst: Path) -> None:

    def ignore(d, names):
        return [n for n in names if n in KEEP_DIRS - {"contributors", "licenses"}]

    shutil.copytree(src, dst, ignore=ignore)


def rename_paths(root: Path) -> int:
    n = 0
    for p in sorted(root.rglob("*"), key=lambda p: len(p.parts), reverse=True):
        new = rename_path_part(p.name)
        if new != p.name:
            p.rename(p.with_name(new))
            n += 1
    return n


def wanted(p: Path, root: Path) -> bool:
    rel = p.relative_to(root)
    if any(part in KEEP_DIRS for part in rel.parts):
        return False
    if p.name in SKIP_FILES or KEEP_NAMES.match(p.name):
        return False
    return p.suffix.lower() in TEXT_EXT or p.name in {"Makefile", "Dockerfile"}


def rewrite_text(root: Path, app_id: str) -> int:
    changed = 0
    for p in root.rglob("*"):
        if not p.is_file() or not wanted(p, root):
            continue
        try:
            text = p.read_text(encoding="utf-8")
        except (UnicodeDecodeError, PermissionError):
            continue
        lines = text.splitlines(keepends=True)
        for i, line in enumerate(lines):
            if KEEP_LINE.search(line):
                continue
            for pat, rep in RULES:
                line = pat.sub(rep, line)
            lines[i] = line
        new = "".join(lines)
        if p.suffix.lower() in {".wxs", ".wxi"}:
            # Fresh, stable GUIDs: same input -> same GUID, but never upstream's.
            new = GUID.sub(lambda m: str(uuid.uuid5(uuid.NAMESPACE_URL, f"lyfe-studio/{app_id}/{m.group(0).lower()}")).upper(), new)
        if new != text:
            p.write_text(new, encoding="utf-8", newline="")
            changed += 1
    return changed


def replace_icons(root: Path, app_id: str) -> int:
    src = ROOT / "brand" / "icons" / app_id
    big = Image.open(src / f"{app_id}-1024.png").convert("RGBA")
    n = 0
    icon_dir = root / "assets" / "app-icon"
    for p in icon_dir.rglob("*"):
        if not p.is_file():
            continue
        ext = p.suffix.lower()
        if ext == ".png":
            with Image.open(p) as old:
                size = old.size
            big.resize(size, Image.LANCZOS).save(p)
        elif ext == ".ico":
            shutil.copyfile(src / f"{app_id}.ico", p)
        elif ext == ".icns":
            shutil.copyfile(src / f"{app_id}.icns", p)
        elif ext == ".svg":
            shutil.copyfile(src / f"{app_id}.svg", p)
        elif ext == ".attribution":
            p.unlink()
            continue
        else:
            continue
        n += 1
    return n


def remove_trademarks(root: Path) -> list[str]:
    """Delete the upstream logo folders. Where the code embeds an ArtCraft logo or mark from
    docs/brand/, put a Lyfe Studio picture of the same kind and size at that path instead, so
    the About screen shows our brand and the build still finds the file."""
    referenced = set()
    for rs in root.rglob("*.rs"):
        if "target" in rs.parts:
            continue
        referenced |= set(re.findall(r"docs/brand/([A-Za-z0-9._-]+)", rs.read_text(encoding="utf-8", errors="ignore")))
    sizes = {}
    for name in referenced:
        p = root / "docs" / "brand" / name
        if p.suffix == ".png" and p.exists():
            with Image.open(p) as im:
                sizes[name] = im.size
    gone = []
    for d in TRADEMARK_DIRS:
        p = root / d
        if p.exists():
            shutil.rmtree(p)
            gone.append(d)
    for name in sorted(referenced):
        out = root / "docs" / "brand" / name
        out.parent.mkdir(parents=True, exist_ok=True)
        white = "white" in name
        kind = "logo" if "logo" in name else "mark"
        img = brand_picture(kind, white)
        if out.suffix == ".png":
            w, h = sizes.get(name, img.size)
            img = fit(img, w, h)
            img.save(out)
        elif out.suffix == ".svg":
            out.write_text(png_in_svg(img), encoding="utf-8")
    return gone


def brand_picture(kind: str, white: bool) -> Image.Image:
    """The Lyfe mark alone, or the mark with "Lyfe Studio" beside it (a wordmark)."""
    from PIL import ImageDraw, ImageFont

    mark = Image.open(ROOT / "brand" / "lyfe-studio-512.png").convert("RGBA")
    mark = mark.crop(mark.getbbox())
    mark = mark.resize((256, round(256 * mark.height / mark.width)), Image.LANCZOS)
    if kind == "mark":
        return mark
    font = ImageFont.truetype(str(ROOT / "brand" / "fonts" / "Inter-Variable.ttf"), 150)
    font.set_variation_by_axes([a["maximum"] if a["name"] == b"Optical size" else 700 for a in font.get_variation_axes()])
    text = SUITE["name"]
    box = ImageDraw.Draw(Image.new("RGBA", (1, 1))).textbbox((0, 0), text, font=font)
    tw, th = box[2] - box[0], box[3] - box[1]
    gap = 50
    img = Image.new("RGBA", (mark.width + gap + tw + 10, max(mark.height, th) + 10), (0, 0, 0, 0))
    img.alpha_composite(mark, (0, (img.height - mark.height) // 2))
    ImageDraw.Draw(img).text((mark.width + gap - box[0], (img.height - th) // 2 - box[1]), text, font=font,
                             fill=(255, 255, 255, 255) if white else (22, 20, 34, 255))
    return img


def fit(img: Image.Image, w: int, h: int) -> Image.Image:
    scale = min(w / img.width, h / img.height)
    small = img.resize((max(1, round(img.width * scale)), max(1, round(img.height * scale))), Image.LANCZOS)
    canvas = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    canvas.alpha_composite(small, ((w - small.width) // 2, (h - small.height) // 2))
    return canvas


def png_in_svg(img: Image.Image) -> str:
    import base64
    import io

    buf = io.BytesIO()
    img.save(buf, "PNG")
    data = base64.b64encode(buf.getvalue()).decode()
    return (f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
            f'viewBox="0 0 {img.width} {img.height}" role="img" aria-label="{SUITE["name"]}">'
            f'<image width="{img.width}" height="{img.height}" xlink:href="data:image/png;base64,{data}"/></svg>\n')


def prepend_notice(root: Path, app: dict) -> None:
    notice = root / "NOTICE"
    original = notice.read_text(encoding="utf-8") if notice.exists() else ""
    header = (
        f"{app['name']}, part of {SUITE['name']} by {SUITE['publisher']}\n"
        f"Modified by {SUITE['publisher']} in 2026. Based on {app['upstream_name']}, used under the MIT License\n"
        f"or the Apache License, Version 2.0 (LICENSE-MIT, LICENSE-APACHE). {SUITE['name']} is not made by,\n"
        f"affiliated with or endorsed by the authors of {app['upstream_name']}. The upstream notice follows unchanged.\n"
        "\n" + "-" * 78 + "\n\n"
    )
    notice.write_text(header + original, encoding="utf-8", newline="")


def run_patches(root: Path, app: dict) -> list[str]:
    done = []
    files = [f for d in ("common", app["id"]) for f in sorted((ROOT / "patches" / d).glob("*.py"))]
    for f in files:
        spec = importlib.util.spec_from_file_location(f.stem, f)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        mod.apply(root, app, SUITE)
        done.append(f.name)
    return done


def main(ids: list[str]) -> None:
    for app in APPS:
        if ids and app["id"] not in ids:
            continue
        src = ROOT / "upstream" / app["upstream"]
        dst = ROOT / "apps" / app["id"]
        # apps/<id> is now the app's own code (edited by hand, pushed to TheRevolutionists/<id>).
        # Rebuilding it from upstream would throw those edits away, so that takes --force.
        if (dst / ".git").exists() and not FORCE:
            print(f"{app['name']:<11} skipped: apps/{app['id']} is the app's own code now (use --force to rebuild it from upstream)")
            continue
        copy_tree(src, dst)
        gone = remove_trademarks(dst)
        renamed = rename_paths(dst)
        icons = replace_icons(dst, app["id"])
        texts = rewrite_text(dst, app["id"])
        prepend_notice(dst, app)
        patches = run_patches(dst, app)
        print(f"{app['name']:<11} files rewritten {texts}, renamed {renamed}, icons {icons}, "
              f"trademarks removed {gone or '-'}, patches {patches or '-'}")


FORCE = "--force" in sys.argv

if __name__ == "__main__":
    main([a for a in sys.argv[1:] if a != "--force"])
