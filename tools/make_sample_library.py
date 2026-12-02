"""Writes a sample workshop library (the SQLite file the Quest's "Use my workshop" reads).

    python tools/make_sample_library.py PATH [--pine N]

Then `set MAKERCAD_LIBRARY=PATH` and `makercad --quest 4` (tools) or `--quest 5` (materials), or
`makercad --workshop 2` (the stock lines with their photos), for screenshots and reviews. The
schema is the one in `crates/mk-inventory/src/library.rs` (version 4: SCHEMA_V1, SCHEMA_V2, which
adds when a tool can be used, SCHEMA_V3, which makes a material line a stock line with a kind, a
place, a running-low count and photos, and SCHEMA_V4, which adds what each line cost).

The photos are drawn here (Pillow), not taken: a stack of boards and the edge of a sheet, so the
screens show a card's picture without anyone's photo in the repository. They go into `media`
beside PATH, each with its thumbnail, as the app keeps them (doc 20 section 20.7).

`--pine N` gives the rack N pine 2x4s instead of 15, so `makercad --frame` has to buy some
(Stock & Cut's shopping list, priced from the $3.40 paid for one).
"""
import random
import re
import sqlite3
import sys
from pathlib import Path

LIBRARY_RS = Path(__file__).resolve().parent.parent / "crates/mk-inventory/src/library.rs"

# (kind id from the taxonomy, access)
TOOLS = [
    ("tape_measure", "owned"), ("square", "owned"), ("clamps", "owned"), ("hand_saw", "owned"),
    ("hammer", "owned"), ("screwdrivers", "owned"), ("drill_driver", "owned"),
    ("jigsaw", "owned"), ("circular_saw", "owned"), ("sander", "owned"), ("router", "shared"),
    ("drill_press", "wishlist"), ("track_saw", "makerspace"), ("soldering_iron", "shared"),
]

# When a tool can be used (D31): kind -> (days as a mask, bit 0 Monday ... bit 6 Sunday, note).
# A tool that is not here is there every day.
WHEN = {
    "soldering_iron": (0b1100000, "at Sam's"),
    "track_saw": (0b0001010, "makerspace open evenings"),
}

# (said, qty, kind, material, section_a, section_b, length, thickness, sheet_a, sheet_b,
#  catalogue kind, kept at, running low at, photos drawn, price each)
MATERIALS = [
    ("15 pine 2x4s, 3 foot", 15, "board", "pine", 38.0, 89.0, 914.4, None, None, None,
     "Pine", "garage / lumber rack", 4, ["stack"], ("$", 3.40, "the big box store", "2026-11-12")),
    ("half sheet 3/4 ply", 1, "sheet", "plywood", None, None, None, 19.0, 1220.0, 610.0,
     "Birch plywood", "garage / sheet rack", 1, ["edge"], ("$", 26.00, "", "2026-11-20")),
    ("2 oak 1x6s, 4 foot", 2, "board", "oak", 19.0, 140.0, 1219.2, None, None, None,
     "Oak", "", None, [], None),
]


def draw(what, seed):
    """A drawn stand-in for a photo: boards end-on, or a sheet's plies."""
    from PIL import Image, ImageDraw

    rng = random.Random(seed)
    picture = Image.new("RGB", (640, 480), (96, 92, 86))
    pen = ImageDraw.Draw(picture)
    if what == "stack":
        for row in range(5):
            for col in range(4):
                x, y = 40 + col * 140, 40 + row * 84
                tone = rng.randint(-14, 14)
                pen.rectangle((x, y, x + 128, y + 72), fill=(222 + tone, 190 + tone, 140 + tone),
                              outline=(150, 118, 80), width=3)
                cx, cy = x + rng.randint(20, 108), y + rng.randint(50, 110)
                for r in range(12, 120, 14):
                    pen.arc((cx - r, cy - r, cx + r, cy + r), 200, 340, fill=(186, 150, 104),
                            width=2)
    else:
        for i in range(13):
            y = 60 + i * 28
            shade = (232, 206, 160) if i % 2 == 0 else (206, 176, 128)
            pen.rectangle((40, y, 600, y + 26), fill=shade)
        pen.rectangle((40, 60, 600, 424), outline=(140, 110, 76), width=3)
    return picture


def main(path, pine=15):
    source = LIBRARY_RS.read_text(encoding="utf-8")
    schemas = []
    for name in ("SCHEMA_V1", "SCHEMA_V2", "SCHEMA_V3", "SCHEMA_V4"):
        found = re.search(r"const " + name + r': &str = "(.*?)";', source, re.S)
        if not found:
            raise SystemExit(f"could not find {name} in library.rs")
        schemas.append(found.group(1))
    target = Path(path)
    target.parent.mkdir(parents=True, exist_ok=True)
    if target.exists():
        target.unlink()
    media = target.parent / "media"
    db = sqlite3.connect(target)
    for schema in schemas:
        db.executescript(schema)
    db.execute("PRAGMA user_version = 4")
    for kind, access in TOOLS:
        days, note = WHEN.get(kind, (0b1111111, ""))
        db.execute("INSERT INTO tools (kind, label, access, when_days, when_note) VALUES (?, ?, ?, ?, ?)",
                   (kind, kind.replace("_", " ").capitalize(), access, days, note))
    photos = 0
    for (said, qty, kind, material, sa, sb, length, thick, ha, hb,
         kind_name, place, low_at, drawn, price) in MATERIALS:
        if material == "pine":
            qty = pine
            said = f"{pine} pine 2x4s, 3 foot"
        cur = db.execute(
            "INSERT INTO materials (said, qty, kind, material, section_a_mm, section_b_mm, "
            "length_mm, thickness_mm, sheet_a_mm, sheet_b_mm, kind_name, place, low_at) "
            "VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
            (said, qty, kind, material, sa, sb, length, thick, ha, hb, kind_name, place, low_at))
        if price:
            currency, each, where, day = price
            db.execute("INSERT INTO prices (material_id, each, currency, place, on_day) "
                       "VALUES (?, ?, ?, ?, ?)", (cur.lastrowid, each, currency, where, day))
        for n, what in enumerate(drawn):
            media.mkdir(parents=True, exist_ok=True)
            picture = draw(what, f"{said}/{n}")
            name = f"sample-{cur.lastrowid}-{n}.jpg"
            picture.save(media / name, "JPEG", quality=85)
            thumb = picture.copy()
            thumb.thumbnail((160, 160))
            thumb.save(media / name.replace(".jpg", "-thumb.jpg"), "JPEG", quality=80)
            db.execute("INSERT INTO photos (material_id, file, what) VALUES (?, ?, ?)",
                       (cur.lastrowid, name, what))
            photos += 1
    db.commit()
    db.close()
    print(f"{target}: {len(TOOLS)} tools, {len(MATERIALS)} material lines, {photos} photos")


if __name__ == "__main__":
    args = sys.argv[1:]
    if len(args) == 3 and args[1] == "--pine" and args[2].isdigit():
        main(args[0], int(args[2]))
    elif len(args) == 1:
        main(args[0])
    else:
        raise SystemExit(__doc__)
