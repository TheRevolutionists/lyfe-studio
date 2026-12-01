"""An app's own "GitHub" and "Report an issue" links point at our repository, not upstream's.

Replaces only the exact string literals "https://github.com/<upstream owner>/<upstream>" and
".../issues", so other mentions (namespaces, comments, test fixtures) stay as they are.
"""

from pathlib import Path

OWNERS = ["storytold", "UCSLabs"]


def apply(root: Path, app: dict, suite: dict) -> None:
    owner = suite["releases_repo"].split("/")[0]
    ours = f"https://github.com/{owner}/{app['id']}"
    for rs in root.glob("**/src/**/*.rs"):
        if "target" in rs.parts or "tests" in rs.parts or rs.name.endswith("_tests.rs"):
            continue
        text = rs.read_text(encoding="utf-8", errors="strict")
        new = text
        for up in OWNERS:
            base = f"https://github.com/{up}/{app['upstream']}"
            new = new.replace(f'"{base}/issues"', f'"{ours}/issues"').replace(f'"{base}"', f'"{ours}"')
        if new != text:
            rs.write_text(new, encoding="utf-8", newline="")
