"""Publish Lyfe Studio: ONE GitHub release on the suite repo (run tools/package.py first).

The release holds everything:
  LyfeStudioSetup.exe        the launcher: the only thing people download
  <id>-windows-x64.zip       each app; the launcher downloads these itself
  versions.json              the newest version of each, so the launcher can offer "Update"
  *.sha256                   checksums the launcher verifies

The release is tagged with the launcher's version (launcher/Cargo.toml). Re-running with the same
launcher version replaces the files in place, so an app update is just: rebuild, package, release.
Bump the launcher version only when the launcher itself changes.

Needs `gh` signed in. From Microsoft Store Python, pass the token:
  GH_TOKEN=$(gh auth token) python tools/release.py
"""

import hashlib
import json
import shutil
import subprocess
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BRAND = json.loads((ROOT / "brand" / "brand.json").read_text())
SUITE = BRAND["suite"]
DIST = ROOT / "dist"
PACKAGES = DIST / "Lyfe Studio" / "packages"
STAGE = DIST / "release"


def gh(*args: str, check: bool = True) -> subprocess.CompletedProcess:
    r = subprocess.run(["gh", *args], text=True, capture_output=True)
    if check and r.returncode:
        raise SystemExit(f"gh {args[0]} {args[1]} failed: {r.stderr.strip() or r.stdout.strip()}")
    return r


def sha256_file(path: Path) -> Path:
    out = path.with_name(path.name + ".sha256")
    out.write_text(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n", encoding="ascii")
    return out


def main() -> None:
    launcher_version = tomllib.loads((ROOT / "launcher" / "Cargo.toml").read_text())["package"]["version"]
    if STAGE.exists():
        shutil.rmtree(STAGE)
    STAGE.mkdir(parents=True)

    files: list[Path] = []
    versions = {"lyfe-studio": launcher_version}

    setup = STAGE / "LyfeStudioSetup.exe"
    shutil.copyfile(DIST / "Lyfe Studio" / "Lyfe Studio.exe", setup)
    files += [setup, sha256_file(setup)]

    lines = []
    for app in BRAND["apps"]:
        if app.get("web"):
            continue
        src = PACKAGES / f"{app['id']}-windows-x64.zip"
        if not src.exists():
            raise SystemExit(f"{app['name']}: no package. Run tools/package.py first.")
        with zipfile.ZipFile(src) as z:
            v = z.read("version.txt").decode().strip()
        versions[app["id"]] = v
        staged = STAGE / src.name
        shutil.copyfile(src, staged)
        files += [staged, sha256_file(staged)]
        lines.append(f"- {app['name']} {v}")

    vfile = STAGE / "versions.json"
    vfile.write_text(json.dumps(versions, indent=2) + "\n", encoding="utf-8")
    files.append(vfile)

    tag = f"v{launcher_version}"
    repo = SUITE["releases_repo"]
    notes = (
        f"## Download **LyfeStudioSetup.exe**\n\n"
        f"Run it and press **Install**. {SUITE['name']} then installs and updates the apps for you:\n\n"
        + "\n".join(lines)
        + "\n\nThe other files are what Lyfe Studio downloads by itself; you don't need them.\n\n"
        "Windows may say the publisher is unknown (the programs aren't code-signed yet): "
        "choose **More info** > **Run anyway**."
    )
    if gh("release", "view", tag, "--repo", repo, check=False).returncode == 0:
        gh("release", "edit", tag, "--repo", repo, "--notes", notes, "--latest")
        gh("release", "upload", tag, "--repo", repo, "--clobber", *map(str, files))
        print(f"{repo} {tag}: files replaced")
    else:
        gh("release", "create", tag, "--repo", repo, "--title", f"{SUITE['name']} {launcher_version}", "--notes", notes, "--latest", *map(str, files))
        print(f"{repo} {tag}: released")
    print(json.dumps(versions))


if __name__ == "__main__":
    main()
