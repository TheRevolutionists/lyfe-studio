"""Name each app's program after the app: lyfe-write.exe, not wordcraft.exe.

Adds a [[bin]] target to the desktop app's package (apps/<upstream>/Cargo.toml). The package and
crate names stay as they are; only the program file changes. Safe to run again.
"""

from pathlib import Path


def apply(root: Path, app: dict, suite: dict) -> None:
    cargo = root / "apps" / app["upstream"] / "Cargo.toml"
    original = text = cargo.read_text(encoding="utf-8")
    exe = app.get("exe", app["id"])
    # `default-run` names the program `cargo run` starts; it must follow the rename.
    text = text.replace(f'default-run = "{app["upstream"]}"', f'default-run = "{exe}"')
    # Integration tests find the program through Cargo's CARGO_BIN_EXE_<name>; follow the rename.
    # (bytes, so each file keeps its own line endings)
    for t in (root / "apps" / app["upstream"]).glob("tests/**/*.rs"):
        src = t.read_bytes()
        fixed = src.replace(f'CARGO_BIN_EXE_{app["upstream"]}"'.encode(), f'CARGO_BIN_EXE_{exe}"'.encode())
        if fixed != src:
            t.write_bytes(fixed)
    if f'name = "{exe}"' in text and "[[bin]]" in text:
        if text != original:
            cargo.write_text(text, encoding="utf-8", newline="")
        return
    if "[[bin]]" in text:
        raise SystemExit(f"{cargo} already has a [[bin]] section; set its name to {exe} by hand")
    text = text.rstrip("\n") + f'\n\n# The program is {exe}.exe (Lyfe Studio name); the package keeps its name.\n[[bin]]\nname = "{exe}"\npath = "src/main.rs"\n'
    cargo.write_text(text, encoding="utf-8", newline="")
