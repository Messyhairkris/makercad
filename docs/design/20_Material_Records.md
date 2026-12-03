# 20 — Material Records: what a material knows, what you have, and what you buy

Status: proposed (2026-11-29). It builds on doc 04 §4.3.2 (the material line), doc 08 (stock binding,
the meter, nesting, the shopping list) and SolidCraft's own material data. Nothing here is built yet.

## 20.1 Why this doc

Kris, 2026-11-29, after the "What it's made of" step came up next in doc 19's order: Kojo's
purchasing pages have similar goals (tracking project inventory); cross-reference many resource
management tools so MakerCAD makes the best version; a material should have **images**, and any
information that can be added to it, such as **weight** and **size**; SolidCraft should have material
properties to build on.

The aim is one material record that serves the whole path a maker walks: *what is this stuff* (the
design checks, the weight, the look), *what do I have* (the workshop, the offcut bin), and *what do I
need to buy* (the shopping list, the price).

## 20.2 What other tools track

Read 2026-11-29 from each tool's own pages, help centre or listing. "Take" is what MakerCAD should
learn from it; "Leave" is what does not fit a maker. Licences are as the projects state them and are
to be checked before any code or data is reused (AGENTS.md: permissive only, credited).

| Tool | What it is | Take | Leave |
|---|---|---|---|
| **Kojo** (usekojo.com) | Construction purchasing: field requests become quotes and purchase orders | The **request → quote → order** path from the job site; a **sourcing grid** comparing supplier, warehouse and buy-out prices side by side, from current and past prices; purchase history per job | Purchase-order types, accounting sync, approvals: a company's paperwork, not a maker's. Its public pages do not describe item fields |
| **InvenTree** (open source, MIT as stated in its API schema) | Parts and stock for small manufacturers | **Part vs stock item** (what a thing is, and each lot of it you hold); one **image** per part with automatic thumbnails, plus **attachments** (datasheets, links); **parameter templates** (typed custom fields, optionally from a fixed list) and parametric tables to filter by them; **nested locations** with location types ("a drawer of this size") | Purchase and sales order machinery, serial-number tracking for most makers |
| **Homebox** (open source, self-hosted home inventory) | A household's things | **Categorised attachments** (images, manuals, other); purchase and warranty details; nested locations where an item inherits its place ("tool chest" in "garage"); **QR labels** for locations; custom fields; CSV in and out | Warranty and sold-to tracking for consumables |
| **Sortly** | Small-business inventory app | **Photo-first** items, a condition record over time from photos; QR/barcode scan to add and find; **low-stock alerts** at a threshold you set; typed custom fields (date, list, file, barcode) | Paid tiers per item count |
| **PartsBox** | Electronics parts inventory | **Lots**: a batch traceable to where it came from; custom fields on parts, lots, locations, orders, projects and BOM rows | Distributor-API integration (electronics-specific) |
| **Katana MRP** | Small manufacturing | **Materials and products are both items**; the product **recipe is its bill of materials**, so making one draws its materials down | Production scheduling |
| **OpenCutList** (SketchUp extension) | Cut lists and cutting diagrams for woodworkers | Material **type decides how it is cut**: sheet goods (thickness fixed, 2D diagrams), dimensional (section fixed, 1D diagrams), solid wood; **standard sizes and price on the material**, several prices for several sheet sizes and thicknesses; grain direction | Price per part in the list (its own users find it hard) |
| **Sewing stash apps** (Sewganizer, Stash Hub, Cora, Memento templates) | A fabric stash | **Fibre content, care, colour, weight in GSM, width, length left**; **stretch as structured data** (2-way or 4-way, % each way); woven / knit / stretch woven / non-woven as a fixed choice; metric or imperial per item; value = length × price per length | — |
| **OpenPrintTag** (Prusa, open standard for filament spools) | Data on a spool's NFC tag | Filament **type, diameter, colour, maker**; nozzle and bed temperatures, drying; **net weight and empty-spool weight** (so weighing the spool says what is left); batch | Its full specification was not read; density is not confirmed as a field |
| **Kept** (keptinventory, open source **AGPL-3.0**, self-hosted, TypeScript/React; added 2026-12-02 at Kris's suggestion) | A household's things and where they are: locations, places (rooms, shelves, furniture with compartments), boxes, things | **Sizes on places and things with a fit check before a move** ("Fits", "Too wide by 4 cm"): the same idea as "Where it goes", worth having for the workshop's racks and bins; **short IDs and QR labels on boxes**, printed on label rolls or A4 with templates and **printer calibration**, and **scan sessions** that count, pack or move many in one pass (for doc 20 step 4's labels); **lending** to a borrower who needs no account (a tool lent out is not in the workshop that day, D31); **service records on machines** (a blade changed, a chisel sharpened, later); photo capture whose details an AI suggests with the **provider the user picks, a local one included**, and an **MCP server whose changes wait for the user's approval** | Its whole code (AGPL is copyleft: AGENTS.md takes permissive licences only, so ideas only); alerts by email, push or chat (D32: running low is shown on the workshop page, never sent); secret fields, insurance reports, moving house. It has **no dimensional stock, offcuts, or tool capabilities**: lengths and sheets, what a tool can do, and the design drawing stock down stay MakerCAD's own |
| **Wood data** (USDA Wood Handbook, Global Wood Density Database v2 on Zenodo, CIRAD tropical sheets) | Species properties | Density (open dataset, about 109,000 records), Janka side hardness, workability words ("takes glue", "takes screws") | Licences of each set to be checked before bundling |

What every one of them agrees on, and MakerCAD should too: **a photo first**, **typed custom fields**
rather than a notes box, **nested locations**, **a threshold that says "running low"**, and **CSV in
and out** so nothing is locked in.

What none of them does, and MakerCAD can: **the design knows how much of it the part uses**. Stock is
drawn down by the model, not by hand (doc 08's meter); the weight of the finished thing is known before
it is cut; the shopping list is the difference between the design and the shelf.

## 20.3 What SolidCraft already gives us

From `third_party/solidcraft` (MIT OR Apache-2.0):

- **A built-in library** (`assets/materials/library.rs`): 14 materials, each a name, a density
  (g/cm³) and a colour: steel, stainless, aluminium, brass, copper, titanium, cast iron, ABS, PLA,
  nylon, polycarbonate, oak, glass, and a default (1.29 g/cm³).
- **A design's own materials** (`UserMaterial`): name, density, an appearance, and an optional
  **engineering card** (`physical_material.rs`): a family (wood, polymer, glass, metal, other); each
  property with its **source** (user supplied, measurement, public reference, illustrative) and its
  **conditions** (temperature, **moisture content** for wood, strain rate); density, elasticity
  (isotropic, or orthotropic along a **wood's long, radial and tangential axes**), tensile,
  compressive, yield and shear strength, thermal conductivity and expansion, specific heat. It is
  validated for consistency and says plainly that validation is not certification.
- **Commands**: `material.create`, `material.edit`, `material.inspect`, `material.delete`,
  `material.list`, `material.assign` (a body's material), `material.properties.validate`,
  `material.properties.directional`; `appearance.assign` and the appearance library.
- **Mass**: a body's mass is its volume times its material's density, and the **bill of materials**
  (`bom.rs`) carries quantity and mass per row and in total.

So the physics is there. What is missing is everything a maker means by "material": the form it comes
in, the sizes it is sold in, a photo of the board in the garage, where it is, how much is left, what it
cost and where it came from.

## 20.4 Three layers, one record each

Following InvenTree's part / stock split and doc 04's taxonomy:

1. **Material kind**: *what the stuff is.* "Birch plywood", "pine", "PLA", "cotton canvas 12 oz".
   Properties that hold for all of it: density, stiffness, the checks' flags, its look and hatch.
   It maps onto a SolidCraft material (built-in, or a `UserMaterial` made with `material.create`), so
   `material.assign` and the bill of materials' mass work unchanged.
2. **Stock line**: *what you have, or can get, in a form and size.* "3 sheets of 18 mm birch ply,
   2440 × 1220", "a 1 kg spool of black PLA", "2 m of canvas, 150 cm wide". Form, size, quantity,
   where it is, photos, price, supplier, condition. This is doc 04's material line, grown.
3. **Piece** (optional): *one particular piece* when it matters: an offcut with its shape, a reclaimed
   board with nail holes, the spool on the printer now. A piece has its own photo, measured size and
   weight, and defects (doc 08 §8.8).

A design's part is assigned a **material kind** (the look, the mass, the checks), and Stock & Cut
binds it to **stock lines or pieces** (doc 08 §8.1).

## 20.5 The stock line

```json
{
  "id": "stock:birch-ply-18",
  "kind": "wood.plywood.birch",                 // the material kind (20.4)
  "label": "Birch ply, 18 mm",
  "form": "sheet",                              // decides the fields below and how it is cut (20.6)
  "size": { "thickness_mm": 18.0, "width_mm": 1220, "length_mm": 2440,
            "measured": { "thickness_mm": 17.6, "by": "calipers", "on": "2026-11-29" } },
  "qty": 3, "unit": "sheet",                    // or m, m², kg, spool, piece
  "low_at": 1,                                  // "running low" below this (Sortly)
  "weight": { "each_kg": 31.2, "how": "density" }, // density | weighed | supplier
  "photos": [ { "file": "media/birch-ply.jpg", "what": "stack in the garage" },
              { "file": "media/birch-ply-edge.jpg", "what": "edge, for the ply count" } ],
  "product": { "image": "media/supplier/birch-ply.jpg", "url": "https://…", "sku": "…" },
  "where": "garage / sheet rack",               // nested locations (InvenTree, Homebox)
  "condition": "new",                           // new | used | reclaimed | offcut
  "grain": "along_length",
  "price": [ { "each": 64.00, "currency": "USD", "from": "the timber yard", "on": "2026-11-12" } ],
  "scope": "global",                            // global (the workshop) | local (this project), D30
  "fields": { "glue": "exterior" },             // typed custom fields (20.8)
  "notes": ""
}
```

Every number carries **how it is known**, as SolidCraft's engineering card does: given by the
supplier, measured by the maker, or taken from the material kind. A measured value wins, and the
program says which one it used.

## 20.6 Fields by form

The form decides which sizes are asked, how the stock is cut, and how much is left (doc 04 §4.3.2,
OpenCutList's sheet / dimensional split):

| Form | Size | Quantity left | Cut as | Extra fields |
|---|---|---|---|---|
| Board (lumber) | nominal ("2x4") and actual section, length | pieces, or metres | 1D | species, grain, moisture %, defects |
| Sheet (ply, MDF, acrylic, metal) | thickness, width, length | sheets, offcuts as pieces | 2D | faces (A/B grade, melamine), core |
| Rod, tube, bar | section (Ø, wall), length | pieces, metres | 1D | alloy or grade |
| Fabric, leather | width, length left | metres | 2D, one side unbounded | fibre, weight (GSM or oz), woven / knit / stretch woven / non-woven, stretch % each way, care, pattern repeat |
| Paper, card | sheet size, caliper (or GSM) | sheets | 2D | flute (corrugated), grain, foldability |
| Filament, resin | diameter, net weight | grams left (weigh minus empty spool) | by volume | type, colour, nozzle and bed temperature, drying, maker, batch (OpenPrintTag) |
| Liquid, granular | volume or weight | ml, g | by volume or mass | cure, pot life, shelf life |
| Hardware | parametric (gauge, length, head) | each | — | finish, drive, the part's model (doc 04 §4.3.4) |
| Salvage | the object, then its recoverable parts | — | after it is taken apart | doc 04 §4.3.3 |

## 20.7 Images

- **Three kinds, as Homebox sorts its attachments**: the maker's **photos** (what is on the shelf,
  condition over time), the **product image** (from the supplier, for the shopping list), and
  **documents** (data sheets, care labels, safety sheets).
- **The first photo is the card's picture**; thumbnails are made when it is added (InvenTree), so a
  list of fifty boards stays light on a slow machine (doc 12).
- **A photo can measure**: a board photographed beside a known object gives rough sizes (doc 09
  §9.7), which the maker confirms. Reclaimed defects are traced on the photo (doc 08 §8.8).
- Files live in the project's `media/` (local stock) or the library's (the workshop), never as a
  path outside them; a photo's location data is stripped when it is added (AGENTS.md rule 11).

## 20.8 Weight, size and the other things a material can know

- **Weight is worked out, then corrected.** Each piece's weight is its volume times the kind's
  density (SolidCraft's mass); the maker can weigh it instead, and a weighed value wins. The finished
  design's weight is the bill of materials' total, shown in the title block and the plan ("about
  14 kg: one person can carry it").
- **Sizes are nominal and actual.** "2x4" is 38 × 89 mm; "3/4 ply" is often 18 mm, sometimes 17.6.
  The design uses the actual (measured when there is one), the shopping list shows the nominal.
- **Typed custom fields** (InvenTree's parameter templates, Sortly's field types): text, number with
  a unit, a choice from a list, a date, a yes/no, a file. A template can belong to a material kind
  (all fabrics have "fibre"), so the field appears on every line of that kind. Free notes stay for
  what no field covers.
- **The checks' flags** stay on the kind (doc 04): laser-safe (PVC never), food-safe, outdoor, glue
  and finish compatibility, minimum bend radius.

## 20.9 Buying

- **The shopping list is the design minus the shelf** (doc 08 §8.7), in the sizes the supplier sells.
- **Price history per stock line**, with where and when, so the list can show the last price paid
  and the cheapest seen; a **side-by-side** of the places a line can be bought (Kojo's sourcing grid,
  at a maker's scale: the timber yard, the big box store, the offcut bin at the makerspace).
- **On order** is a state of a stock line between the list and the shelf, so a project does not ask
  for the same sheet twice.
- **Running low**: a line below its threshold appears on the workshop page, never as a pop-up and
  never in Sancho's mouth (D32).

## 20.10 Where the catalogue's data comes from

- SolidCraft's 14 built-in materials, as they are.
- A MakerCAD starter catalogue of the materials a household and a small shop use (ply, MDF, pine,
  oak, acrylic, PLA, PETG, cotton, canvas, felt, card, corrugated board), each with a density
  range and its source, written as SolidCraft engineering cards with `source.kind` set honestly.
- Open datasets for more species and materials, **only after their licences are checked** (the
  Global Wood Density Database, the USDA Wood Handbook's tables as a public-domain US government
  work, CIRAD's sheets).
- The maker's own: anything typed or measured, with "measured" winning.

## 20.11 Order of building, and decisions for Kris

Suggested order, each a step of the strip (doc 19 S10.5):

1. **"What it's made of" step**: a task panel that picks a **material kind** for the part from the
   starter catalogue (photo-swatch grid, search), assigns it with `material.assign`, and shows at
   once the part's **weight** and its look. The thickness comes from the part.
2. **Stock lines with photos** in My workshop and the project: add from a photo, a quick-add line or
   a product link; form-specific fields; "running low".
   *Built in My workshop (2026-12-01)*: a line's kind (guessed from its words, changeable), its
   weight from its size and the kind's density, where it is kept, a running-low count shown on the
   page, and photos (dropped on the window or pasted as a path, before or after the line is typed),
   kept as clean JPEGs with thumbnails in the workshop's `media` folder. *Not yet*: the project's own
   lines, product links (waiting on the decision below), fields beyond board and sheet sizes.
3. **Stock & Cut** (P3) binds parts to stock lines and pieces; the meter; the shopping list with
   prices and on-order.
   *First slice built (2026-12-01)*: each part (a body, sized by SolidCraft's measure) is bound to
   a workshop or project line that fits it and allows its kind, changeable per part, or bought;
   boards are laid out with `mk-nest` (kerf, offcuts worth keeping), sheets in edge-to-edge strips;
   the meter is in the status bar; what is short goes on a shopping list in the fewest standard
   lengths or 4 x 8 sheets; "Keep this cut plan" writes `project/cutplan.json` and is the strip's
   "Lay out the cuts" step. *Then (2026-12-01)*: the plan in the project's system (an inch project
   cuts with a ⅛ in kerf and keeps 6 in offcuts, doc 08's numbers, and says `1 1/2" × 3 1/2"`); a
   price history per stock line (library schema 4: each price with its currency as written, where
   and when); the shopping list priced "about" from the last price paid for the same line, scaled by
   length or area, with totals per currency and what the stock used is worth; "On order" kept with
   the plan; "Bought" adds the line to the workshop with its price, written so quick-add reads it
   back. *Then (2026-12-02)*: how many to make; "Cut with", the workshop's saws, each with its
   typical kerf, laying the cuts out again; "We've cut it", which takes the boards and sheets used
   off the rack and puts each offcut kept on it as a line of one (D37's piece, for now); "Print the
   cut list", every board and sheet to scale as a PDF to print, compared byte for byte with a golden
   copy. *Not yet*: a supplier's price list (CSV), comparing places to buy, reading a pasted product
   link (D39), a sheet's offcuts, shaped parts. Turning parts on a sheet that has no grain was looked
   at and left: the strip layout gives the same count turned or not for parts of one size.
5. **Joinery v1** (doc 14 P3, next, PM direction 2026-12-02): butt, dado, rabbet, pocket screw,
   dowel and cam lock between parts, with the cut list and stock following.
4. Typed custom fields and templates; CSV in and out; QR labels for locations.

Decisions:

- **D37** (accepted 2026-12-02): the record is three layers (kind, stock line, piece), the kind
  mapping onto a SolidCraft material so mass and the bill of materials come free.
- **D38** (accepted 2026-12-02): the starter catalogue shows sizes in the project's own system first,
  with the other system alongside (replacing doc 04 §4.7's metric-first).
- **D39** (accepted 2026-12-02): product images and prices are read from a product link the maker
  pastes (that page only; nothing is looked up unasked); a material so unique no supplier sells it
  has every detail and photo added by the maker, and those records are kept, to be shared later.
- Still open, and only if code is reused: InvenTree is MIT as its schema states (to be confirmed
  before any reuse); the others are read for ideas only. Nothing has been reused.

## Sources (read 2026-11-29)

- Kojo purchasing: <https://www.usekojo.com/solutions/purchasing>
- InvenTree parts, attachments, parameters, stock: <https://docs.inventree.org/en/stable/part/>,
  <https://docs.inventree.org/en/latest/concepts/attachments/>,
  <https://docs.inventree.org/en/latest/concepts/parameters/>, <https://docs.inventree.org/en/latest/stock/>
- Homebox: <https://hay-kot.github.io/homebox>, <https://raw.githubusercontent.com/sysadminsmedia/homebox/main/README.md>
- Sortly: <https://www.sortly.com/features/custom-fields/>, <https://www.sortly.com/inventory-system/>
- PartsBox: <https://partsbox.com/users-guide.html>, <https://partsbox.com/configurable-custom-fields.html>
- Katana: <https://support.katanamrp.com/en/articles/5967037-what-are-items>
- OpenCutList (community answers): <https://forums.sketchup.com/t/opencutlist-cutting-diagram-for-hardwood/345889>,
  <https://forums.sketchup.com/t/material-finish-and-opencutlist/304247>
- Fabric stash: <https://apps.apple.com/us/app/sewganizer/id6754798528>,
  <https://mementodatabase.com/posts/categories/home-and-hobbies/fabric-stash/>,
  <https://craftybase.com/blog/how-to-track-fabric-inventory>
- OpenPrintTag: <https://help.prusa3d.com/article/openprinttag_978161>
- Kept (read 2026-12-02: README, LICENSE, features page; its data-model page not read, so its exact
  item fields are unconfirmed): <https://github.com/keptinventory/kept>,
  <https://keptinventory.info/users/features/>
- Wood: <https://zenodo.org/records/18262736/latest>, <https://tropix.cirad.fr/en>
