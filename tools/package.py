"""Build dist/Lyfe Studio/: the launcher and packages/ (one zip per app), for tools/release.py.

Each app's package is packages/<id>-windows-x64.zip holding <upstream>.exe, the licence and
notice files its upstream Windows installer ships, and version.txt. The launcher installs from
that folder when it sits next to it (offline), or from GitHub releases when it doesn't.

Run after building:  python tools/package.py
To refresh one app and the launcher:  python tools/package.py --only lyfe-music
"""

import argparse
import json
import re
import shutil
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BRAND = json.loads((ROOT / "brand" / "brand.json").read_text())
RELEASE = ROOT / "target" / "release"
DIST = ROOT / "dist"
OUT = DIST / "Lyfe Studio"


def app_version(app_root: Path) -> str:
    cargo = tomllib.loads((app_root / "Cargo.toml").read_text(encoding="utf-8"))
    return cargo.get("workspace", {}).get("package", {}).get("version", "0.0.0")


# Files the upstream packaging scripts copy under another name: {installed name: source in the repo}.
RENAMED = {"LICENSE-en_US-dictionary.txt": "assets/dictionaries/en_US/README_en_US.txt"}


def extra_files(app_root: Path, upstream: str) -> list[tuple[Path, str]]:
    """The non-exe files the upstream .wxs installs from $(var.BinDir)."""
    names = set()
    for wxs in (app_root / "packaging" / "windows").glob("*.wxs"):
        names |= set(re.findall(r"\$\(var\.BinDir\)\\([^\"]+)\"", wxs.read_text(encoding="utf-8")))
    names = {n for n in names if not n.lower().endswith(".exe")} | {"NOTICE"}
    if upstream != app_root.name:
        names.update({"LICENSE-MIT", "LICENSE-APACHE"})
    found = []
    for n in sorted(names):
        if n in RENAMED and (app_root / RENAMED[n]).exists():
            found.append((app_root / RENAMED[n], n))
            continue
        hit = app_root / n if (app_root / n).exists() else next((p for p in app_root.rglob(n) if "target" not in p.parts), None)
        if hit:
            found.append((hit, n))
        else:
            print(f"  warning: {upstream}: {n} not found")
    return found


def main(only: str | None = None) -> None:
    if only is None and OUT.exists():
        shutil.rmtree(OUT)
    (OUT / "packages").mkdir(parents=True, exist_ok=True)

    launcher = ROOT / "launcher" / "target" / "release" / "lyfe-studio.exe"
    shutil.copyfile(launcher, OUT / "Lyfe Studio.exe")
    print("launcher: Lyfe Studio.exe")

    for app in BRAND["apps"]:
        if app.get("web"):
            continue
        if only is not None and app["id"] != only:
            continue
        app_root = ROOT / "apps" / app["id"]
        exe = RELEASE / f"{app['exe']}.exe"
        if not exe.exists():
            if only is not None:
                raise SystemExit(f"{app['name']}: build {exe.name} first")
            print(f"{app['name']}: not built yet ({exe.name} missing), skipped")
            continue
        version = app_version(app_root)
        dest = OUT / "packages" / f"{app['id']}-windows-x64.zip"
        with zipfile.ZipFile(dest, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
            z.write(exe, exe.name)
            for src, name in extra_files(app_root, app["upstream"]):
                z.write(src, name)
            # Recorded instruments (Lyfe Music): already Ogg-compressed, so stored as they are.
            sounds = app_root / "assets" / "sounds"
            if sounds.is_dir():
                for f in sorted(sounds.rglob("*")):
                    if f.is_file():
                        z.write(f, "sounds/" + f.relative_to(sounds).as_posix(), zipfile.ZIP_STORED if f.suffix == ".ogg" else zipfile.ZIP_DEFLATED)
            z.writestr("version.txt", version)
        print(f"{app['name']}: {dest.name} ({dest.stat().st_size // (1 << 20)} MB, version {version})")



if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=[app["id"] for app in BRAND["apps"] if not app.get("web")])
    main(parser.parse_args().only)
