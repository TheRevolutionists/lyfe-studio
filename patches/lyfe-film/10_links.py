"""Lyfe Film's GitHub and issue links pointed at storytold/filmcraft; send them to our repository,
so people report Lyfe Film problems to us, not to ArtCraft."""

from pathlib import Path


def apply(root: Path, app: dict, suite: dict) -> None:
    owner = suite["releases_repo"].split("/")[0]
    links = root / "crates" / "ui-egui" / "src" / "links.rs"
    text = links.read_text(encoding="utf-8")
    for old, new in [
        ('pub const GITHUB: &str = "https://github.com/storytold/filmcraft";', f'pub const GITHUB: &str = "https://github.com/{owner}/{app["id"]}";'),
        ('pub const ISSUES: &str = "https://github.com/storytold/filmcraft/issues";', f'pub const ISSUES: &str = "https://github.com/{owner}/{app["id"]}/issues";'),
        ('assert_eq!(GITHUB, format!("https://github.com/storytold/{APP}"));', f'assert_eq!(GITHUB, "https://github.com/{owner}/{app["id"]}");'),
    ]:
        # Already done by patches/common/50_github_links.py, or upstream reworded it: fine either way.
        text = text.replace(old, new)
    links.write_text(text, encoding="utf-8", newline="")
