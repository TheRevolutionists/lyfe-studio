"""Start each app's README with what this repository is: a Lyfe Studio app, where to get it, and
the open-source project it's based on."""

from pathlib import Path

UPSTREAM_URL = {
    "wordcraft": "https://github.com/storytold/wordcraft",
    "pdfcraft": "https://github.com/storytold/pdfcraft",
    "filmcraft": "https://github.com/storytold/filmcraft",
    "mailcraft": "https://github.com/UCSLabs/mailcraft",
    "gridcraft": "https://github.com/storytold/gridcraft",
    "deckcraft": "https://github.com/storytold/deckcraft",
    "photocraft": "https://github.com/storytold/photocraft",
    "soundcraft": "https://github.com/storytold/soundcraft",
}
MARK = "<!-- lyfe-studio-header -->"


def header(app: dict, suite: dict) -> str:
    owner = suite["releases_repo"].split("/")[0]
    return (
        f"{MARK}\n"
        f"> **{app['name']}** is part of **{suite['name']}** by {suite['publisher']}. "
        f"Get it with the [{suite['name']} launcher](https://github.com/{suite['releases_repo']}/releases/latest), "
        f"or download `{app['id']}-windows-x64.zip` from this repository's "
        f"[releases](https://github.com/{owner}/{app['id']}/releases/latest).\n>\n"
        f"> It is a modified version of the open-source [{app['upstream_name']}]({UPSTREAM_URL[app['upstream']]}), "
        f"used under the MIT License or the Apache License 2.0. {suite['name']} is not made by, affiliated with "
        f"or endorsed by the authors of {app['upstream_name']}; see NOTICE.\n\n"
    )


def apply(root: Path, app: dict, suite: dict) -> None:
    readme = root / "README.md"
    text = readme.read_text(encoding="utf-8") if readme.exists() else ""
    if MARK not in text:
        readme.write_text(header(app, suite) + text, encoding="utf-8", newline="")
