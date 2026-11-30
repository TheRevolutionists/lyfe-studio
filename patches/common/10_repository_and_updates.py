"""Point every app's repository and built-in updater at Lyfe Studio, not at the upstream project.

* Cargo.toml `repository` -> https://github.com/<owner>/<app id>
* ArtCraft apps: the updater's App (crates/ui-egui/src/lib.rs, `..suite::WORDCRAFT`) gets our
  name, repo and developer, so "Check for updates" asks our GitHub releases and says "by Lyfe Sync".
  Until we publish a release there, the check simply finds nothing.
"""

import re
from pathlib import Path


def apply(root: Path, app: dict, suite: dict) -> None:
    owner = suite["releases_repo"].split("/")[0]
    repo = f"{owner}/{app['id']}"

    cargo = root / "Cargo.toml"
    text = cargo.read_text(encoding="utf-8")
    text = re.sub(r'(?m)^repository = ".*"$', f'repository = "https://github.com/{repo}"', text, count=1)
    cargo.write_text(text, encoding="utf-8", newline="")

    lib = root / "crates" / "ui-egui" / "src" / "lib.rs"
    if lib.exists():
        text = lib.read_text(encoding="utf-8")
        new = re.sub(
            r"(\n(\s*)\.\.(craft::update|craft_update)::suite::[A-Z]+\n)",
            lambda m: (
                f'\n{m.group(2)}name: "{app["name"]}",\n'
                f'{m.group(2)}repo: "{repo}",\n'
                f'{m.group(2)}developer: "{suite["publisher"]}",'
                + m.group(1)
            ),
            text,
            count=1,
        )
        lib.write_text(new, encoding="utf-8", newline="")
