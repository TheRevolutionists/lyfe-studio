"""The OCR model search falls back to the source tree's assets/models via CARGO_MANIFEST_DIR, which
writes the build computer's folder path into the published program. Keep that fallback for
development builds only."""

from pathlib import Path

OLD = '        dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/models"));\n'
NEW = '        #[cfg(debug_assertions)]\n' + OLD


def apply(root: Path, app: dict, suite: dict) -> None:
    f = root / "crates" / "ocr" / "src" / "ocrs.rs"
    text = f.read_text(encoding="utf-8")
    if NEW in text:
        return
    if OLD not in text:
        raise SystemExit(f"patch did not match in {f}")
    f.write_text(text.replace(OLD, NEW), encoding="utf-8", newline="")
