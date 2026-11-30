"""Lyfe Slides' GitHub and issue links pointed at storytold/deckcraft; send them to our repository."""

from pathlib import Path


def apply(root: Path, app: dict, suite: dict) -> None:
    owner = suite["releases_repo"].split("/")[0]
    links = root / "crates" / "engine" / "src" / "links.rs"
    text = links.read_text(encoding="utf-8")
    for old, new in [
        ('"https://github.com/storytold/deckcraft/issues"', f'"https://github.com/{owner}/{app["id"]}/issues"'),
        ('"https://github.com/storytold/deckcraft"', f'"https://github.com/{owner}/{app["id"]}"'),
    ]:
        if old not in text and new not in text:
            raise SystemExit(f"patch did not match in {links}: {old}")
        text = text.replace(old, new)
    links.write_text(text, encoding="utf-8", newline="")
