"""Bring the open-source projects' newest changes (bug fixes, features) into the Lyfe Studio apps,
keeping every change we made on top.

How: each app repo (apps/<id>) has a branch `upstream` holding only the rebrand of the upstream
project. This script updates upstream/<project> to its newest commit, rebrands it onto that branch
as a new commit, then merges `upstream` into `main`. Git's three-way merge keeps our own edits
(the PDF hand-off, version bumps, anything you change later) and adds upstream's.

The first sync creates `upstream` at the app's first commit, which was the rebrand of the version
we started from.

Run:  python tools/sync_upstream.py [app-id ...]
Then: fix any conflicts it reports, build, package and release as usual.
"""

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BRAND = json.loads((ROOT / "brand" / "brand.json").read_text())


def git(repo: Path, *args: str, check: bool = True) -> str:
    r = subprocess.run(["git", "-C", str(repo), *args], text=True, capture_output=True)
    if check and r.returncode:
        raise SystemExit(f"git {' '.join(args)} in {repo.name} failed:\n{r.stderr or r.stdout}")
    return r.stdout.strip()


def sync(app: dict) -> str:
    repo = ROOT / "apps" / app["id"]
    up = ROOT / "upstream" / app["upstream"]
    if git(repo, "status", "--porcelain"):
        return "skipped: has uncommitted changes (commit them first)"

    old = git(up, "rev-parse", "HEAD")
    git(up, "fetch", "--depth", "1", "origin", "HEAD")
    git(up, "reset", "--hard", "FETCH_HEAD")
    new = git(up, "rev-parse", "HEAD")

    if not git(repo, "branch", "--list", "upstream"):
        root = git(repo, "rev-list", "--max-parents=0", "HEAD").splitlines()[0]
        git(repo, "branch", "upstream", root)

    git(repo, "checkout", "-q", "upstream")
    try:
        r = subprocess.run([sys.executable, str(ROOT / "tools" / "rebrand.py"), "--force", app["id"]], text=True, capture_output=True)
        if r.returncode:
            git(repo, "checkout", "-q", "-f", "upstream")
            return f"rebrand failed (a patch no longer matches?):\n{r.stdout}{r.stderr}"
        git(repo, "add", "-A")
        if git(repo, "status", "--porcelain"):
            git(repo, "commit", "-q", "-m", f"Upstream {app['upstream_name']} {new[:12]}, rebranded\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>")
    finally:
        git(repo, "checkout", "-q", "-f", "main")
        git(repo, "clean", "-fdq")  # files a failed rebrand left behind

    r = subprocess.run(["git", "-C", str(repo), "merge", "--no-edit", "-m",
                        f"Merge upstream {app['upstream_name']} {new[:12]}\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>", "upstream"],
                       text=True, capture_output=True)
    if r.returncode:
        conflicts = git(repo, "diff", "--name-only", "--diff-filter=U", check=False)
        return f"merged {old[:8]}..{new[:8]} with CONFLICTS (resolve, then commit):\n  " + "\n  ".join(conflicts.splitlines())
    return f"merged {old[:8]}..{new[:8]} cleanly"


def main(ids: list[str]) -> None:
    for app in BRAND["apps"]:
        if app["upstream"] == app["id"]:
            continue
        if ids and app["id"] not in ids:
            continue
        print(f"{app['name']}: {sync(app)}")


if __name__ == "__main__":
    main(sys.argv[1:])
