"""MailCraft's TRADEMARKS.md: a changed version must delete assets/trademarks/ (rebrand.py does)
and the code that shows it (`labs_mark` and the "Made by UCS Labs" row in About), and must not
present itself as made or endorsed by UCS Labs. It may say it is based on MailCraft.

Also: its updater trusts UCS Labs' release-signing keys and asks UCS Labs' repository. Lyfe Mail
must never install their builds over ours, so the keys are emptied (no key = nothing is ever
downloaded, per crates/net/src/update.rs) until we make our own with `cargo xtask release-key new`.
"""

import re
from pathlib import Path


def sub_once(path: Path, pattern: str, repl: str, flags: int = re.S) -> None:
    text = path.read_text(encoding="utf-8")
    new, n = re.subn(pattern, repl, text, count=1, flags=flags)
    if n != 1:
        raise SystemExit(f"patch did not match in {path}: {pattern[:60]}")
    path.write_text(new, encoding="utf-8", newline="")


def apply(root: Path, app: dict, suite: dict) -> None:
    dialogs = root / "crates" / "ui-egui" / "src" / "dialogs.rs"
    # Remove the labs_mark function (doc comment through its closing brace).
    sub_once(dialogs, r"/// The UCS Labs monogram for About.*?\nfn labs_mark\(.*?\n}\n\n", "")
    # The About row: no mark, made by us, based on MailCraft.
    sub_once(
        dialogs,
        r"ui\.horizontal\(\|ui\| \{\s*if let Some\(mark\) = labs_mark\(.*?\}\s*ui\.label\(egui::RichText::new\(tl!\(\"Made by UCS Labs\"\)\)\.color\(t\.text_dim\)\);\s*\}\);",
        f'ui.label(egui::RichText::new(tl!("Made by {suite["publisher"]}. Based on MailCraft.")).color(t.text_dim));',
    )
    sub_once(
        dialogs,
        r'ui\.label\(tl!\("The UCS Labs name and logo are trademarks of UCS Care Group Limited; see TRADEMARKS\.md\."\)\);\n',
        f'ui.label(tl!("{suite["name"]} is not made by, affiliated with or endorsed by UCS Labs."));\n',
    )

    update = root / "crates" / "net" / "src" / "update.rs"
    owner = suite["releases_repo"].split("/")[0]
    sub_once(update, r'pub const RELEASE_KEYS: \[&str; 2\] = \[[^\]]*\];', 'pub const RELEASE_KEYS: [&str; 2] = ["", ""];')
    ours = f'pub const RENAMED: &str = "https://github.com/{owner}/{app["id"]}";'
    if ours not in update.read_text(encoding="utf-8"):
        sub_once(update, r'pub const RENAMED: &str = "https://github.com/UCSLabs/mailcraft";', ours)

    server = root / "crates" / "mcp" / "src" / "server.rs"
    text = server.read_text(encoding="utf-8").replace("https://github.com/UCSLabs/mailcraft", suite["website"])
    server.write_text(text, encoding="utf-8", newline="")

    # The xtask asset check expects the trademark folder; it's gone on purpose.
    tm = root / "TRADEMARKS.md"
    if tm.exists():
        tm.write_text(
            f"# Trademarks\n\n{suite['name']} and {app['name']} are names of {suite['publisher']}.\n\n"
            "This program is based on MailCraft. The MailCraft and UCS Labs names and logos belong to\n"
            "UCS Care Group Limited; their logo files were removed from this version as MailCraft's\n"
            "TRADEMARKS.md asks.\n",
            encoding="utf-8",
        )
