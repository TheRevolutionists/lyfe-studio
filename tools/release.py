"""Publish the built downloads to GitHub releases (run tools/package.py first).

  <owner>/<app id>     release v<app version>: <id>-windows-x64.zip and its .sha256
                       (the launcher installs from the latest release of each app repo)
  <owner>/lyfe-studio  release v<launcher version>: LyfeStudioSetup.exe (the launcher on its own)
                       and LyfeStudio-windows-x64.zip (launcher + all apps, works offline)

Re-running replaces the files of a release with the same version. Needs `gh` signed in.

Run: python tools/release.py [app-id ... | lyfe-studio]
"""

import hashlib
import json
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BRAND = json.loads((ROOT / "brand" / "brand.json").read_text())
SUITE = BRAND["suite"]
OWNER = SUITE["releases_repo"].split("/")[0]
DIST = ROOT / "dist"
PACKAGES = DIST / "Lyfe Studio" / "packages"
STAGE = DIST / "release"


def gh(*args: str, check: bool = True) -> subprocess.CompletedProcess:
    r = subprocess.run(["gh", *args], text=True, capture_output=True)
    if check and r.returncode:
        raise SystemExit(f"gh {args[0]} {args[1]} failed: {r.stderr.strip() or r.stdout.strip()}")
    return r


def sha256_file(path: Path) -> Path:
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    out = path.with_name(path.name + ".sha256")
    out.write_text(f"{digest}  {path.name}\n", encoding="ascii")
    return out


def publish(repo: str, tag: str, title: str, notes: str, files: list[Path]) -> None:
    exists = gh("release", "view", tag, "--repo", repo, check=False).returncode == 0
    if exists:
        gh("release", "upload", tag, "--repo", repo, "--clobber", *map(str, files))
        print(f"{repo} {tag}: files replaced")
    else:
        gh("release", "create", tag, "--repo", repo, "--title", title, "--notes", notes, "--latest", *map(str, files))
        print(f"{repo} {tag}: released")


def app_release(app: dict) -> None:
    zip_path = PACKAGES / f"{app['id']}-windows-x64.zip"
    if not zip_path.exists():
        print(f"{app['name']}: no package, run tools/package.py first")
        return
    import zipfile

    with zipfile.ZipFile(zip_path) as z:
        version = z.read("version.txt").decode().strip()
    STAGE.mkdir(parents=True, exist_ok=True)
    staged = STAGE / zip_path.name
    shutil.copyfile(zip_path, staged)
    notes = (
        f"{app['name']} {version} for Windows (64-bit).\n\n"
        f"Easiest: install it with the [{SUITE['name']} launcher](https://github.com/{SUITE['releases_repo']}/releases/latest). "
        f"Or unzip `{staged.name}` anywhere and run `{app['upstream']}.exe`.\n\n"
        f"Based on the open-source {app['upstream_name']} {version}, used under the MIT License or the Apache License 2.0 (see NOTICE)."
    )
    publish(f"{OWNER}/{app['id']}", f"v{version}", f"{app['name']} {version}", notes, [staged, sha256_file(staged)])


def suite_release() -> None:
    version = tomllib.loads((ROOT / "launcher" / "Cargo.toml").read_text())["package"]["version"]
    STAGE.mkdir(parents=True, exist_ok=True)
    setup = STAGE / "LyfeStudioSetup.exe"
    shutil.copyfile(DIST / "Lyfe Studio" / "Lyfe Studio.exe", setup)
    bundle = DIST / "LyfeStudio-windows-x64.zip"
    apps = ", ".join(a["name"] for a in BRAND["apps"])
    notes = (
        f"{SUITE['name']} {version} for Windows (64-bit): the launcher for {apps}.\n\n"
        f"- **LyfeStudioSetup.exe**: download and run it, press **Install** to add {SUITE['name']} to your Start menu, "
        f"then install the apps you want (they download from GitHub).\n"
        f"- **LyfeStudio-windows-x64.zip**: the launcher plus every app, for installing without internet. "
        f"Unzip it and run `Lyfe Studio.exe`.\n\n"
        "Windows may warn that the publisher is unknown (the programs aren't code-signed yet): "
        "choose **More info** > **Run anyway**."
    )
    files = [setup, sha256_file(setup)]
    if bundle.exists():
        files += [bundle, sha256_file(bundle)]
    publish(SUITE["releases_repo"], f"v{version}", f"{SUITE['name']} {version}", notes, files)


def main(ids: list[str]) -> None:
    for app in BRAND["apps"]:
        if not ids or app["id"] in ids:
            app_release(app)
    if not ids or "lyfe-studio" in ids:
        suite_release()


if __name__ == "__main__":
    main(sys.argv[1:])
