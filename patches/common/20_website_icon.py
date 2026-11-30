"""The Discord buttons now open the Lyfe Sync website, so their chat-bubble icons become a globe."""

from pathlib import Path

GLOBE = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="20" height="20">
  <g fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
    <circle cx="10" cy="10" r="7.25"/>
    <path d="M2.75 10 H17.25 M10 2.75 C7.6 5.2 7.6 14.8 10 17.25 M10 2.75 C12.4 5.2 12.4 14.8 10 17.25"/>
  </g>
</svg>
"""


def apply(root: Path, app: dict, suite: dict) -> None:
    for svg in root.glob("crates/**/icons/*.svg"):
        if "discord" in svg.name.lower():
            svg.write_text(GLOBE, encoding="utf-8")
