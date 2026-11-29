#!/usr/bin/env python3
"""Style lint for the desktop app (doc 19, the style guide).

The guide fixes three ladders and the colour roles, and says a value off a ladder is a defect.
This keeps them, so the design stops drifting one literal at a time:

  S3.8  text sizes      11, 13, 16, 22
  S3.7  corner radii    4, 10, 16
  S3.6  line widths     1, 1.5, 3   (literal Stroke::new widths)
  S3.3  colours         named only in apps/mk-desktop/src/theme.rs (scene materials, written
                        as Rgb(..), are the `material` role and may sit with their meshes)

    python tools/style_lint.py          check; exit 1 and list each offence
    python tools/style_lint.py --fix    move every off-ladder literal to its ladder step
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "apps" / "mk-desktop" / "src"
THEME = "theme.rs"
SKIP = {"icon_data.rs"}

TYPE = (11.0, 13.0, 16.0, 22.0)
RADIUS = (4, 10, 16)
LINE = (1.0, 1.5, 3.0)


def type_step(v: float) -> float:
    """Label, body, panel heading, screen heading."""
    if v <= 12.5:
        return 11.0
    if v <= 15.0:
        return 13.0
    if v <= 20.0:
        return 16.0
    return 22.0


def radius_step(v: float) -> int:
    """Chip, panel or button, the one card."""
    if v <= 6:
        return 4
    if v <= 14:
        return 10
    return 16


def line_step(v: float) -> float:
    """Hidden edge or divider, visible edge, structure."""
    if v <= 1.25:
        return 1.0
    if v <= 2.5:
        return 1.5
    return 3.0


RULES = (
    ("text size (S3.8)", re.compile(r"(\.size\(|FontId::(?:proportional|monospace)\()(\d+(?:\.\d+)?)(\))"), TYPE, type_step),
    ("corner radius (S3.7)", re.compile(r"(CornerRadius::same\()(\d+)(\))"), RADIUS, radius_step),
    ("line width (S3.6)", re.compile(r"(Stroke::new\()(\d+(?:\.\d+)?)(,)"), LINE, line_step),
)
COLOUR = re.compile(r"\bhex\(0x[0-9A-Fa-f]{6}\)|Color32::from_rgba?(?:_unmultiplied)?\(")


def fmt(v: float, like: str) -> str:
    return str(int(v)) if "." not in like else f"{v:.1f}"


def check(text: str, name: str) -> tuple[list[str], str]:
    """The offences in one file, and the file with every literal moved onto its ladder."""
    offences: list[str] = []
    fixed = text
    for label, pat, ladder, step in RULES:
        def sub(m: re.Match) -> str:
            v = float(m.group(2))
            if v in ladder:
                return m.group(0)
            line = text.count("\n", 0, m.start()) + 1
            offences.append(f"{name}:{line}: {label}: {m.group(2)} is not on the ladder {list(ladder)}")
            return m.group(1) + fmt(step(v), m.group(2)) + m.group(3)

        fixed = pat.sub(sub, fixed)
    if name != THEME:
        for m in COLOUR.finditer(text):
            line = text.count("\n", 0, m.start()) + 1
            offences.append(f"{name}:{line}: colour (S3.3): name it in {THEME} under its role")
    return offences, fixed


def main(argv: list[str]) -> int:
    fix = "--fix" in argv
    total: list[str] = []
    for path in sorted(SRC.glob("*.rs")):
        if path.name in SKIP:
            continue
        text = path.read_text(encoding="utf-8")
        offences, fixed = check(text, path.name)
        total += offences
        if fix and fixed != text:
            path.write_text(fixed, encoding="utf-8", newline="\n")
    for o in total:
        print(o)
    if fix:
        left = [o for o in total if "colour" in o]
        print(f"style lint: moved {len(total) - len(left)} literal(s) onto the ladders; {len(left)} colour(s) to move by hand")
        return 1 if left else 0
    print(f"style lint: {len(total)} offence(s)" if total else "style lint: clean")
    return 1 if total else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
