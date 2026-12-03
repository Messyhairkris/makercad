//! Stock & Cut, first slice (doc 08 §8.1 to §8.4 and §8.7; doc 20 §20.11 step 3): every part of
//! the design gets the stock line it is cut from, the cuts are laid out on the boards and sheets
//! there are, and what is short goes on a shopping list.
//!
//! - **The parts** are the design's bodies, sized by SolidCraft's own `inspect.measure` (the box
//!   around each, thinnest side first). A part is taken as a straight board or a flat panel:
//!   shaped parts are cut from their box.
//! - **The stock** is the workshop's lines that are on hand and the project's own lines, both as
//!   quick-add read them: boards (a section and a length) and sheets (a thickness and two sides).
//! - **Binding** (doc 08 §8.1): a part fits a board when its section fits the board's (exactly,
//!   or by ripping it narrower) and it is no longer than the board; it fits a sheet when it is the
//!   sheet's thickness and lies inside it. A part said to be of a kind only takes stock of that
//!   kind. The person can choose another fitting line, or "buy it".
//! - **Layout** (doc 08 §8.3): boards with `mk-nest` (first fit longest first, and a search for
//!   fewer boards when there are few pieces), the saw's kerf counted and offcuts long enough to
//!   keep kept ([`Rules`]); sheets in strips ripped the length of the sheet and cut across (every
//!   cut edge to edge, as a circular saw makes them). Part lengths run along the grain: parts are
//!   not turned.
//! - **Buying** (doc 08 §8.7): what does not fit what there is, in the fewest standard lengths
//!   (8, 10 or 12 ft) or 4 x 8 ft sheets that hold it.
//! - **Money** (doc 20 §20.9): what the stock used is worth, and what buying costs, from the last
//!   price paid for the same line, scaled by length or area and said to be "about"; a thing to
//!   buy can be marked on order, and bought (it then joins the workshop with its price).
//! - **The budget** (doc 08 §8.2; doc 04 §4.5) is asked here, where the cost is: what is to buy
//!   against the project's budget (what is already on the rack costs nothing more), "most of it"
//!   past 80%, "over by" past it, said on the page only.
//! - **Words** are in the project's measuring system (D34): `1 1/2" × 3 1/2"` in an inch project,
//!   "38.1 × 88.9 mm" in a metric one.

use std::collections::{BTreeMap, BTreeSet};

use egui::{vec2, Align, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense, Stroke, Ui};
use mk_inventory::library::Material as Line;
use mk_inventory::quickadd::{quick_add, Item, Kind as Form};
use mk_units::system::{show as show_length, System};
use serde_json::{json, Value};

use crate::hatch;
use crate::materials;
use crate::money::{self, Money};
use crate::quest_screen::{accent_button, card, muted, plain_button};
use crate::theme::{self, Palette};
use mk_project::project::Budget;

/// The saw and the keepers, in the project's measuring system (doc 08 §8.4, §8.6): a circular
/// saw's kerf, until each cut knows its tool, and the shortest offcut worth putting back on the
/// rack. In inches they are doc 08's own ⅛ inch and 6 inches; in millimetres, 3.2 and 150.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub system: System,
    pub kerf_mm: f64,
    pub usable_mm: f64,
}

impl Rules {
    /// The rules a project in `system` cuts by.
    pub fn for_system(system: System) -> Self {
        match system {
            System::Metric => Self {
                system,
                kerf_mm: 3.2,
                usable_mm: 150.0,
            },
            System::Imperial => Self {
                system,
                kerf_mm: 25.4 / 8.0,
                usable_mm: 6.0 * 25.4,
            },
        }
    }

    /// One length with its unit: "914.4 mm", `36"`.
    pub fn len(&self, mm: f64) -> String {
        show_length(mm, self.system)
    }

    /// Sizes side by side: "38.1 × 88.9 × 838.2 mm", `1 1/2" × 3 1/2" × 33"`.
    pub fn sizes(&self, sizes: &[f64]) -> String {
        match self.system {
            System::Metric => format!(
                "{} mm",
                sizes
                    .iter()
                    .map(|v| mm(*v))
                    .collect::<Vec<_>>()
                    .join(" \u{d7} ")
            ),
            System::Imperial => sizes
                .iter()
                .map(|v| show_length(*v, System::Imperial))
                .collect::<Vec<_>>()
                .join(" \u{d7} "),
        }
    }
}

/// How far a part's section may be from a board's and still be cut from it as it is (mm).
pub const SECTION_MM: f64 = 1.0;
/// How far a part's thickness may be from a sheet's (mm): "3/4 ply" is 18 to 19 mm.
pub const SHEET_MM: f64 = 1.5;
/// The board lengths a supplier sells (mm, words).
pub const BUY_LENGTHS: [(f64, &str); 3] = [(2438.4, "8 ft"), (3048.0, "10 ft"), (3657.6, "12 ft")];
/// The sheet a supplier sells (mm, the shorter side first).
pub const BUY_SHEET: (f64, f64) = (1220.0, 2440.0);
/// Where the kept plan lives in the project file.
pub const PLAN_ENTRY: &str = "project/cutplan.json";

// ---- the parts ----

/// One part of the design, as it is cut.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// The body's name in the design.
    pub name: String,
    /// Its box (mm): thickness, width, length.
    pub size: [f64; 3],
    /// The material SolidCraft has it as ("Pine"; SolidCraft's default when none was said).
    pub material: String,
}

impl Part {
    /// The catalogue kind the part was said to be, if any.
    pub fn kind(&self) -> Option<&'static materials::Kind> {
        materials::kind(&self.material)
    }

    /// Its size as a person reads it: "38.1 × 88.9 × 838.2 mm", `1 1/2" × 3 1/2" × 33"`.
    pub fn words(&self, rules: &Rules) -> String {
        rules.sizes(&self.size)
    }
}

/// A length in whole millimetres, or to a tenth when it has one ("19.1").
fn mm(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// The parts in SolidCraft's `inspect.measure` answer: each body's box, thinnest side first. A
/// body with no extent (a sheet body, a point) is not a part to cut.
pub fn parts_from_measure(measured: &Value) -> Vec<Part> {
    let Some(bodies) = measured.get("bodies").and_then(Value::as_array) else {
        return Vec::new();
    };
    bodies
        .iter()
        .filter_map(|b| {
            let name = b.get("name")?.as_str()?.to_string();
            let corner = |k: &str| -> Option<[f64; 3]> {
                let a = b.get("bbox")?.get(k)?.as_array()?;
                Some([
                    a.first()?.as_f64()?,
                    a.get(1)?.as_f64()?,
                    a.get(2)?.as_f64()?,
                ])
            };
            let (lo, hi) = (corner("min")?, corner("max")?);
            let mut size = [0, 1, 2].map(|i| (hi[i] - lo[i]).abs());
            size.sort_by(f64::total_cmp);
            if size[0] < 0.01 {
                return None;
            }
            let material = b
                .get("material")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            Some(Part {
                name,
                size,
                material,
            })
        })
        .collect()
}

// ---- the stock ----

/// What a stock line is, for cutting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Boards: the section (thinner side first) and each board's length (mm).
    Board { section: (f64, f64), length: f64 },
    /// Sheets: the thickness and the sides (shorter first) (mm).
    Sheet { thickness: f64, sides: (f64, f64) },
}

/// One stock line parts can be cut from.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    /// "w12" for the workshop's line 12, "p0" for the project's first line.
    pub key: String,
    /// The catalogue kind ("Pine"), "" when not known.
    pub kind_name: String,
    /// The material word as it was typed ("pine"), for the words.
    pub material: String,
    pub shape: Shape,
    /// How many boards or sheets.
    pub qty: u32,
    /// Whether it is the workshop's (else the project's own).
    pub workshop: bool,
    /// What one board or sheet of it cost last, when said.
    pub price: Option<Money>,
}

impl Source {
    /// The stuff, in words: the kind's name, else the word typed, else "stock".
    fn stuff(&self) -> String {
        if !self.kind_name.is_empty() {
            self.kind_name.to_lowercase()
        } else if !self.material.is_empty() {
            self.material.clone()
        } else {
            "stock".to_string()
        }
    }

    /// One board or sheet of it: "pine board 38 × 89 mm, 914.4 mm long", `pine board 1 1/2" ×
    /// 3 1/2", 36" long`.
    pub fn one(&self, rules: &Rules) -> String {
        match self.shape {
            Shape::Board {
                section: (a, b),
                length,
            } => format!(
                "{} board {}, {} long",
                self.stuff(),
                rules.sizes(&[a, b]),
                rules.len(length)
            ),
            Shape::Sheet {
                thickness,
                sides: (a, b),
            } => format!(
                "{} sheet {}, {}",
                self.stuff(),
                rules.len(thickness),
                rules.sizes(&[a, b])
            ),
        }
    }

    /// "board"/"boards" or "sheet"/"sheets", for `n`.
    pub fn unit(&self, n: usize) -> &'static str {
        match (self.shape, n == 1) {
            (Shape::Board { .. }, true) => "board",
            (Shape::Board { .. }, false) => "boards",
            (Shape::Sheet { .. }, true) => "sheet",
            (Shape::Sheet { .. }, false) => "sheets",
        }
    }

    /// The colour its parts are drawn in: the kind's, else wood.
    fn colour(&self) -> egui::Color32 {
        materials::kind(&self.kind_name).map_or(theme::WOOD, |k| theme::material_swatch(k.color))
    }

    /// The hatch its parts are drawn with (S3.13): the kind's; a board of no known kind is drawn
    /// as wood, like its colour, and a sheet of none plain.
    fn hatch(&self) -> hatch::Hatch {
        match (materials::kind(&self.kind_name), self.shape) {
            (Some(k), _) => hatch::of(Some(k)),
            (None, Shape::Board { .. }) => hatch::Hatch::Grain,
            (None, Shape::Sheet { .. }) => hatch::Hatch::Plain,
        }
    }
}

/// A quick-add line's shape, when it gave the sizes a cut needs.
fn shape_of(item: &Item) -> Option<Shape> {
    let order = |a: f64, b: f64| if a <= b { (a, b) } else { (b, a) };
    match item.kind {
        Form::Board => {
            let (a, b) = item.section_mm?;
            Some(Shape::Board {
                section: order(a, b),
                length: item.length_mm?,
            })
        }
        Form::Sheet => {
            let (a, b) = item.sheet_mm?;
            Some(Shape::Sheet {
                thickness: item.thickness_mm?,
                sides: order(a, b),
            })
        }
        Form::Other => None,
    }
}

/// The stock to cut from: the workshop's lines that are on hand, then the project's own lines
/// (typed, with how many). Lines without the sizes a cut needs are left out.
pub fn sources(workshop: &[Line], project: &[(String, u32)]) -> Vec<Source> {
    let mut out = Vec::new();
    for m in workshop.iter().filter(|m| m.on_hand && m.item.qty > 0) {
        let Some(shape) = shape_of(&m.item) else {
            continue;
        };
        let kind_name = if m.kind_name.is_empty() {
            materials::guess(&m.item.material).map_or("", |k| k.name)
        } else {
            &m.kind_name
        };
        out.push(Source {
            key: format!("w{}", m.id),
            kind_name: kind_name.to_string(),
            material: m.item.material.clone(),
            shape,
            qty: m.item.qty,
            workshop: true,
            price: m.last_price().map(|p| Money {
                amount: p.each,
                currency: p.currency.clone(),
            }),
        });
    }
    for (i, (said, qty)) in project.iter().enumerate() {
        let item = quick_add(said);
        let Some(shape) = shape_of(&item) else {
            continue;
        };
        if *qty == 0 {
            continue;
        }
        out.push(Source {
            key: format!("p{i}"),
            kind_name: materials::guess(&item.material)
                .map_or("", |k| k.name)
                .to_string(),
            material: item.material.clone(),
            shape,
            qty: *qty,
            workshop: false,
            price: None,
        });
    }
    out
}

/// How a part comes from a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// As it is: only cut to length (and, from a sheet, to width).
    Exact,
    /// Ripped narrower or thinner first.
    Rip,
}

/// Whether `part` can be cut from `source`, and how (sizes only: the kind is [`choose`]'s).
pub fn fit(part: &Part, source: &Source) -> Option<Fit> {
    let [t, w, l] = part.size;
    match source.shape {
        Shape::Board {
            section: (a, b),
            length,
        } => {
            if l > length + 1e-6 || t > a + SECTION_MM || w > b + SECTION_MM {
                return None;
            }
            Some(
                if (a - t).abs() <= SECTION_MM && (b - w).abs() <= SECTION_MM {
                    Fit::Exact
                } else {
                    Fit::Rip
                },
            )
        }
        Shape::Sheet {
            thickness,
            sides: (a, b),
        } => ((t - thickness).abs() <= SHEET_MM && w <= a + 1e-6 && l <= b + 1e-6)
            .then_some(Fit::Exact),
    }
}

/// Whether a part said to be of a kind can take this line: the same kind, or a line whose kind
/// is not known. A part of SolidCraft's default material takes any.
fn kind_allows(part: &Part, source: &Source) -> bool {
    match part.kind() {
        Some(kind) => source.kind_name.is_empty() || source.kind_name == kind.name,
        None => true,
    }
}

/// The line a part is cut from when nobody has said (doc 08 §8.1's auto-binder): of the lines
/// that fit and allow its kind, the same kind first, then an exact fit, then the first listed.
pub fn choose(part: &Part, sources: &[Source]) -> Option<usize> {
    sources
        .iter()
        .enumerate()
        .filter(|(_, s)| kind_allows(part, s))
        .filter_map(|(i, s)| {
            let how = fit(part, s)?;
            let same = part.kind().is_some_and(|k| k.name == s.kind_name);
            Some((u8::from(!same) * 2 + u8::from(how == Fit::Rip), i))
        })
        .min()
        .map(|(_, i)| i)
}

/// What the person said a part is cut from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Whatever fits best ([`choose`]).
    Auto,
    /// This line (its key).
    From(String),
    /// None of them: buy it.
    Buy,
}

// ---- the layout ----

/// One piece cut from a board or sheet (mm): along its length from one end, and across.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub part: String,
    pub at: f64,
    pub across: f64,
    pub length: f64,
    pub width: f64,
}

/// One board or sheet, and what is cut from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Its length and width (mm); a board's width is its section's wider side.
    pub length: f64,
    pub width: f64,
    pub cuts: Vec<Cut>,
    /// A board's offcut at the far end (mm); a sheet's are its `spares`.
    pub offcut: f64,
    /// Whether that offcut is long enough to keep.
    pub kept: bool,
    /// A sheet's offcuts worth keeping ([`sheet_spares`]); none on a board.
    pub spares: Vec<Spare>,
}

/// A sheet's offcut worth keeping (mm): where it starts along the sheet and across it, and how
/// long and wide it is, as a [`Cut`] is placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spare {
    pub at: f64,
    pub across: f64,
    pub length: f64,
    pub width: f64,
}

/// What is left of a sheet laid out in strips ([`strips`]) that is worth keeping: the band beside
/// the last strip, the sheet's whole length, and the rest of each strip past its last part, each
/// kept when both its sides are at least `usable` (the length a board's offcut is kept at, doc 08
/// §8.4, used for both sides of a sheet's: not sourced to a standard, a starting value). What the
/// saw takes is left out: the strips' and the parts' kerfs are already in where they start.
fn sheet_spares(sheet: (f64, f64), rows: &[Strip], next: f64, usable: f64) -> Vec<Spare> {
    let (side, long) = sheet;
    let keeps = |length: f64, width: f64| length + 1e-6 >= usable && width + 1e-6 >= usable;
    let mut out = Vec::new();
    if keeps(long, side - next) {
        out.push(Spare {
            at: 0.0,
            across: next,
            length: long,
            width: side - next,
        });
    }
    for row in rows {
        if keeps(long - row.used, row.width) {
            out.push(Spare {
                at: row.used,
                across: row.across,
                length: long - row.used,
                width: row.width,
            });
        }
    }
    out
}

/// How one line is used.
#[derive(Clone, Debug, PartialEq)]
pub struct Use {
    /// The line (an index into the sources).
    pub source: usize,
    /// The boards or sheets cut, each with its cuts.
    pub pieces: Vec<Piece>,
    /// How many there are.
    pub of: u32,
    /// What is lost (0 to 1): kerf and offcuts too short to keep (boards); what is not a part
    /// (sheets).
    pub waste: f64,
    /// Offcuts worth keeping (mm), longest first.
    pub keep: Vec<f64>,
    /// Parts that went to this line but did not fit on what there is.
    pub short: Vec<String>,
}

/// Something to buy.
#[derive(Clone, Debug, PartialEq)]
pub struct Buy {
    pub qty: usize,
    /// One of it: "pine board 38 × 89 mm, 8 ft".
    pub what: String,
    /// For which parts.
    pub parts: Vec<String>,
    /// The stock line it is more of (an index into the sources), when it is.
    pub like: Option<usize>,
    /// What one of it is (mm): a board's length, or a sheet's sides; None for a part with no
    /// stock like it.
    pub size: Option<Bought>,
    /// About what one costs, from the last price paid for the line it is like.
    pub each: Option<Money>,
}

/// The size of one thing bought (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bought {
    Board { length: f64 },
    Sheet { sides: (f64, f64) },
}

/// The cut plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub parts: Vec<Part>,
    /// Each part's line (an index into the sources), None when it is bought.
    pub from: Vec<Option<usize>>,
    pub uses: Vec<Use>,
    pub buy: Vec<Buy>,
}

/// The cut plan for `parts` from `sources`, with what the person chose, by `rules`.
pub fn plan(
    parts: Vec<Part>,
    sources: &[Source],
    choices: &BTreeMap<String, Choice>,
    rules: &Rules,
) -> Plan {
    let from: Vec<Option<usize>> = parts
        .iter()
        .map(
            |part| match choices.get(&part.name).unwrap_or(&Choice::Auto) {
                Choice::Buy => None,
                Choice::From(key) => sources
                    .iter()
                    .position(|s| &s.key == key && fit(part, s).is_some())
                    .or_else(|| choose(part, sources)),
                Choice::Auto => choose(part, sources),
            },
        )
        .collect();
    let mut uses = Vec::new();
    let mut buy = Vec::new();
    for (index, source) in sources.iter().enumerate() {
        let mine: Vec<&Part> = parts
            .iter()
            .zip(&from)
            .filter(|(_, f)| **f == Some(index))
            .map(|(p, _)| p)
            .collect();
        if mine.is_empty() {
            continue;
        }
        let used = lay_out(source, &mine, Some(source.qty), rules);
        if !used.short.is_empty() {
            let short: Vec<&Part> = mine
                .iter()
                .copied()
                .filter(|p| used.short.contains(&p.name))
                .collect();
            buy.extend(to_buy(index, source, &short, rules));
        }
        uses.push(Use {
            source: index,
            ..used
        });
    }
    // Parts with no line: grouped by what they are.
    let mut loose: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (part, _) in parts.iter().zip(&from).filter(|(_, f)| f.is_none()) {
        let stuff = part
            .kind()
            .map_or("stock".to_string(), |k| k.name.to_lowercase());
        loose
            .entry(format!("{stuff} for a part {}", part.words(rules)))
            .or_default()
            .push(part.name.clone());
    }
    for (what, names) in loose {
        buy.push(Buy {
            qty: names.len(),
            what,
            parts: names,
            like: None,
            size: None,
            each: None,
        });
    }
    for b in buy.iter_mut() {
        b.each = estimate(b, sources);
    }
    Plan {
        parts,
        from,
        uses,
        buy,
    }
}

/// Lays `parts` out on `count` of `source`'s boards or sheets (None: as many as it takes).
fn lay_out(source: &Source, parts: &[&Part], count: Option<u32>, rules: &Rules) -> Use {
    let kerf = rules.kerf_mm;
    let n = count.unwrap_or(parts.len() as u32);
    match source.shape {
        Shape::Board {
            section: (_, wide),
            length,
        } => {
            let stock: Vec<mk_nest::Stock> = (0..n)
                .map(|i| mk_nest::Stock {
                    id: i.to_string(),
                    length,
                })
                .collect();
            let wanted: Vec<mk_nest::Part> = parts
                .iter()
                .map(|p| mk_nest::Part {
                    id: p.name.clone(),
                    length: p.size[2],
                    qty: 1,
                })
                .collect();
            let laid = mk_nest::lay_out(&stock, &wanted, kerf, rules.usable_mm);
            let long = |name: &str| {
                parts
                    .iter()
                    .find(|p| p.name == name)
                    .map_or(0.0, |p| p.size[2])
            };
            let pieces = laid
                .boards
                .iter()
                .map(|b| {
                    let mut at = 0.0;
                    let cuts = b
                        .cuts
                        .iter()
                        .map(|name| {
                            let l = long(name);
                            let cut = Cut {
                                part: name.clone(),
                                at,
                                across: 0.0,
                                length: l,
                                width: wide,
                            };
                            at += l;
                            at += kerf.min(length - at).max(0.0);
                            cut
                        })
                        .collect();
                    Piece {
                        length,
                        width: wide,
                        cuts,
                        offcut: b.offcut,
                        kept: b.offcut >= rules.usable_mm,
                        spares: Vec::new(),
                    }
                })
                .collect();
            Use {
                source: 0,
                pieces,
                of: n,
                waste: if laid.boards_length > 0.0 {
                    laid.true_waste / laid.boards_length
                } else {
                    0.0
                },
                keep: laid.usable_offcuts,
                short: laid.unplaced,
            }
        }
        Shape::Sheet { sides: (a, b), .. } => {
            let (pieces, short) = strips((a, b), n as usize, parts, kerf, rules.usable_mm);
            // True waste (doc 08 §8.4): neither a part nor an offcut worth keeping.
            let area: f64 = pieces
                .iter()
                .flat_map(|s| &s.cuts)
                .map(|c| c.length * c.width)
                .sum::<f64>()
                + pieces
                    .iter()
                    .flat_map(|s| &s.spares)
                    .map(|k| k.length * k.width)
                    .sum::<f64>();
            let total = pieces.len() as f64 * a * b;
            Use {
                source: 0,
                pieces,
                of: n,
                waste: if total > 0.0 {
                    (1.0 - area / total).max(0.0)
                } else {
                    0.0
                },
                keep: Vec::new(),
                short,
            }
        }
    }
}

/// A strip ripped the length of a sheet: where it is across, how wide, how much is cut from it.
struct Strip {
    across: f64,
    width: f64,
    used: f64,
}

/// Sheet layout: widest parts first; each into the first strip it fits (as wide or wider, room
/// left along it), else a new strip on the first sheet with room across, else a new sheet. Each
/// sheet then says what is left on it worth keeping ([`sheet_spares`], `usable`).
fn strips(
    sheet: (f64, f64),
    count: usize,
    parts: &[&Part],
    kerf: f64,
    usable: f64,
) -> (Vec<Piece>, Vec<String>) {
    let (side, long) = sheet;
    let mut order: Vec<&Part> = parts.to_vec();
    order.sort_by(|p, q| {
        q.size[1]
            .total_cmp(&p.size[1])
            .then(q.size[2].total_cmp(&p.size[2]))
    });
    let mut sheets: Vec<(Piece, Vec<Strip>, f64)> = Vec::new();
    let mut short = Vec::new();
    for part in order {
        let (w, l) = (part.size[1], part.size[2]);
        if w > side + 1e-6 || l > long + 1e-6 {
            short.push(part.name.clone());
            continue;
        }
        let cut = |at: f64, across: f64| Cut {
            part: part.name.clone(),
            at,
            across,
            length: l,
            width: w,
        };
        let mut placed = false;
        'sheets: for (piece, rows, next) in sheets.iter_mut() {
            for row in rows.iter_mut() {
                if w <= row.width + 1e-6 && row.used + l <= long + 1e-6 {
                    piece.cuts.push(cut(row.used, row.across));
                    row.used = (row.used + l + kerf).min(long);
                    placed = true;
                    break 'sheets;
                }
            }
            if *next + w <= side + 1e-6 {
                piece.cuts.push(cut(0.0, *next));
                rows.push(Strip {
                    across: *next,
                    width: w,
                    used: (l + kerf).min(long),
                });
                *next = (*next + w + kerf).min(side);
                placed = true;
                break;
            }
        }
        if !placed && sheets.len() < count {
            sheets.push((
                Piece {
                    length: long,
                    width: side,
                    cuts: vec![cut(0.0, 0.0)],
                    offcut: 0.0,
                    kept: false,
                    spares: Vec::new(),
                },
                vec![Strip {
                    across: 0.0,
                    width: w,
                    used: (l + kerf).min(long),
                }],
                (w + kerf).min(side),
            ));
            placed = true;
        }
        if !placed {
            short.push(part.name.clone());
        }
    }
    let pieces = sheets
        .into_iter()
        .map(|(mut piece, rows, next)| {
            piece.spares = sheet_spares(sheet, &rows, next, usable);
            piece
        })
        .collect();
    (pieces, short)
}

/// What to buy for the parts that did not fit on `source`: the same stuff, in the fewest
/// standard boards (the least length, then the fewest) or 4 x 8 ft sheets.
fn to_buy(index: usize, source: &Source, short: &[&Part], rules: &Rules) -> Vec<Buy> {
    let names: Vec<String> = short.iter().map(|p| p.name.clone()).collect();
    match source.shape {
        Shape::Board { section, .. } => {
            let best = BUY_LENGTHS
                .iter()
                .filter_map(|&(length, words)| {
                    let sold = Source {
                        shape: Shape::Board { section, length },
                        ..source.clone()
                    };
                    let laid = lay_out(&sold, short, None, rules);
                    let n = laid.pieces.len();
                    laid.short
                        .is_empty()
                        .then_some((n as f64 * length, n, words, length))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            match best {
                Some((_, qty, words, length)) => vec![Buy {
                    qty,
                    what: format!(
                        "{} board {}, {words}",
                        source.stuff(),
                        rules.sizes(&[section.0, section.1])
                    ),
                    parts: names,
                    like: Some(index),
                    size: Some(Bought::Board { length }),
                    each: None,
                }],
                None => vec![Buy {
                    qty: short.len(),
                    what: format!(
                        "{} longer than a 12 ft board: glue it up, or change the part",
                        source.stuff()
                    ),
                    parts: names,
                    like: Some(index),
                    size: None,
                    each: None,
                }],
            }
        }
        Shape::Sheet { thickness, .. } => {
            let sold = Source {
                shape: Shape::Sheet {
                    thickness,
                    sides: BUY_SHEET,
                },
                ..source.clone()
            };
            let laid = lay_out(&sold, short, None, rules);
            let mut out = Vec::new();
            if !laid.pieces.is_empty() {
                let sides = match rules.system {
                    System::Metric => "1220 \u{d7} 2440 mm (4 \u{d7} 8 ft)".to_string(),
                    System::Imperial => "4 \u{d7} 8 ft".to_string(),
                };
                out.push(Buy {
                    qty: laid.pieces.len(),
                    what: format!("{} sheet {}, {sides}", source.stuff(), rules.len(thickness)),
                    parts: names
                        .iter()
                        .filter(|n| !laid.short.contains(n))
                        .cloned()
                        .collect(),
                    like: Some(index),
                    size: Some(Bought::Sheet { sides: BUY_SHEET }),
                    each: None,
                });
            }
            if !laid.short.is_empty() {
                out.push(Buy {
                    qty: laid.short.len(),
                    what: format!("{} larger than a 4 \u{d7} 8 ft sheet", source.stuff()),
                    parts: laid.short,
                    like: Some(index),
                    size: None,
                    each: None,
                });
            }
            out
        }
    }
}

/// About what one of `b` costs: the last price paid for the line it is like, times its length
/// (a board) or its area (a sheet) over that line's. None when nothing like it has a price.
pub fn estimate(b: &Buy, sources: &[Source]) -> Option<Money> {
    let source = sources.get(b.like?)?;
    let paid = source.price.as_ref()?;
    let share = match (b.size?, source.shape) {
        (Bought::Board { length }, Shape::Board { length: had, .. }) => length / had,
        (Bought::Sheet { sides: (a, c) }, Shape::Sheet { sides: (x, y), .. }) => (a * c) / (x * y),
        _ => return None,
    };
    if share.is_finite() && share > 0.0 {
        Some(paid.times(share))
    } else {
        None
    }
}

impl Plan {
    /// About what buying all of it costs, one total per currency (empty when nothing has a
    /// price).
    pub fn to_spend(&self) -> Vec<Money> {
        let each: Vec<Money> = self
            .buy
            .iter()
            .filter_map(|b| b.each.as_ref().map(|m| m.times(b.qty as f64)))
            .collect();
        money::totals(&each)
    }

    /// What the stock this plan uses is worth, from what was paid for it.
    pub fn stock_worth(&self, sources: &[Source]) -> Vec<Money> {
        let each: Vec<Money> = self
            .uses
            .iter()
            .filter_map(|u| {
                let paid = sources.get(u.source)?.price.as_ref()?;
                Some(paid.times(u.pieces.len() as f64))
            })
            .collect();
        money::totals(&each)
    }

    /// The material meter's words (doc 08 §8.2), one line per stock line used: "pine board 38 ×
    /// 89 mm: 11 of 15 boards, waste 9%"; then what is short and what has no stock.
    pub fn meter(&self, sources: &[Source]) -> Vec<String> {
        let mut out: Vec<String> = self
            .uses
            .iter()
            .filter_map(|u| {
                let s = sources.get(u.source)?;
                let mut words = format!(
                    "{}: {} of {} {}, waste {:.0}%",
                    s.stuff(),
                    u.pieces.len(),
                    u.of,
                    s.unit(u.of as usize),
                    u.waste * 100.0
                );
                if !u.short.is_empty() {
                    words.push_str(&format!(
                        ", {} part{} short",
                        u.short.len(),
                        if u.short.len() == 1 { "" } else { "s" }
                    ));
                }
                Some(words)
            })
            .collect();
        let loose = self.from.iter().filter(|f| f.is_none()).count();
        if loose > 0 {
            out.push(format!(
                "no stock for {loose} part{}",
                if loose == 1 { "" } else { "s" }
            ));
        }
        out
    }

    /// The part names, sorted: what a kept plan is checked against.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.parts.iter().map(|p| p.name.clone()).collect();
        names.sort();
        names
    }
}

// ---- keeping the plan in the project ----

/// The kept plan as the project file has it: how many are made, each part and what it is cut
/// from, and what is on order.
pub fn plan_json(
    plan: &Plan,
    sources: &[Source],
    choices: &BTreeMap<String, Choice>,
    ordered: &BTreeSet<String>,
    copies: u32,
    saw: Option<&Saw>,
    done: Option<&Cutting>,
) -> Vec<u8> {
    let parts: Vec<Value> = plan
        .parts
        .iter()
        .zip(&plan.from)
        .map(|(part, from)| {
            let chosen = match choices.get(&part.name) {
                Some(Choice::Buy) => "buy".to_string(),
                Some(Choice::From(key)) => key.clone(),
                _ => "auto".to_string(),
            };
            json!({
                "part": part.name,
                "size_mm": part.size,
                "chosen": chosen,
                "from": from.and_then(|i| sources.get(i)).map(|s| s.key.clone()),
            })
        })
        .collect();
    let mut kept = json!({ "version": 1, "copies": copies, "parts": parts, "ordered": ordered });
    if let Some(saw) = saw {
        kept["saw"] = json!(saw.label);
        kept["kerf_mm"] = json!(saw.kerf_mm);
    }
    if let Some(done) = done {
        kept["cut"] = json!({
            "on": done.on,
            "boards": done.boards,
            "sheets": done.sheets,
            "own": done.own,
            "offcuts": done.offcuts,
        });
    }
    serde_json::to_vec_pretty(&kept).unwrap_or_default()
}

/// A kept plan, read back: what was chosen, the parts it was kept for (sorted), what is on
/// order, and how many are made (1 when the plan does not say).
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub choices: BTreeMap<String, Choice>,
    pub names: Vec<String>,
    pub ordered: BTreeSet<String>,
    pub copies: u32,
    /// The saw the cuts were laid out for (its name), when one was chosen.
    pub saw: Option<String>,
    /// What "We've cut it" did, when the parts were cut.
    pub cut: Option<Cutting>,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            choices: BTreeMap::new(),
            names: Vec::new(),
            ordered: BTreeSet::new(),
            copies: 1,
            saw: None,
            cut: None,
        }
    }
}

/// Reads a kept plan (nothing, from bytes that are not one).
pub fn read_plan(bytes: &[u8]) -> Kept {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return Kept::default();
    };
    let ordered = value["ordered"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect();
    let mut choices = BTreeMap::new();
    let mut names = Vec::new();
    for p in value["parts"].as_array().into_iter().flatten() {
        let Some(name) = p["part"].as_str() else {
            continue;
        };
        names.push(name.to_string());
        let choice = match p["chosen"].as_str().unwrap_or("auto") {
            "auto" => continue,
            "buy" => Choice::Buy,
            key => Choice::From(key.to_string()),
        };
        choices.insert(name.to_string(), choice);
    }
    names.sort();
    let copies = value["copies"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| (1..=MAX_COPIES).contains(n))
        .unwrap_or(1);
    let saw = value["saw"].as_str().map(String::from);
    let count = |key: &str| {
        value["cut"][key]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0)
    };
    let cut = value["cut"]["on"].as_str().map(|on| Cutting {
        on: on.to_string(),
        boards: count("boards"),
        sheets: count("sheets"),
        own: count("own"),
        offcuts: value["cut"]["offcuts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect(),
    });
    Kept {
        choices,
        names,
        ordered,
        copies,
        saw,
        cut,
    }
}

/// The most of one design a plan is made for.
pub const MAX_COPIES: u32 = 100;

/// What a cut with a saw of a kind (the taxonomy's id) takes away, typically (mm): the blade's
/// width with its set. `None` for a tool that is not a saw. Blades vary; these are the usual
/// ones, and the page says "about". (The taxonomy's panel saw is the wall-mounted machine, with
/// a table saw's blade.)
pub fn saw_kerf(kind: &str) -> Option<f64> {
    match kind {
        "table_saw" | "panel_saw" => Some(3.2),
        "miter_saw" => Some(2.8),
        "circular_saw" | "track_saw" => Some(2.4),
        "jigsaw" => Some(1.5),
        "hand_saw" => Some(1.3),
        "band_saw" | "hacksaw" => Some(1.0),
        "backsaw" => Some(0.8),
        "coping_saw" | "scroll_saw" => Some(0.6),
        _ => None,
    }
}

/// A saw in the workshop the cuts can be made with: what it is called, and its kerf (mm).
#[derive(Clone, Debug, PartialEq)]
pub struct Saw {
    pub label: String,
    pub kerf_mm: f64,
}

/// The saws among the workshop's tools that can be used (owned, shared or at the makerspace: not
/// one only wished for), each with its typical kerf, widest first (the one a cut list is usually
/// made for), named as the workshop names them.
pub fn saws(tools: &[mk_inventory::library::Tool]) -> Vec<Saw> {
    saws_named(
        tools
            .iter()
            .filter(|t| t.access != mk_inventory::taxonomy_data::Access::Wishlist)
            .map(|t| (t.kind.as_str(), t.label.as_str())),
    )
}

/// [`saws`] from each tool's (kind, name).
pub fn saws_named<'a>(tools: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Saw> {
    let mut saws: Vec<Saw> = tools
        .into_iter()
        .filter_map(|(kind, label)| {
            let kerf_mm = saw_kerf(kind)?;
            let label = if label.trim().is_empty() {
                mk_inventory::taxonomy::tool(kind)
                    .map_or_else(|| kind.replace('_', " "), |t| t.name.to_string())
            } else {
                label.trim().to_string()
            };
            Some(Saw { label, kerf_mm })
        })
        .collect();
    saws.sort_by(|a, b| {
        b.kerf_mm
            .total_cmp(&a.kerf_mm)
            .then_with(|| a.label.cmp(&b.label))
    });
    saws.dedup_by(|a, b| a.label == b.label);
    saws
}

/// `parts` `copies` times: the first as they are, each copy after it named for its number
/// ("Post 1 (2)"), with the choice made for the part unless the copy has one of its own.
pub fn repeated(
    parts: &[Part],
    copies: u32,
    choices: &BTreeMap<String, Choice>,
) -> (Vec<Part>, BTreeMap<String, Choice>) {
    let mut all = parts.to_vec();
    let mut chosen = choices.clone();
    for k in 2..=copies.max(1) {
        for part in parts {
            let name = format!("{} ({k})", part.name);
            if let Some(choice) = choices.get(&part.name) {
                chosen.entry(name.clone()).or_insert_with(|| choice.clone());
            }
            all.push(Part {
                name,
                ..part.clone()
            });
        }
    }
    (all, chosen)
}

/// How many to make, as typed: a whole number from 1 to [`MAX_COPIES`], else what to write.
pub fn copies_from(text: &str) -> Result<u32, String> {
    text.trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=MAX_COPIES).contains(n))
        .ok_or_else(|| format!("How many is a whole number from 1 to {MAX_COPIES}."))
}

// ---- the page ----

/// Stock & Cut while a design is open: the stock, the choices, the plan, and whether it was kept.
pub struct StockCut {
    /// The design's edit number the plan was made for (0: work it out again).
    pub stamp: u64,
    /// Which design it is for ([`crate::design::Design::id`]).
    pub design: u64,
    pub sources: Vec<Source>,
    pub choices: BTreeMap<String, Choice>,
    pub plan: Plan,
    /// The parts the plan was kept for (sorted), when it was.
    pub kept: Option<Vec<String>>,
    /// What to tell the person about the last thing done here.
    pub hint: Option<String>,
    /// The saw, the keepers and the measuring system the plan is in.
    pub rules: Rules,
    /// What is on order (each by its words on the shopping list).
    pub ordered: BTreeSet<String>,
    /// The budget as it is being typed, while it is being changed.
    pub budget_text: Option<String>,
    /// "Only what I have", while the budget is being changed.
    pub budget_only: bool,
    /// The design's own parts, once each; the plan's are these `copies` times.
    pub base: Vec<Part>,
    /// How many of the design are made (doc 05's "how many", asked where it counts).
    pub copies: u32,
    /// How many as it is being typed, while it is being changed.
    pub copies_text: Option<String>,
    /// The saws in the workshop, and the one the cuts are laid out for (`None`: a typical
    /// 1/8 in blade, the rules' own kerf).
    pub saws: Vec<Saw>,
    pub saw: Option<Saw>,
    /// What "We've cut it" did, once the parts are cut: the page then says so instead of laying
    /// the cuts out from what is left.
    pub done: Option<Cutting>,
    /// "We've cut it" asked, waiting for the yes.
    pub confirming: bool,
    /// The hardware the design's joints take, each kind and size with how many for one of the
    /// design ([`crate::design::Design::hardware`]).
    pub hardware: Vec<(String, usize)>,
    /// The design's joints, each with its instructions in a maker's words
    /// ([`crate::design::Design::joints`]).
    pub joints: Vec<crate::design::JointNote>,
}

impl StockCut {
    /// A plan for `parts` from `sources`, with what was chosen before, by `rules`.
    pub fn new(
        stamp: u64,
        parts: Vec<Part>,
        sources: Vec<Source>,
        choices: BTreeMap<String, Choice>,
        kept: Option<Vec<String>>,
        rules: Rules,
    ) -> Self {
        let plan = plan(parts.clone(), &sources, &choices, &rules);
        Self {
            stamp,
            design: 0,
            sources,
            choices,
            plan,
            kept,
            hint: None,
            rules,
            ordered: BTreeSet::new(),
            budget_text: None,
            budget_only: false,
            base: parts,
            copies: 1,
            copies_text: None,
            saws: Vec::new(),
            hardware: Vec::new(),
            joints: Vec::new(),
            saw: None,
            done: None,
            confirming: false,
        }
    }

    /// Lays the cuts out for `saw`'s kerf (`None`: the project's typical blade), at once.
    pub fn cut_with(&mut self, saw: Option<Saw>) {
        self.rules.kerf_mm = saw
            .as_ref()
            .map_or(Rules::for_system(self.rules.system).kerf_mm, |s| s.kerf_mm);
        self.saw = saw;
        self.replan();
    }

    /// Makes the plan for `copies` of the design (at least 1), and lays the cuts out again.
    pub fn set_copies(&mut self, copies: u32) {
        self.copies = copies.clamp(1, MAX_COPIES);
        self.replan();
    }

    /// Lays the cuts out again for the parts as many times as are made.
    fn replan(&mut self) {
        let (parts, choices) = repeated(&self.base, self.copies, &self.choices);
        self.plan = plan(parts, &self.sources, &choices, &self.rules);
    }

    /// The currency a budget typed without one is in: the first price on the rack's, else US
    /// dollars (the Quest's own default).
    pub fn currency(&self) -> String {
        self.sources
            .iter()
            .find_map(|s| s.price.as_ref())
            .map_or_else(|| "USD".to_string(), |m| money::code(&m.currency))
    }

    /// Changes what a part is cut from, and lays the cuts out again.
    pub fn choose(&mut self, part: &str, choice: Choice) {
        if choice == Choice::Auto {
            self.choices.remove(part);
        } else {
            self.choices.insert(part.to_string(), choice);
        }
        self.replan();
    }

    /// Whether the plan kept is for the parts the design has now.
    pub fn is_kept(&self) -> bool {
        self.kept.as_ref() == Some(&self.plan.names()) && !self.plan.parts.is_empty()
    }

    /// The bytes to keep in the project, and marks it kept.
    pub fn keep(&mut self) -> Vec<u8> {
        self.kept = Some(self.plan.names());
        plan_json(
            &self.plan,
            &self.sources,
            &self.choices,
            &self.ordered,
            self.copies,
            self.saw.as_ref(),
            self.done.as_ref(),
        )
    }

    /// Marks a thing to buy as on order, or not any more.
    pub fn order(&mut self, what: &str) {
        if !self.ordered.remove(what) {
            self.ordered.insert(what.to_string());
        }
    }
}

/// What the person did on the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CutAction {
    /// "Keep this cut plan".
    Keep,
    /// "Open My workshop" (to add stock).
    Workshop,
    /// "On order" on a thing to buy (its words): marks it, or unmarks it.
    Order(String),
    /// "Bought" on a thing to buy (its place on the list): it joins the workshop.
    Bought(usize),
    /// "Keep" on the budget: the new budget (None: no budget).
    Budget(Option<Budget>),
    /// "Yes, we've cut it": the boards and sheets used come off the workshop's rack and the
    /// offcuts kept go on it.
    Cut,
    /// "Lay it out again" after cutting (the design changed): the workshop is not changed back.
    Uncut,
    /// "Print the cut list": the plan as a PDF, opened to print.
    Print,
}

/// A budget as typed: "$150" (a cap), "Only what I have" (nothing new; spend only if needed), or
/// nothing (no budget). A number with no currency is in `currency`. An amount that is not one,
/// or a cap of nothing, is refused with what to write instead.
pub fn budget_from(text: &str, only: bool, currency: &str) -> Result<Option<Budget>, String> {
    if only {
        return Ok(Some(Budget {
            cap_minor: 0,
            currency: money::code(currency),
            spend_only_if_needed: true,
        }));
    }
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let Some(m) = money::read(text) else {
        return Err(format!(
            "\u{201c}{text}\u{201d} is not an amount: write it like {}150.",
            money::symbol(currency)
        ));
    };
    let cap_minor = (m.amount * 100.0).round() as u64;
    if cap_minor == 0 {
        return Err("A budget of nothing: tick \u{201c}Only what I have\u{201d} instead.".into());
    }
    let currency = if m.currency.is_empty() {
        money::code(currency)
    } else {
        money::code(&m.currency)
    };
    Ok(Some(Budget {
        cap_minor,
        currency,
        spend_only_if_needed: false,
    }))
}

/// A budget as it would be typed: "$150.00", or "" for "only what I have".
pub fn budget_text(b: &Budget) -> String {
    if b.spend_only_if_needed && b.cap_minor == 0 {
        String::new()
    } else {
        money::say(b.cap_minor as f64 / 100.0, &money::symbol(&b.currency))
    }
}

/// What the budget says about what is to buy (doc 08 §8.2: owned stock costs nothing more), and
/// whether it is over.
pub fn budget_words(b: &Budget, to_spend: &[Money], unpriced: bool) -> (String, bool) {
    let symbol = money::symbol(&b.currency);
    let spend: f64 = to_spend
        .iter()
        .filter(|m| money::same(&m.currency, &b.currency))
        .map(|m| m.amount)
        .sum();
    let elsewhere: Vec<String> = to_spend
        .iter()
        .filter(|m| !money::same(&m.currency, &b.currency))
        .map(|m| money::code(&m.currency))
        .collect();
    if !elsewhere.is_empty() && spend == 0.0 {
        return (
            format!(
                "The budget is in {}; the prices are in {}: they are not compared.",
                money::code(&b.currency),
                elsewhere.join(" and ")
            ),
            false,
        );
    }
    let unknown = if unpriced {
        " Some things to buy have no price yet."
    } else {
        ""
    };
    if b.spend_only_if_needed && b.cap_minor == 0 {
        return if spend > 0.0 {
            (
                format!(
                    "Only what you have: about {} more would be needed.{unknown}",
                    money::say(spend, &symbol)
                ),
                true,
            )
        } else if unpriced {
            (
                "Only what you have: some things would need buying, with no price yet.".to_string(),
                true,
            )
        } else {
            ("Only what you have: nothing to buy.".to_string(), false)
        };
    }
    let cap = b.cap_minor as f64 / 100.0;
    if spend < 0.005 {
        let cap = money::say(cap, &symbol);
        let words = if unpriced {
            format!("Budget: {cap}. What is to buy has no price yet.")
        } else {
            format!("Budget: {cap}, and nothing to buy.")
        };
        return (words, false);
    }
    let mut words = format!(
        "Budget: about {} to buy, of {}.",
        money::say(spend, &symbol),
        money::say(cap, &symbol)
    );
    let over = spend > cap;
    if over {
        words.push_str(&format!(
            " Over by about {}.",
            money::say(spend - cap, &symbol)
        ));
    } else if spend * 5.0 >= cap * 4.0 {
        words.push_str(" That is most of it.");
    }
    words.push_str(unknown);
    (words, over)
}

/// A stock line for the workshop, made from something bought: the words quick-add reads it from,
/// how many, its kind, and what one cost.
#[derive(Clone, Debug, PartialEq)]
pub struct NewLine {
    pub said: String,
    pub qty: u32,
    pub kind_name: String,
    pub each: Option<Money>,
}

/// The lumber names a bought board is written with, when its section is one of them.
const NOMINALS: [&str; 17] = [
    "1x2", "1x3", "1x4", "1x6", "1x8", "1x10", "1x12", "2x2", "2x3", "2x4", "2x6", "2x8", "2x10",
    "2x12", "4x4", "4x6", "6x6",
];

/// The lumber name a board's section is written with ("2x4"), when it has one.
fn nominal(section: (f64, f64)) -> Option<&'static str> {
    NOMINALS.iter().copied().find(|n| {
        mk_units::nominal_lumber(n)
            .is_some_and(|(a, c)| (a - section.0).abs() < 0.6 && (c - section.1).abs() < 0.6)
    })
}

/// What "We've cut it" did, kept with the plan: the day, how many boards and how many sheets came
/// off the workshop's rack and how many off the project's own stock (left as it is), and the
/// offcut lines it put on the rack.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cutting {
    pub on: String,
    pub boards: u32,
    pub sheets: u32,
    pub own: u32,
    pub offcuts: Vec<String>,
}

/// What cutting the plan does to the workshop.
#[derive(Clone, Debug, PartialEq)]
pub struct AfterCut {
    /// Each workshop line cut from: its id, and how many of it are left.
    pub left: Vec<(i64, u32)>,
    /// Each offcut kept, as a line of its own.
    pub offcuts: Vec<NewLine>,
    /// Boards and sheets used from the workshop's lines, and how many from the project's own.
    pub boards: u32,
    pub sheets: u32,
    pub own: u32,
}

/// How many boards and sheets, in words: "11 boards", "1 sheet", "2 boards and 1 sheet".
pub fn stock_words(boards: u32, sheets: u32) -> String {
    let many = |n: u32, one: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {one}s"),
    };
    match (boards, sheets) {
        (0, 0) => "nothing".into(),
        (b, 0) => many(b, "board"),
        (0, s) => many(s, "sheet"),
        (b, s) => format!("{} and {}", many(b, "board"), many(s, "sheet")),
    }
}

/// What "We've cut it" will do, said before the yes.
pub fn cut_words(after: &AfterCut) -> String {
    let mut said = format!(
        "This takes {} off your workshop's rack",
        stock_words(after.boards, after.sheets)
    );
    let lines: Vec<&str> = after.offcuts.iter().map(|l| l.said.as_str()).collect();
    match lines.len() {
        0 => said.push('.'),
        1 => said.push_str(&format!(" and puts 1 offcut on it: {}.", lines[0])),
        n => said.push_str(&format!(
            " and puts {n} offcuts on it: {}.",
            lines.join("; ")
        )),
    }
    if after.own > 0 {
        said.push_str(&format!(
            " The project's own stock is left as it is ({} used from it).",
            after.own
        ));
    }
    said
}

/// What was cut, said after: "Cut on 2026-12-02: 11 boards came off your rack, and 3 offcuts went
/// on it."
pub fn done_words(done: &Cutting) -> String {
    let offcuts = match done.offcuts.len() {
        0 => String::new(),
        1 => ", and 1 offcut went on it".into(),
        n => format!(", and {n} offcuts went on it"),
    };
    format!(
        "Cut on {}: {} came off your rack{offcuts}.",
        done.on,
        stock_words(done.boards, done.sheets)
    )
}

/// What "We've cut it" does to the workshop for `plan`: every board or sheet cut from comes off
/// its line, and every offcut long enough to keep becomes a line of its own (one each, its
/// length in the project's `system` where quick-add reads that back). The project's own lines
/// are counted but left as they are.
pub fn after_cut(plan: &Plan, sources: &[Source], system: System) -> AfterCut {
    let mut out = AfterCut {
        left: Vec::new(),
        offcuts: Vec::new(),
        boards: 0,
        sheets: 0,
        own: 0,
    };
    for u in &plan.uses {
        let Some(source) = sources.get(u.source) else {
            continue;
        };
        let n = u.pieces.iter().filter(|p| !p.cuts.is_empty()).count() as u32;
        if n == 0 {
            continue;
        }
        match source
            .key
            .strip_prefix('w')
            .and_then(|id| id.parse::<i64>().ok())
        {
            Some(id) if source.workshop => {
                out.left.push((id, source.qty.saturating_sub(n)));
                match source.shape {
                    Shape::Board { .. } => out.boards += n,
                    Shape::Sheet { .. } => out.sheets += n,
                }
            }
            _ => out.own += n,
        }
        match source.shape {
            Shape::Board { section, .. } => out.offcuts.extend(
                u.keep
                    .iter()
                    .filter_map(|&mm| offcut_line(source, section, mm, system)),
            ),
            Shape::Sheet { thickness, .. } => out.offcuts.extend(
                u.pieces
                    .iter()
                    .flat_map(|p| &p.spares)
                    .filter_map(|k| sheet_offcut_line(source, thickness, k, system)),
            ),
        }
    }
    out
}

/// A sheet's offcut ([`Spare`]) as a workshop line of its own: "1 sheet 18mm birch plywood 280 x
/// 1876 mm", or `1 sheet 3/4" birch plywood 11 x 73 7/8 in` in an inch project, its sides rounded
/// down (`sheet_sides::write_sides`) so it is never said to be bigger than it is. The thickness
/// is written in inches only when a sixteenth says it to within 0.01 mm (a 3/4 in sheet, 19.05
/// mm), else in millimetres (a 19 mm sheet stays 19mm), so the piece fits what the sheet fitted. None when quick-add would not read it back as that piece
/// (a material quick-add has no sheet word for).
fn sheet_offcut_line(
    source: &Source,
    thickness: f64,
    k: &Spare,
    system: System,
) -> Option<NewLine> {
    use mk_inventory::sheet_sides::{read_sides, write_sides, Sides};
    let metric = system == System::Metric;
    let sides = Sides {
        short_mm: k.width.min(k.length),
        long_mm: k.width.max(k.length),
    };
    let written = write_sides(sides, metric);
    let want = read_sides(&written)?;
    let sixteenths = (thickness / 25.4 * 16.0).round() / 16.0 * 25.4;
    let thick = if !metric && (sixteenths - thickness).abs() < 0.01 {
        mk_units::format_inches(sixteenths, 16)
    } else {
        format!("{}mm", (thickness * 100.0).round() / 100.0)
    };
    let said = format!("1 sheet {thick} {} {written}", source.stuff());
    let item = quick_add(&said);
    match shape_of(&item)? {
        Shape::Sheet {
            thickness: t,
            sides: (a, b),
        } if (t - thickness).abs() < 0.01
            && (a - want.short_mm).abs() < 1e-6
            && (b - want.long_mm).abs() < 1e-6
            && item.qty == 1 =>
        {
            Some(NewLine {
                said,
                qty: 1,
                kind_name: source.kind_name.clone(),
                each: None,
            })
        }
        _ => None,
    }
}

/// An offcut `mm` long of a board line, as a workshop line of its own ("1 pine 2x4, 298 mm" or
/// `1 pine 2x4, 11 11/16`"`, the project's `system` first), rounded down so it is never said to be
/// longer than it is. None when quick-add would not read it back as that board.
fn offcut_line(source: &Source, section: (f64, f64), mm: f64, system: System) -> Option<NewLine> {
    let nominal = nominal(section)?;
    let whole_mm = mm.floor();
    let sixteenths = (mm / 25.4 * 16.0).floor() / 16.0 * 25.4;
    let metric = (format!("{whole_mm} mm"), whole_mm);
    let inches = (mk_units::format_inches(sixteenths, 16), sixteenths);
    let ways = match system {
        System::Metric => [metric, inches],
        System::Imperial => [inches, metric],
    };
    ways.into_iter().find_map(|(length, want)| {
        let said = format!("1 {} {nominal}, {length}", source.stuff());
        let item = quick_add(&said);
        match shape_of(&item)? {
            Shape::Board { length, .. } if (length - want).abs() < 0.5 && item.qty == 1 => {
                Some(NewLine {
                    said,
                    qty: 1,
                    kind_name: source.kind_name.clone(),
                    each: None,
                })
            }
            _ => None,
        }
    })
}

/// The workshop line for a thing bought, written so quick-add reads it back as the same boards or
/// sheets ("2 pine 2x4s, 8 foot"; "1 sheet 3/4\" birch plywood"). None when it cannot be written
/// that way (a section with no lumber name, a part with no stock like it): then it is added in
/// My workshop by hand.
pub fn bought_line(b: &Buy, sources: &[Source]) -> Option<NewLine> {
    let source = sources.get(b.like?)?;
    let said = match (b.size?, source.shape) {
        (Bought::Board { length }, Shape::Board { section, .. }) => {
            let nominal = nominal(section)?;
            let feet = length / 304.8;
            if (feet - feet.round()).abs() > 1e-6 {
                return None;
            }
            format!(
                "{} {} {nominal}s, {} foot",
                b.qty,
                source.stuff(),
                feet.round()
            )
        }
        (Bought::Sheet { .. }, Shape::Sheet { thickness, .. }) => {
            let thick = mk_units::format_inches(thickness, 32);
            let sheets = if b.qty == 1 { "sheet" } else { "sheets" };
            format!("{} {sheets} {thick} {}", b.qty, source.stuff())
        }
        _ => return None,
    };
    // Only what quick-add reads back as the same stuff.
    let item = quick_add(&said);
    let back = shape_of(&item)?;
    let same = match (back, b.size?) {
        (Shape::Board { length, .. }, Bought::Board { length: l }) => (length - l).abs() < 1.0,
        // A "sheet" reads as 4 x 8 ft exactly; the one bought is 1220 x 2440 mm.
        (Shape::Sheet { sides, .. }, Bought::Sheet { sides: s }) => {
            (sides.0 - s.0).abs() < 2.0 && (sides.1 - s.1).abs() < 2.0
        }
        _ => false,
    };
    if !same || item.qty as usize != b.qty {
        return None;
    }
    Some(NewLine {
        said,
        qty: item.qty,
        kind_name: source.kind_name.clone(),
        each: b.each.clone(),
    })
}

/// Draws Stock & Cut.
pub fn show(
    ui: &mut Ui,
    cut: &mut StockCut,
    budget: Option<&Budget>,
    p: &Palette,
) -> Option<CutAction> {
    let mut action = None;
    let mut chosen: Option<(String, Choice)> = None;
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::symmetric(24, 16))
                .show(ui, |ui| {
                    let width = ui.available_width().min(1180.0);
                    ui.set_max_width(width);
                    // The heading with the page's buttons beside it; what the page does on its own
                    // line under them, so the buttons never cover it.
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("What it's cut from")
                                .size(22.0)
                                .strong()
                                .color(p.ink),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let kept = cut.is_kept();
                            let label = if kept {
                                "Cut plan kept"
                            } else {
                                "Keep this cut plan"
                            };
                            if ui
                                .add_enabled(
                                    !kept && !cut.plan.parts.is_empty(),
                                    accent_button(label),
                                )
                                .clicked()
                            {
                                action = Some(CutAction::Keep);
                            }
                            if ui.add(plain_button(p, "Open My workshop")).clicked() {
                                action = Some(CutAction::Workshop);
                            }
                            if cut.done.is_none()
                                && !cut.plan.parts.is_empty()
                                && ui
                                    .add(plain_button(p, "Print the cut list"))
                                    .on_hover_text(
                                        "Every board and sheet to scale with its parts on it, the \
                                         parts and what to buy, as a PDF to print.",
                                    )
                                    .clicked()
                            {
                                action = Some(CutAction::Print);
                            }
                            let can_cut = cut.done.is_none() && !cut.plan.parts.is_empty();
                            if can_cut
                                && !cut.confirming
                                && ui
                                    .add(plain_button(p, "We've cut it"))
                                    .on_hover_text(
                                        "The boards and sheets used come off your workshop's rack, \
                                         and the offcuts go on it.",
                                    )
                                    .clicked()
                            {
                                cut.confirming = true;
                            }
                        });
                    });
                    muted(
                        ui,
                        p,
                        &format!(
                            "Each part from a board or sheet you have; the cuts laid out with a {} \
                             saw kerf, offcuts of {} or more kept, and what is short to buy.",
                            cut.rules.len(cut.rules.kerf_mm),
                            cut.rules.len(cut.rules.usable_mm)
                        ),
                    );
                    if let Some(hint) = &cut.hint {
                        muted(ui, p, hint);
                    }
                    ui.add_space(8.0);
                    // Once cut, the page says so: the cuts are not laid out again from what is left.
                    if let Some(done) = &cut.done {
                        card(ui, p, |ui| {
                            ui.label(RichText::new(done_words(done)).size(13.0).color(p.ink));
                            for line in &done.offcuts {
                                muted(ui, p, line);
                            }
                            muted(
                                ui,
                                p,
                                "If the design changes, lay the cuts out again from what your \
                                 workshop has now; it is not changed back.",
                            );
                            if ui.add(plain_button(p, "Lay it out again")).clicked() {
                                action = Some(CutAction::Uncut);
                            }
                        });
                        return;
                    }
                    if cut.confirming {
                        let said = cut_words(&after_cut(&cut.plan, &cut.sources, cut.rules.system));
                        card(ui, p, |ui| {
                            ui.label(RichText::new(said).size(13.0).color(p.ink));
                            ui.horizontal(|ui| {
                                if ui.add(plain_button(p, "Yes, we've cut it")).clicked() {
                                    action = Some(CutAction::Cut);
                                }
                                if ui.add(plain_button(p, "Not yet")).clicked() {
                                    cut.confirming = false;
                                }
                            });
                        });
                        ui.add_space(8.0);
                    }
                    if cut.plan.parts.is_empty() {
                        card(ui, p, |ui| {
                            muted(ui, p, "There are no parts yet: make one solid first.");
                        });
                        return;
                    }
                    // The picture first (the meter and the cuts), then what to buy, then the
                    // parts with their choices.
                    card(ui, p, |ui| {
                        meter(ui, cut, p);
                        if let Some(a) = budget_row(ui, cut, budget, p) {
                            action = Some(a);
                        }
                        copies_row(ui, cut, p);
                        saw_row(ui, cut, p);
                    });
                    ui.add_space(10.0);
                    card(ui, p, |ui| cuts(ui, cut, p));
                    ui.add_space(10.0);
                    card(ui, p, |ui| {
                        if let Some(a) = shopping(ui, cut, p) {
                            action = Some(a);
                        }
                    });
                    if !cut.joints.is_empty() {
                        ui.add_space(10.0);
                        card(ui, p, |ui| joints(ui, cut, p));
                    }
                    ui.add_space(10.0);
                    card(ui, p, |ui| chosen = parts_table(ui, cut, p));
                });
        });
    if let Some((part, choice)) = chosen {
        cut.choose(&part, choice);
    }
    action
}

/// How it goes together (doc 21 §21.4): each joint and its steps, in a maker's words, every
/// distance from an edge a rule can be put to.
fn joints(ui: &mut Ui, cut: &StockCut, p: &Palette) {
    heading(ui, p, "How it goes together");
    muted(
        ui,
        p,
        "Each joint after the parts are cut, every distance from the edge it names.",
    );
    for joint in &cut.joints {
        ui.add_space(6.0);
        ui.label(RichText::new(&joint.title).size(13.0).strong().color(p.ink));
        for (i, words) in joint.words.iter().enumerate() {
            ui.add(
                egui::Label::new(
                    RichText::new(format!("{}. {words}", i + 1))
                        .size(13.0)
                        .color(p.ink),
                )
                .wrap(),
            );
        }
    }
}

fn heading(ui: &mut Ui, p: &Palette, text: &str) {
    ui.label(RichText::new(text).size(16.0).strong().color(p.ink));
}

fn meter(ui: &mut Ui, cut: &StockCut, p: &Palette) {
    heading(ui, p, "The material meter");
    for u in &cut.plan.uses {
        let Some(s) = cut.sources.get(u.source) else {
            continue;
        };
        ui.horizontal(|ui| {
            ui.add_sized(
                vec2(330.0, 20.0),
                egui::Label::new(RichText::new(s.one(&cut.rules)).size(13.0).color(p.ink))
                    .truncate(),
            );
            let (rect, _) = ui.allocate_exact_size(vec2(220.0, 12.0), Sense::hover());
            let share = (u.pieces.len() as f32 / u.of.max(1) as f32).clamp(0.0, 1.0);
            ui.painter().rect_filled(rect, 4.0, p.chip);
            let mut full = rect;
            full.set_width(rect.width() * share);
            ui.painter().rect_filled(full, 4.0, s.colour());
            ui.painter().rect_stroke(
                rect,
                4.0,
                Stroke::new(1.0, p.line),
                egui::StrokeKind::Inside,
            );
            let mut words = format!(
                "{} of {} {} \u{b7} waste {:.0}%",
                u.pieces.len(),
                u.of,
                s.unit(u.of as usize),
                u.waste * 100.0
            );
            let keep = u.keep.len() + u.pieces.iter().map(|p| p.spares.len()).sum::<usize>();
            if keep > 0 {
                words.push_str(&format!(
                    " \u{b7} {keep} offcut{} to keep",
                    if keep == 1 { "" } else { "s" }
                ));
            }
            if !u.short.is_empty() {
                words.push_str(&format!(" \u{b7} short by {}", u.short.len()));
            }
            ui.label(RichText::new(words).size(13.0).color(p.ink));
        });
    }
    let loose = cut.plan.from.iter().filter(|f| f.is_none()).count();
    if loose > 0 {
        muted(
            ui,
            p,
            &format!(
                "{loose} part{} with nothing to cut {} from: on the shopping list.",
                if loose == 1 { "" } else { "s" },
                if loose == 1 { "it" } else { "them" }
            ),
        );
    }
    // What it costs: the stock it uses, and what is to buy (doc 20 §20.9).
    let worth = cut.plan.stock_worth(&cut.sources);
    let spend = cut.plan.to_spend();
    if !worth.is_empty() || !spend.is_empty() {
        let mut words = Vec::new();
        if !worth.is_empty() {
            words.push(format!(
                "uses about {} of what you have",
                money::say_totals(&worth)
            ));
        }
        if !spend.is_empty() {
            words.push(format!("about {} to buy", money::say_totals(&spend)));
        }
        ui.label(
            RichText::new(format!("Cost: {}.", words.join("; ")))
                .size(13.0)
                .color(p.ink),
        );
    }
    if cut.sources.is_empty() {
        muted(
            ui,
            p,
            "No boards or sheets with sizes yet: add them in My workshop (\u{201c}15 pine 2x4s, 3 \
             foot\u{201d}).",
        );
    }
}

/// The budget against what is to buy, and the way to set or change it (doc 05's budget question,
/// asked where the cost is: doc 19 S10.1).
fn budget_row(
    ui: &mut Ui,
    cut: &mut StockCut,
    budget: Option<&Budget>,
    p: &Palette,
) -> Option<CutAction> {
    let mut action = None;
    let currency = cut.currency();
    if cut.budget_text.is_some() {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Budget").size(13.0).color(p.ink));
            let only = cut.budget_only;
            if let Some(text) = cut.budget_text.as_mut() {
                ui.add_enabled(
                    !only,
                    egui::TextEdit::singleline(text)
                        .hint_text(format!("{}150", money::symbol(&currency)))
                        .desired_width(90.0),
                );
            }
            ui.checkbox(
                &mut cut.budget_only,
                RichText::new("Only what I have").size(13.0),
            );
        });
        ui.horizontal(|ui| {
            if ui.add(plain_button(p, "Keep")).clicked() {
                match budget_from(text_or(&cut.budget_text), cut.budget_only, &currency) {
                    Ok(b) => {
                        action = Some(CutAction::Budget(b));
                        cut.budget_text = None;
                        cut.hint = None;
                    }
                    Err(e) => cut.hint = Some(e),
                }
            }
            if ui.add(plain_button(p, "Cancel")).clicked() {
                cut.budget_text = None;
                cut.hint = None;
            }
        });
        return action;
    }
    ui.horizontal_wrapped(|ui| {
        let spend = cut.plan.to_spend();
        let unpriced = cut.plan.buy.iter().any(|b| b.each.is_none());
        let label = match budget {
            Some(b) => {
                let (words, over) = budget_words(b, &spend, unpriced);
                ui.label(RichText::new(words).size(13.0).color(p.ink));
                if over {
                    chip(ui, p, "over budget");
                }
                "Change the budget"
            }
            None => {
                muted(ui, p, "No budget said for this project.");
                "Set a budget"
            }
        };
        if ui.add(plain_button(p, label)).clicked() {
            cut.budget_only = budget.is_some_and(|b| b.spend_only_if_needed && b.cap_minor == 0);
            cut.budget_text = Some(budget.map(budget_text).unwrap_or_default());
        }
    });
    action
}

/// How many of the design are made, and the way to change it: every part is cut that many times,
/// and the meter, the cuts and the shopping list follow at once (doc 05's "how many", asked where
/// it counts: doc 19 S10.6).
fn copies_row(ui: &mut Ui, cut: &mut StockCut, p: &Palette) {
    if let Some(text) = cut.copies_text.as_mut() {
        let mut done = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new("How many to make").size(13.0).color(p.ink));
            let typed = ui.add(egui::TextEdit::singleline(text).desired_width(60.0));
            let enter = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add(plain_button(p, "Keep")).clicked() || enter {
                done = Some(true);
            }
            if ui.add(plain_button(p, "Cancel")).clicked() {
                done = Some(false);
            }
        });
        match done {
            Some(true) => match copies_from(text_or(&cut.copies_text)) {
                Ok(n) => {
                    cut.copies_text = None;
                    cut.hint = None;
                    cut.set_copies(n);
                }
                Err(e) => cut.hint = Some(e),
            },
            Some(false) => {
                cut.copies_text = None;
                cut.hint = None;
            }
            None => {}
        }
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(copies_words(cut.copies))
                .size(13.0)
                .color(p.ink),
        );
        if ui.add(plain_button(p, "How many?")).clicked() {
            cut.copies_text = Some(cut.copies.to_string());
        }
    });
}

/// What the cuts are made with: a saw from My workshop, each with its typical kerf, or a typical
/// blade (the rules' own); the cuts are laid out again at once. The Quest's "your tools", asked
/// where a tool counts (doc 19 S10.6), and doc 08's kerf taken from the tool.
fn saw_row(ui: &mut Ui, cut: &mut StockCut, p: &Palette) {
    let typical = Rules::for_system(cut.rules.system).kerf_mm;
    let rules = cut.rules;
    let words = |s: Option<&Saw>| match s {
        Some(s) => format!("{}, about {} a cut", s.label, rules.len(s.kerf_mm)),
        None => format!("a typical blade, {} a cut", rules.len(typical)),
    };
    let options: Vec<(Option<Saw>, String)> = std::iter::once(None)
        .chain(cut.saws.iter().cloned().map(Some))
        .map(|s| {
            let w = words(s.as_ref());
            (s, w)
        })
        .collect();
    let current = words(cut.saw.as_ref());
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Cut with").size(13.0).color(p.ink));
        egui::ComboBox::from_id_salt("stock-saw")
            .selected_text(current)
            .show_ui(ui, |ui| {
                for (s, w) in &options {
                    if ui.selectable_label(*s == cut.saw, w).clicked() {
                        picked = Some(s.clone());
                    }
                }
            });
        if cut.saws.is_empty() {
            muted(
                ui,
                p,
                "No saw in My workshop yet: the cuts allow a typical blade.",
            );
        }
    });
    if let Some(s) = picked {
        cut.cut_with(s);
    }
}

/// "Making one.", "Making 3, so every part is cut 3 times."
pub fn copies_words(copies: u32) -> String {
    if copies <= 1 {
        "Making one.".to_string()
    } else {
        format!("Making {copies}, so every part is cut {copies} times.")
    }
}

fn text_or(text: &Option<String>) -> &str {
    text.as_deref().unwrap_or("")
}

fn parts_table(ui: &mut Ui, cut: &StockCut, p: &Palette) -> Option<(String, Choice)> {
    let mut chosen = None;
    heading(ui, p, "The parts, and what each is cut from");
    egui::Grid::new("stock-parts")
        .num_columns(4)
        .spacing(vec2(16.0, 6.0))
        .show(ui, |ui| {
            for text in ["Part", "Size", "Made of", "Cut from"] {
                ui.label(RichText::new(text).size(11.0).strong().color(p.muted));
            }
            ui.end_row();
            for (part, from) in cut.plan.parts.iter().zip(&cut.plan.from) {
                ui.label(RichText::new(&part.name).size(13.0).color(p.ink));
                ui.label(
                    RichText::new(part.words(&cut.rules))
                        .size(13.0)
                        .color(p.ink),
                );
                ui.label(
                    RichText::new(part.kind().map_or("not said", |k| k.name))
                        .size(13.0)
                        .color(if part.kind().is_some() {
                            p.ink
                        } else {
                            p.muted
                        }),
                );
                let now = from
                    .and_then(|i| cut.sources.get(i))
                    .map_or("Buy it".to_string(), |s| fit_words(part, s, &cut.rules));
                egui::ComboBox::from_id_salt(("cut-from", &part.name))
                    .width(360.0)
                    .selected_text(now)
                    .show_ui(ui, |ui| {
                        for (i, s) in cut.sources.iter().enumerate() {
                            if fit(part, s).is_none() || !kind_allows(part, s) {
                                continue;
                            }
                            if ui
                                .selectable_label(*from == Some(i), fit_words(part, s, &cut.rules))
                                .clicked()
                            {
                                chosen = Some((part.name.clone(), Choice::From(s.key.clone())));
                            }
                        }
                        if ui.selectable_label(from.is_none(), "Buy it").clicked() {
                            chosen = Some((part.name.clone(), Choice::Buy));
                        }
                        if ui.selectable_label(false, "Whatever fits best").clicked() {
                            chosen = Some((part.name.clone(), Choice::Auto));
                        }
                    });
                ui.end_row();
            }
        });
    chosen
}

/// A line as a choice for a part: "pine board 38 × 89 mm, 914 mm long (rip it narrower)".
fn fit_words(part: &Part, s: &Source, rules: &Rules) -> String {
    let whose = if s.workshop { "" } else { ", this project's" };
    match fit(part, s) {
        Some(Fit::Rip) => format!("{}{whose} (rip it narrower)", s.one(rules)),
        _ => format!("{}{whose}", s.one(rules)),
    }
}

fn cuts(ui: &mut Ui, cut: &StockCut, p: &Palette) {
    heading(ui, p, "The cuts");
    muted(
        ui,
        p,
        "Each board or sheet to scale: the parts in its colour, the saw's cuts as dark lines, \
         offcuts worth keeping shaded, waste hatched.",
    );
    for u in &cut.plan.uses {
        let Some(s) = cut.sources.get(u.source) else {
            continue;
        };
        ui.add_space(6.0);
        ui.label(
            RichText::new(s.one(&cut.rules))
                .size(13.0)
                .strong()
                .color(p.ink),
        );
        let width = ui.available_width().min(900.0);
        match s.shape {
            Shape::Board { length, .. } => {
                let scale = (width / length as f32).min(0.9);
                for (n, piece) in u.pieces.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            vec2(28.0, 18.0),
                            egui::Label::new(
                                RichText::new(format!("{}", n + 1))
                                    .size(11.0)
                                    .color(p.muted),
                            ),
                        );
                        let (rect, _) = ui
                            .allocate_exact_size(vec2(length as f32 * scale, 18.0), Sense::hover());
                        draw_piece(ui, rect, piece, scale, s, p, true, &cut.rules);
                    });
                }
            }
            Shape::Sheet { sides: (a, b), .. } => {
                let scale = (width / b as f32).min(0.25);
                ui.horizontal_wrapped(|ui| {
                    for piece in &u.pieces {
                        let (rect, _) = ui.allocate_exact_size(
                            vec2(b as f32 * scale, a as f32 * scale),
                            Sense::hover(),
                        );
                        draw_piece(ui, rect, piece, scale, s, p, false, &cut.rules);
                    }
                });
            }
        }
        if !u.short.is_empty() {
            muted(
                ui,
                p,
                &format!("Did not fit on what there is: {}.", u.short.join(", ")),
            );
        }
    }
}

/// One board (a bar) or sheet (a rectangle) with its cuts. A sheet's offcuts worth keeping are
/// each outlined and marked "keep" with their sides, as on the printed list, so two side by side
/// read as two pieces.
#[allow(clippy::too_many_arguments)]
fn draw_piece(
    ui: &mut Ui,
    rect: Rect,
    piece: &Piece,
    scale: f32,
    s: &Source,
    p: &Palette,
    board: bool,
    rules: &Rules,
) {
    let painter = ui.painter_at(rect.expand(1.0));
    // Waste first, hatched; then what is kept, then the parts over it.
    painter.rect_filled(rect, 4.0, p.panel);
    let mut x = rect.left() - rect.height();
    while x < rect.right() {
        painter.line_segment(
            [
                egui::pos2(x, rect.bottom()),
                egui::pos2(x + rect.height(), rect.top()),
            ],
            Stroke::new(1.0, p.line),
        );
        x += 6.0;
    }
    if board && piece.kept {
        let keep = Rect::from_min_max(
            egui::pos2(rect.right() - piece.offcut as f32 * scale, rect.top()),
            rect.right_bottom(),
        );
        painter.rect_filled(keep, 0.0, p.chip);
    }
    for k in &piece.spares {
        let keep = Rect::from_min_size(
            rect.left_top() + vec2(k.at as f32 * scale, k.across as f32 * scale),
            vec2(k.length as f32 * scale, k.width as f32 * scale),
        );
        painter.rect_filled(keep, 0.0, p.chip);
        painter.rect_stroke(
            keep,
            0.0,
            Stroke::new(1.0, p.line),
            egui::StrokeKind::Inside,
        );
        let said = format!("keep {}", rules.sizes(&[k.width, k.length]));
        let galley = painter.layout_no_wrap(said, egui::FontId::proportional(11.0), p.muted);
        if galley.size().x + 8.0 < keep.width() && galley.size().y + 4.0 < keep.height() {
            painter.galley(keep.center() - galley.size() / 2.0, galley, p.muted);
        }
    }
    for c in &piece.cuts {
        let r = Rect::from_min_size(
            rect.left_top() + vec2(c.at as f32 * scale, c.across as f32 * scale),
            if board {
                vec2(c.length as f32 * scale, rect.height())
            } else {
                vec2(c.length as f32 * scale, c.width as f32 * scale)
            },
        );
        // Each part in its kind's colour and hatch: the grain runs along a board (S3.13).
        let square = egui::CornerRadius::ZERO;
        hatch::paint(&painter, r, square, s.colour(), s.hatch(), theme::INK);
        painter.rect_stroke(r, 0.0, Stroke::new(1.5, p.ink), egui::StrokeKind::Inside);
        // A material's colour is light in every look: the name on it is in dark ink.
        let galley =
            painter.layout_no_wrap(c.part.clone(), egui::FontId::proportional(11.0), theme::INK);
        if galley.size().x + 4.0 < r.width() && galley.size().y < r.height() {
            painter.galley(r.center() - galley.size() / 2.0, galley, theme::INK);
        }
    }
    painter.rect_stroke(rect, 4.0, Stroke::new(1.0, p.ink), egui::StrokeKind::Inside);
}

fn shopping(ui: &mut Ui, cut: &StockCut, p: &Palette) -> Option<CutAction> {
    let mut action = None;
    heading(ui, p, "To buy");
    let hardware = hardware_lines(&cut.hardware, cut.copies);
    if cut.plan.buy.is_empty() {
        if hardware.is_empty() {
            muted(ui, p, "Nothing: every part comes from what you have.");
            return None;
        }
        muted(ui, p, "No stock: every part comes from what you have.");
    }
    for (i, b) in cut.plan.buy.iter().enumerate() {
        let ordered = cut.ordered.contains(&b.what);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("{} \u{d7} {}", b.qty, b.what))
                    .size(13.0)
                    .strong()
                    .color(p.ink),
            );
            if let Some(each) = &b.each {
                let paid = b
                    .like
                    .and_then(|i| cut.sources.get(i))
                    .and_then(|s| s.price.as_ref().map(|m| (m, s)))
                    .map(|(m, s)| format!("from the {} paid for {}", m.words(), s.one(&cut.rules)))
                    .unwrap_or_default();
                ui.label(
                    RichText::new(format!(
                        "about {} each, {}",
                        each.words(),
                        each.times(b.qty as f64).words()
                    ))
                    .size(13.0)
                    .color(p.ink),
                )
                .on_hover_text(paid);
            }
            ui.label(
                RichText::new(format!("for {}", b.parts.join(", ")))
                    .size(13.0)
                    .color(p.muted),
            );
            if ordered {
                chip(ui, p, "on order");
            }
            let label = if ordered { "Not on order" } else { "On order" };
            if ui.add(plain_button(p, label)).clicked() {
                action = Some(CutAction::Order(b.what.clone()));
            }
            if bought_line(b, &cut.sources).is_some()
                && ui
                    .add(plain_button(p, "Bought"))
                    .on_hover_text("It joins My workshop, with its price, and the cuts use it.")
                    .clicked()
            {
                action = Some(CutAction::Bought(i));
            }
        });
    }
    if !hardware.is_empty() {
        ui.add_space(4.0);
        ui.label(
            RichText::new("For the joints")
                .size(13.0)
                .strong()
                .color(p.ink),
        );
        for line in &hardware {
            ui.label(RichText::new(line).size(13.0).color(p.ink));
        }
    }
    if !cut.plan.buy.is_empty() {
        muted(
            ui,
            p,
            "Prices are from what you paid for the same stock, scaled to the size bought; nothing \
             is looked up. Add a price in My workshop to see one here.",
        );
    }
    action
}

/// The design's hardware as lines of the shopping list (doc 21 §21.4), for `copies` of it: "6
/// dowels, 8 × 30 mm", "1 cam lock, 15 mm".
pub fn hardware_lines(hardware: &[(String, usize)], copies: u32) -> Vec<String> {
    hardware
        .iter()
        .map(|(key, n)| {
            let n = n * copies as usize;
            let (thing, size) = key
                .split_once(" (")
                .map_or((key.as_str(), ""), |(t, s)| (t, s.trim_end_matches(')')));
            let thing = thing.to_lowercase();
            let things = if n == 1 { thing } else { format!("{thing}s") };
            format!("{n} {things}, {size}")
        })
        .collect()
}

/// A small word in a chip: a state, not an action.
fn chip(ui: &mut Ui, p: &Palette, words: &str) {
    Frame::new()
        .fill(p.chip)
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(words).size(13.0).color(p.ink));
        });
}

/// The doc 08 §8.4 dresser frame as a SolidCraft script: 4 posts 33 in, 8 front and back rails
/// 15 in and 6 side rails 12 in, all 1½ × 3½ in (a 2x4's dressed section), in pine. For the
/// tests and `--stock` screenshots.
pub fn frame_script() -> Value {
    let inch = 25.4;
    let mut commands = vec![json!({"command": "material.create", "params": {
        "name": "Pine", "density_g_cm3": 0.5, "color": "#d8ba88"}})];
    let mut names = Vec::new();
    let mut y = 0.0;
    for (what, n, length) in [("Post", 4, 33.0), ("Rail", 8, 15.0), ("Side rail", 6, 12.0)] {
        for i in 1..=n {
            let name = format!("{what} {i}");
            commands.push(json!({"command": "sketch.create", "params": {
                "plane": "XY", "name": format!("{name} outline")}}));
            commands.push(json!({"command": "sketch.rectangle.two_point", "params": {
                "p0": [0.0, y], "p1": [length * inch, y + 3.5 * inch]}}));
            commands.push(json!({"command": "sketch.finish", "params": {}}));
            commands.push(json!({"command": "solid.extrude", "params": {
                "distance": format!("{} mm", 1.5 * inch), "operation": "new", "body_name": name}}));
            names.push(name);
            y += 4.5 * inch;
        }
    }
    commands.push(json!({"command": "material.assign", "params": {
        "bodies": names, "material": "Pine"}}));
    json!({ "commands": commands })
}

/// The parts of a 60-part dresser (doc 14 P3's exit: "a 60-part dresser meter updates in < 300
/// ms"), in inches, each its name, thickness, width, length and material: doc 08 §8.4's frame (18
/// parts of 2x4), a carcass of plywood panels (top, bottom, two sides, two shelves and a quarter
/// inch back), five drawers (a front, a back, two sides and a bottom each) and their ten runners.
pub fn dresser_parts() -> Vec<(String, f64, f64, f64, &'static str)> {
    let mut parts = Vec::new();
    for (what, n, length) in [("Post", 4, 33.0), ("Rail", 8, 15.0), ("Side rail", 6, 12.0)] {
        for i in 1..=n {
            parts.push((format!("{what} {i}"), 1.5, 3.5, length, "Pine"));
        }
    }
    for (name, t, w, l) in [
        ("Top", 0.75, 18.0, 36.0),
        ("Bottom", 0.75, 15.0, 33.0),
        ("Side panel 1", 0.75, 15.0, 30.0),
        ("Side panel 2", 0.75, 15.0, 30.0),
        ("Shelf 1", 0.75, 14.0, 30.0),
        ("Shelf 2", 0.75, 14.0, 30.0),
        ("Back", 0.25, 30.0, 33.0),
    ] {
        parts.push((name.to_string(), t, w, l, "Plywood"));
    }
    for i in 1..=5 {
        for (what, t, w, l) in [
            ("front", 0.75, 5.5, 15.0),
            ("back", 0.5, 4.5, 13.5),
            ("side 1", 0.5, 4.5, 14.0),
            ("side 2", 0.5, 4.5, 14.0),
            ("bottom", 0.25, 13.5, 14.0),
        ] {
            parts.push((format!("Drawer {i} {what}"), t, w, l, "Plywood"));
        }
    }
    for i in 1..=10 {
        parts.push((format!("Runner {i}"), 0.75, 1.5, 14.0, "Pine"));
    }
    parts
}

/// [`dresser_parts`] as a SolidCraft script, each part a box drawn on the bench and made solid,
/// side by side; the top's thickness is the named size "top", for a change to time. For the
/// meter's timing test.
pub fn dresser_script() -> Value {
    let inch = 25.4;
    let mut commands = vec![
        json!({"command": "material.create", "params": {
            "name": "Pine", "density_g_cm3": 0.5, "color": "#d8ba88"}}),
        json!({"command": "material.create", "params": {
            "name": "Plywood", "density_g_cm3": 0.6, "color": "#e2c79a"}}),
        json!({"command": "parameters.add", "params": {
            "name": "top", "expression": format!("{} mm", 0.75 * inch)}}),
    ];
    let mut y = 0.0;
    let mut of: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (name, t, w, l, material) in dresser_parts() {
        commands.push(json!({"command": "sketch.create", "params": {
            "plane": "XY", "name": format!("{name} outline")}}));
        commands.push(json!({"command": "sketch.rectangle.two_point", "params": {
            "p0": [0.0, y], "p1": [l * inch, y + w * inch]}}));
        commands.push(json!({"command": "sketch.finish", "params": {}}));
        let distance = if name == "Top" {
            "top".to_string()
        } else {
            format!("{} mm", t * inch)
        };
        commands.push(json!({"command": "solid.extrude", "params": {
            "distance": distance, "operation": "new", "body_name": name}}));
        of.entry(material).or_default().push(name);
        y += (w + 1.0) * inch;
    }
    for (material, bodies) in of {
        commands.push(json!({"command": "material.assign", "params": {
            "bodies": bodies, "material": material}}));
    }
    json!({ "commands": commands })
}

/// A rack the dresser can be cut from, in inches: 2x4s and 1x2s eight feet long, and four by
/// eight sheets of 3/4, 1/2 and 1/4 inch plywood.
pub fn dresser_rack() -> Vec<Source> {
    let inch = 25.4;
    let line = |key: &str, kind: &str, shape: Shape, qty: u32| Source {
        key: key.into(),
        kind_name: kind.into(),
        material: kind.to_lowercase(),
        shape,
        qty,
        workshop: true,
        price: None,
    };
    let board = |a: f64, b: f64| Shape::Board {
        section: (a * inch, b * inch),
        length: 96.0 * inch,
    };
    let sheet = |t: f64| Shape::Sheet {
        thickness: t * inch,
        sides: (48.0 * inch, 96.0 * inch),
    };
    vec![
        line("w1", "Pine", board(1.5, 3.5), 10),
        line("w2", "Pine", board(0.75, 1.5), 4),
        line("w3", "", sheet(0.75), 2),
        line("w4", "", sheet(0.5), 2),
        line("w5", "", sheet(0.25), 2),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The joints' hardware goes on the shopping list for as many of the design as are made, each
    /// kind and size once, one of them said as one.
    #[test]
    fn the_joints_hardware_is_on_the_shopping_list() {
        let hardware = [
            ("Dowel (8 \u{d7} 30 mm)".to_string(), 3),
            ("Wood screw (#8 \u{d7} 1 3/4\")".to_string(), 2),
            ("Cam lock (15 mm)".to_string(), 1),
        ];
        assert_eq!(
            hardware_lines(&hardware, 2),
            [
                "6 dowels, 8 \u{d7} 30 mm",
                "4 wood screws, #8 \u{d7} 1 3/4\"",
                "2 cam locks, 15 mm"
            ]
        );
        assert_eq!(hardware_lines(&hardware[2..], 1), ["1 cam lock, 15 mm"]);
        assert!(hardware_lines(&[], 3).is_empty());
    }

    fn metric() -> Rules {
        Rules::for_system(System::Metric)
    }

    fn part(name: &str, size: [f64; 3], material: &str) -> Part {
        Part {
            name: name.into(),
            size,
            material: material.into(),
        }
    }

    fn board(key: &str, kind: &str, section: (f64, f64), length: f64, qty: u32) -> Source {
        Source {
            key: key.into(),
            kind_name: kind.into(),
            material: kind.to_lowercase(),
            shape: Shape::Board { section, length },
            qty,
            workshop: true,
            price: None,
        }
    }

    fn sheet(key: &str, kind: &str, thickness: f64, sides: (f64, f64), qty: u32) -> Source {
        Source {
            key: key.into(),
            kind_name: kind.into(),
            material: kind.to_lowercase(),
            shape: Shape::Sheet { thickness, sides },
            qty,
            workshop: true,
            price: None,
        }
    }

    fn priced(mut s: Source, text: &str) -> Source {
        s.price = money::read(text);
        s
    }

    const IN: f64 = 25.4;
    const TWO_BY_FOUR: (f64, f64) = (1.5 * IN, 3.5 * IN);

    /// Doc 08 §8.4's dresser frame: 4 posts 33 in, 8 rails 15 in, 6 side rails 12 in.
    fn frame_parts() -> Vec<Part> {
        let mut parts = Vec::new();
        for (what, n, length) in [("Post", 4, 33.0), ("Rail", 8, 15.0), ("Side rail", 6, 12.0)] {
            for i in 1..=n {
                parts.push(part(
                    &format!("{what} {i}"),
                    [TWO_BY_FOUR.0, TWO_BY_FOUR.1, length * IN],
                    "Pine",
                ));
            }
        }
        parts
    }

    #[test]
    fn the_worked_example_cuts_the_frame_from_11_of_the_15_boards() {
        let rack = vec![board("w1", "Pine", TWO_BY_FOUR, 36.0 * IN, 15)];
        let plan = plan(frame_parts(), &rack, &BTreeMap::new(), &metric());
        assert!(plan.from.iter().all(|f| *f == Some(0)));
        let u = &plan.uses[0];
        assert_eq!(u.pieces.len(), 11, "doc 08 §8.4: 11 of 15 boards");
        assert!(u.short.is_empty() && plan.buy.is_empty());
        // Three 11¾ in offcuts are kept; the rest is waste (doc 08 §8.4: 9.3% with ⅛ in kerf).
        assert_eq!(u.keep.len(), 3, "{:?}", u.keep);
        assert!(
            u.keep.iter().all(|k| (k - 11.75 * IN).abs() < 1.0),
            "{:?}",
            u.keep
        );
        assert!((u.waste - 0.093).abs() < 0.01, "{}", u.waste);
        assert_eq!(plan.meter(&rack), ["pine: 11 of 15 boards, waste 9%"]);
        // Each board's cuts are in order from one end, a kerf apart, and end before the board.
        for piece in &u.pieces {
            for pair in piece.cuts.windows(2) {
                let gap = pair[1].at - (pair[0].at + pair[0].length);
                assert!((gap - metric().kerf_mm).abs() < 1e-9, "{gap}");
            }
            let last = piece.cuts.last().unwrap();
            assert!(last.at + last.length <= piece.length + 1e-9);
        }
    }

    /// In an inch project the plan is in doc 08's own words and numbers: a ⅛ in kerf, 6 in
    /// keepers, three 11¾ in offcuts, 9.3% waste.
    #[test]
    fn an_inch_project_cuts_by_the_inch_and_says_so() {
        let inches = Rules::for_system(System::Imperial);
        let rack = vec![board("w1", "Pine", TWO_BY_FOUR, 36.0 * IN, 15)];
        let plan = plan(frame_parts(), &rack, &BTreeMap::new(), &inches);
        let u = &plan.uses[0];
        assert_eq!(u.pieces.len(), 11);
        assert_eq!(u.keep.len(), 3);
        assert!(
            u.keep.iter().all(|k| (k - 11.75 * IN).abs() < 1e-6),
            "{:?}",
            u.keep
        );
        // Doc 08 §8.4: 36¾ in of true waste out of 396 in.
        assert!((u.waste - 36.75 / 396.0).abs() < 1e-9, "{}", u.waste);
        assert_eq!(
            rack[0].one(&inches),
            "pine board 1 1/2\" \u{d7} 3 1/2\", 36\" long"
        );
        assert_eq!(
            plan.parts[0].words(&inches),
            "1 1/2\" \u{d7} 3 1/2\" \u{d7} 33\""
        );
        assert_eq!(inches.len(inches.kerf_mm), "1/8\"");
        assert_eq!(inches.len(inches.usable_mm), "6\"");
        // Short of boards, what is bought is said in inches too.
        let few = vec![board("w1", "Pine", TWO_BY_FOUR, 36.0 * IN, 5)];
        let short = super::plan(frame_parts(), &few, &BTreeMap::new(), &inches);
        assert_eq!(short.buy[0].what, "pine board 1 1/2\" \u{d7} 3 1/2\", 8 ft");
        assert_eq!(short.buy[0].like, Some(0));
        assert!(matches!(short.buy[0].size, Some(Bought::Board { .. })));
    }

    #[test]
    fn what_does_not_fit_is_bought_in_the_fewest_standard_boards() {
        // Only 5 boards: the 4 posts take 4, and 14 rails need more.
        let rack = vec![board("w1", "Pine", TWO_BY_FOUR, 36.0 * IN, 5)];
        let plan = plan(frame_parts(), &rack, &BTreeMap::new(), &metric());
        let u = &plan.uses[0];
        assert_eq!(u.pieces.len(), 5);
        assert!(!u.short.is_empty());
        assert_eq!(plan.buy.len(), 1);
        let b = &plan.buy[0];
        assert!(
            b.what.starts_with("pine board 38.1 \u{d7} 88.9 mm,"),
            "{}",
            b.what
        );
        assert_eq!(b.parts.len(), u.short.len());
        // Whatever is bought holds every short part.
        let (length, _) = BUY_LENGTHS
            .iter()
            .find(|(_, w)| b.what.ends_with(w))
            .unwrap();
        let total: f64 = u.short.len() as f64 * metric().kerf_mm
            + frame_parts()
                .iter()
                .filter(|p| u.short.contains(&p.name))
                .map(|p| p.size[2])
                .sum::<f64>();
        assert!(b.qty as f64 * length >= total - metric().kerf_mm * b.qty as f64);
        assert!(
            plan.meter(&rack)[0].ends_with("parts short"),
            "{:?}",
            plan.meter(&rack)
        );
    }

    #[test]
    fn a_part_fits_a_board_exactly_by_ripping_or_not_at_all() {
        let b = board("w1", "Pine", TWO_BY_FOUR, 914.4, 1);
        let p = |t, w, l| part("p", [t, w, l], "");
        assert_eq!(fit(&p(38.1, 88.9, 900.0), &b), Some(Fit::Exact));
        assert_eq!(
            fit(&p(38.0, 89.5, 900.0), &b),
            Some(Fit::Exact),
            "within a millimetre"
        );
        assert_eq!(fit(&p(38.1, 60.0, 900.0), &b), Some(Fit::Rip));
        assert_eq!(
            fit(&p(38.1, 88.9, 920.0), &b),
            None,
            "longer than the board"
        );
        assert_eq!(
            fit(&p(38.1, 140.0, 300.0), &b),
            None,
            "wider than the board"
        );
        let s = sheet("w2", "Birch plywood", 19.0, (610.0, 1220.0), 1);
        assert_eq!(
            fit(&p(18.0, 300.0, 600.0), &s),
            Some(Fit::Exact),
            "3/4 ply is 18 to 19"
        );
        assert_eq!(fit(&p(12.0, 300.0, 600.0), &s), None, "another thickness");
        assert_eq!(
            fit(&p(19.0, 700.0, 800.0), &s),
            None,
            "wider than the sheet"
        );
    }

    #[test]
    fn a_part_of_a_kind_takes_only_that_kind_and_the_same_kind_comes_first() {
        let rack = vec![
            board("w1", "", TWO_BY_FOUR, 914.4, 2),
            board("w2", "Pine", TWO_BY_FOUR, 914.4, 2),
            board("w3", "Oak", TWO_BY_FOUR, 914.4, 2),
        ];
        let pine = part("a", [38.1, 88.9, 600.0], "Pine");
        let walnut = part("b", [38.1, 88.9, 600.0], "Walnut");
        let plain = part("c", [38.1, 88.9, 600.0], "Default");
        assert_eq!(
            choose(&pine, &rack),
            Some(1),
            "pine before a line of unknown kind"
        );
        assert_eq!(
            choose(&walnut, &rack),
            Some(0),
            "only the unknown kind is allowed"
        );
        assert_eq!(
            choose(&plain, &rack),
            Some(0),
            "anything: the first that fits"
        );
        let rack = vec![board("w3", "Oak", TWO_BY_FOUR, 914.4, 2)];
        let plan = plan(vec![walnut], &rack, &BTreeMap::new(), &metric());
        assert_eq!(plan.from, [None]);
        assert_eq!(plan.meter(&rack), ["no stock for 1 part"]);
        assert_eq!(plan.buy.len(), 1);
        assert!(
            plan.buy[0].what.starts_with("walnut for a part 38.1"),
            "{}",
            plan.buy[0].what
        );
    }

    /// How many: every part that many times, the copies named for their number and cut from what
    /// the part was chosen to be cut from; the meter and the shopping list follow, and the kept
    /// plan says how many.
    #[test]
    fn making_more_than_one_cuts_every_part_that_many_times() {
        let rack = vec![board("w1", "Pine", TWO_BY_FOUR, 914.4, 3)];
        let parts = vec![
            part("Leg", [38.1, 88.9, 800.0], "Pine"),
            part("Rail", [38.1, 88.9, 400.0], "Pine"),
        ];
        let mut cut = StockCut::new(1, parts, rack, BTreeMap::new(), None, metric());
        assert_eq!(cut.copies, 1);
        assert_eq!(cut.plan.parts.len(), 2);
        cut.choose("Rail", Choice::Buy);
        cut.set_copies(3);
        let names: Vec<&str> = cut.plan.parts.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            ["Leg", "Rail", "Leg (2)", "Rail (2)", "Leg (3)", "Rail (3)"]
        );
        // Every rail is bought, as the rail was chosen to be; the three legs take the boards.
        assert_eq!(cut.plan.from, [Some(0), None, Some(0), None, Some(0), None]);
        assert_eq!(cut.plan.uses[0].pieces.len(), 3);
        // The kept plan says how many, and is read back so.
        let kept = read_plan(&cut.keep());
        assert_eq!(kept.copies, 3);
        assert!(cut.is_kept());
        cut.set_copies(1);
        assert!(!cut.is_kept(), "another number of parts is another plan");
        assert_eq!(
            read_plan(b"{}").copies,
            1,
            "a plan that does not say is for one"
        );
        // Typed: a whole number from 1 to 100.
        assert_eq!(copies_from(" 4 "), Ok(4));
        for bad in ["0", "two", "2.5", "101", ""] {
            assert!(copies_from(bad).is_err(), "{bad}");
        }
        assert_eq!(copies_words(1), "Making one.");
        assert_eq!(copies_words(4), "Making 4, so every part is cut 4 times.");
    }

    /// "We've cut it" for two 300 mm slats from a rack of three 3 ft pine 2x4s: one board comes off
    /// the line (2 left), and the offcut long enough to keep goes on as a line of its own that
    /// quick-add reads back as that board, never longer than it is, in the project's units first.
    /// The plan keeps what was done. A project's own line used is counted but left as it is.
    #[test]
    fn cutting_takes_the_boards_off_and_puts_the_offcuts_on() {
        let slats = || {
            vec![
                part("Slat 1", [38.1, 88.9, 300.0], "Pine"),
                part("Slat 2", [38.1, 88.9, 300.0], "Pine"),
            ]
        };
        let rack = vec![board("w7", "Pine", TWO_BY_FOUR, 914.4, 3)];
        let mut cut = StockCut::new(1, slats(), rack, BTreeMap::new(), None, metric());
        let after = after_cut(&cut.plan, &cut.sources, System::Metric);
        assert_eq!(after.left, [(7, 2)]);
        assert_eq!((after.boards, after.sheets, after.own), (1, 0, 0));
        assert_eq!(after.offcuts.len(), 1, "{after:?}");
        let line = after.offcuts[0].clone();
        let offcut = cut.plan.uses[0].keep[0];
        let Some(Shape::Board { section, length }) = shape_of(&quick_add(&line.said)) else {
            panic!("{} is not read back as a board", line.said);
        };
        assert!(
            length <= offcut && offcut - length < 1.0,
            "{} for {offcut} mm",
            line.said
        );
        assert!((section.0 - 38.1).abs() < 0.01 && (section.1 - 88.9).abs() < 0.01);
        assert_eq!((line.qty, line.kind_name.as_str()), (1, "Pine"));
        assert!(line.said.ends_with(" mm"), "metric first: {}", line.said);
        assert_eq!(
            cut_words(&after),
            format!(
                "This takes 1 board off your workshop's rack and puts 1 offcut on it: {}.",
                line.said
            )
        );
        let inches = after_cut(&cut.plan, &cut.sources, System::Imperial);
        assert!(
            inches.offcuts[0].said.ends_with('"'),
            "inches first: {}",
            inches.offcuts[0].said
        );

        cut.done = Some(Cutting {
            on: "2026-12-02".into(),
            boards: 1,
            sheets: 0,
            own: 0,
            offcuts: vec![line.said.clone()],
        });
        let kept = read_plan(&cut.keep());
        assert_eq!(kept.cut, cut.done);
        assert_eq!(
            done_words(cut.done.as_ref().expect("cut")),
            "Cut on 2026-12-02: 1 board came off your rack, and 1 offcut went on it."
        );
        assert_eq!(read_plan(b"{}").cut, None);

        let mut own = board("p0", "Pine", TWO_BY_FOUR, 914.4, 3);
        own.workshop = false;
        let cut = StockCut::new(1, slats(), vec![own], BTreeMap::new(), None, metric());
        let after = after_cut(&cut.plan, &cut.sources, System::Metric);
        assert!(after.left.is_empty());
        assert_eq!((after.boards, after.own), (0, 1));
        assert!(cut_words(&after)
            .ends_with("The project's own stock is left as it is (1 used from it)."));
        assert_eq!(stock_words(2, 1), "2 boards and 1 sheet");
        assert_eq!(stock_words(0, 3), "3 sheets");
    }

    /// The saw sets the kerf: four 227 mm pieces fit one 3 ft board with a hand saw's thin cut,
    /// not with a typical 1/8 in blade; the plan says which saw it was laid out for.
    #[test]
    fn the_saw_cut_with_sets_the_kerf_and_the_layout_follows() {
        assert_eq!(saw_kerf("table_saw"), Some(3.2));
        assert_eq!(saw_kerf("hand_saw"), Some(1.3));
        assert_eq!(saw_kerf("drill"), None, "not a saw");
        let saws = saws_named([
            ("hand_saw", "Grandad's panel saw"),
            ("drill", "Cordless drill"),
            ("circular_saw", ""),
        ]);
        let labels: Vec<&str> = saws.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Circular saw", "Grandad's panel saw"],
            "widest first"
        );
        for kind in mk_inventory::taxonomy_data::TOOLS.iter().map(|t| t.id) {
            if kind.ends_with("saw") {
                assert!(saw_kerf(kind).is_some(), "{kind} has no kerf");
            }
        }

        let rack = vec![board("w1", "Pine", TWO_BY_FOUR, 914.4, 2)];
        let parts: Vec<Part> = (1..=4)
            .map(|i| part(&format!("Slat {i}"), [38.1, 88.9, 227.0], "Pine"))
            .collect();
        let mut cut = StockCut::new(1, parts, rack, BTreeMap::new(), None, metric());
        assert_eq!(
            cut.plan.uses[0].pieces.len(),
            2,
            "a 3.2 mm kerf: two boards"
        );
        cut.cut_with(Some(saws[1].clone()));
        assert_eq!(cut.rules.kerf_mm, 1.3);
        assert_eq!(cut.plan.uses[0].pieces.len(), 1, "a hand saw's: one");
        let kept = read_plan(&cut.keep());
        assert_eq!(kept.saw.as_deref(), Some("Grandad's panel saw"));
        cut.cut_with(None);
        assert_eq!(cut.rules.kerf_mm, 3.2, "back to the typical blade");
        assert_eq!(read_plan(&cut.keep()).saw, None);
    }

    #[test]
    fn a_choice_moves_a_part_and_buy_takes_it_off_the_rack() {
        let rack = vec![
            board("w1", "Pine", TWO_BY_FOUR, 914.4, 2),
            board("w2", "Pine", TWO_BY_FOUR, 2438.4, 1),
        ];
        let parts = vec![part("Leg", [38.1, 88.9, 800.0], "Pine")];
        let mut cut = StockCut::new(1, parts, rack, BTreeMap::new(), None, metric());
        assert_eq!(cut.plan.from, [Some(0)]);
        cut.choose("Leg", Choice::From("w2".into()));
        assert_eq!(cut.plan.from, [Some(1)]);
        cut.choose("Leg", Choice::Buy);
        assert_eq!(cut.plan.from, [None]);
        assert_eq!(cut.plan.buy[0].qty, 1);
        cut.choose("Leg", Choice::Auto);
        assert_eq!(cut.plan.from, [Some(0)]);
        assert!(cut.choices.is_empty());
        // A choice that no longer fits falls back to the best fit.
        cut.choose("Leg", Choice::From("w9".into()));
        assert_eq!(cut.plan.from, [Some(0)]);
    }

    #[test]
    fn sheets_are_cut_in_strips_edge_to_edge_and_more_are_bought_when_short() {
        let ply = vec![sheet("w1", "Birch plywood", 19.0, (610.0, 1220.0), 1)];
        let parts = vec![
            part("Side 1", [19.0, 300.0, 600.0], "Birch plywood"),
            part("Side 2", [19.0, 300.0, 600.0], "Birch plywood"),
            part("Shelf", [19.0, 280.0, 560.0], "Birch plywood"),
            part("Back", [19.0, 600.0, 1200.0], "Birch plywood"),
        ];
        let plan = plan(parts, &ply, &BTreeMap::new(), &metric());
        let u = &plan.uses[0];
        assert_eq!(u.pieces.len(), 1);
        // The back fills the sheet's width: the half sheet takes it alone; the rest is bought.
        assert_eq!(u.short.len(), 3, "{:?}", u.short);
        for c in &u.pieces[0].cuts {
            assert!(c.at + c.length <= 1220.0 + 1e-6 && c.across + c.width <= 610.0 + 1e-6);
        }
        assert_eq!(plan.buy.len(), 1);
        assert_eq!(plan.buy[0].qty, 1, "one 4 x 8 sheet holds the three");
        assert!(
            plan.buy[0].what.contains("1220 \u{d7} 2440"),
            "{}",
            plan.buy[0].what
        );
        // On a full sheet, all four fit, and no two overlap.
        let full = vec![sheet("w1", "Birch plywood", 19.0, BUY_SHEET, 1)];
        let plan = super::plan(plan.parts, &full, &BTreeMap::new(), &metric());
        let cuts = &plan.uses[0].pieces[0].cuts;
        assert_eq!(cuts.len(), 4);
        for (i, a) in cuts.iter().enumerate() {
            for b in &cuts[i + 1..] {
                let apart = a.at + a.length <= b.at + 1e-6
                    || b.at + b.length <= a.at + 1e-6
                    || a.across + a.width <= b.across + 1e-6
                    || b.across + b.width <= a.across + 1e-6;
                assert!(apart, "{a:?} and {b:?} overlap");
            }
        }
        assert!(plan.buy.is_empty());
        // What is left worth keeping, both sides 150 mm or more: the band past the last strip
        // (1220 - 886.4 mm across, the sheet's length), and the shelf's strip past the shelf. The
        // 30.4 mm past the second side is not.
        let piece = &plan.uses[0].pieces[0];
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let want = [(0.0, 886.4, 2440.0, 333.6), (563.2, 603.2, 1876.8, 280.0)];
        assert_eq!(piece.spares.len(), 2, "{:?}", piece.spares);
        for (k, (at, across, length, width)) in piece.spares.iter().zip(want) {
            assert!(
                near(k.at, at)
                    && near(k.across, across)
                    && near(k.length, length)
                    && near(k.width, width),
                "{k:?}"
            );
            for c in cuts {
                let apart = k.at + k.length <= c.at + 1e-6
                    || c.at + c.length <= k.at + 1e-6
                    || k.across + k.width <= c.across + 1e-6
                    || c.across + c.width <= k.across + 1e-6;
                assert!(apart, "{k:?} is over {c:?}");
            }
        }
        // True waste is what is neither a part nor kept (doc 08 §8.4).
        let parts: f64 = cuts.iter().map(|c| c.length * c.width).sum();
        let kept: f64 = piece.spares.iter().map(|k| k.length * k.width).sum();
        let waste = 1.0 - (parts + kept) / (1220.0 * 2440.0);
        assert!(near(plan.uses[0].waste, waste), "{}", plan.uses[0].waste);
        assert!(waste < 0.14, "{waste}");
        // "We've cut it" puts both back in My workshop, rounded down, in words quick-add reads back
        // as those pieces (a 19 mm sheet is not quite 3/4 in, so its thickness stays in mm).
        let said = |system| -> Vec<String> {
            after_cut(&plan, &full, system)
                .offcuts
                .into_iter()
                .map(|l| l.said)
                .collect()
        };
        assert_eq!(
            said(System::Metric),
            [
                "1 sheet 19mm birch plywood 333 x 2440 mm",
                "1 sheet 19mm birch plywood 280 x 1876 mm"
            ]
        );
        assert_eq!(
            said(System::Imperial),
            [
                "1 sheet 19mm birch plywood 13 1/8 x 96 1/16 in",
                "1 sheet 19mm birch plywood 11 x 73 7/8 in"
            ]
        );
        let back = quick_add("1 sheet 19mm birch plywood 280 x 1876 mm");
        assert_eq!(back.sheet_mm, Some((280.0, 1876.0)));
        assert_eq!(after_cut(&plan, &full, System::Metric).sheets, 1);
    }

    #[test]
    fn the_stock_is_the_workshops_lines_on_hand_and_the_projects_own() {
        let lib = mk_inventory::library::Library::in_memory().unwrap();
        let pine = lib.add_material("15 pine 2x4s, 3 foot").unwrap();
        let ply = lib.add_material("half sheet 3/4 ply").unwrap();
        lib.add_material("an old bookshelf").unwrap();
        let gone = lib.add_material("6 oak 1x4s, 4 foot").unwrap();
        lib.set_on_hand(gone.id, false).unwrap();
        lib.set_kind(ply.id, "Birch plywood").unwrap();
        let lines = lib.materials().unwrap();
        let project = vec![
            ("2 pine 2x6s, 8 foot".to_string(), 2),
            ("felt".to_string(), 1),
        ];
        let s = sources(&lines, &project);
        let keys: Vec<String> = s.iter().map(|s| s.key.clone()).collect();
        assert_eq!(
            keys,
            vec![
                format!("w{}", pine.id),
                format!("w{}", ply.id),
                "p0".to_string()
            ]
        );
        assert_eq!(s[0].kind_name, "Pine", "guessed from the word");
        assert_eq!(s[0].qty, 15);
        assert!(matches!(s[1].shape, Shape::Sheet { .. }));
        assert_eq!(s[1].kind_name, "Birch plywood");
        assert!(!s[2].workshop && s[2].qty == 2);
    }

    #[test]
    fn a_kept_plan_says_what_was_chosen_and_for_which_parts() {
        let rack = vec![board("w1", "Pine", TWO_BY_FOUR, 914.4, 2)];
        let parts = vec![
            part("Leg", [38.1, 88.9, 800.0], "Pine"),
            part("Arm", [38.1, 88.9, 300.0], "Pine"),
        ];
        let mut cut = StockCut::new(1, parts, rack, BTreeMap::new(), None, metric());
        cut.choose("Arm", Choice::Buy);
        assert!(!cut.is_kept());
        let bytes = cut.keep();
        assert!(cut.is_kept());
        let kept = read_plan(&bytes);
        assert_eq!(kept.names, ["Arm", "Leg"]);
        assert_eq!(kept.choices.get("Arm"), Some(&Choice::Buy));
        assert_eq!(kept.choices.get("Leg"), None, "auto is not a choice");
        assert!(kept.ordered.is_empty());
        assert_eq!(read_plan(b"not json"), Kept::default());
        // What is on order is kept with the plan, and read back.
        let what = cut.plan.buy[0].what.clone();
        cut.order(&what);
        let kept = read_plan(&cut.keep());
        assert!(kept.ordered.len() == 1 && kept.ordered.contains(&what));
        cut.order(&what);
        assert!(cut.ordered.is_empty(), "on order again: not any more");
        // A design with another part is a plan not kept for it.
        cut.plan
            .parts
            .push(part("Seat", [19.0, 300.0, 400.0], "Pine"));
        assert!(!cut.is_kept());
    }

    /// Short of boards: what is bought is priced from what one board cost, by length; the stock
    /// used is worth what was paid for it.
    #[test]
    fn what_to_buy_is_priced_from_what_was_paid_for_the_same_stock() {
        let inches = Rules::for_system(System::Imperial);
        let rack = vec![priced(
            board("w1", "Pine", TWO_BY_FOUR, 36.0 * IN, 5),
            "$3.40",
        )];
        let plan = plan(frame_parts(), &rack, &BTreeMap::new(), &inches);
        let b = &plan.buy[0];
        assert!(b.what.ends_with("8 ft"), "{}", b.what);
        // An 8 ft board is 96/36 of a 3 ft one: $9.07 each.
        let each = b.each.as_ref().unwrap();
        assert_eq!(each.words(), "$9.07");
        assert_eq!(
            money::say_totals(&plan.to_spend()),
            money::say(3.4 * 96.0 / 36.0 * b.qty as f64, "$")
        );
        assert_eq!(
            money::say_totals(&plan.stock_worth(&rack)),
            "$17.00",
            "5 boards at $3.40"
        );
        // With no price, nothing is made up.
        let bare = vec![board("w1", "Pine", TWO_BY_FOUR, 36.0 * IN, 5)];
        let plan = super::plan(frame_parts(), &bare, &BTreeMap::new(), &inches);
        assert!(plan.buy[0].each.is_none());
        assert!(plan.to_spend().is_empty() && plan.stock_worth(&bare).is_empty());
    }

    #[test]
    fn a_sheet_bought_is_priced_by_its_area() {
        let half = priced(
            sheet("w1", "Birch plywood", 19.05, (609.6, 1219.2), 1),
            "\u{a3}26",
        );
        let parts = vec![
            part("Back", [19.0, 600.0, 1200.0], "Birch plywood"),
            part("Side", [19.0, 300.0, 600.0], "Birch plywood"),
        ];
        let plan = plan(parts, &[half], &BTreeMap::new(), &metric());
        let b = &plan.buy[0];
        // A 1220 x 2440 sheet is about four of the 2 x 4 ft one: about £106.83.
        let ratio = 1220.0 * 2440.0 / (609.6 * 1219.2);
        assert_eq!(
            b.each.as_ref().unwrap().words(),
            money::say(26.0 * ratio, "\u{a3}")
        );
    }

    /// "Bought" writes the line so quick-add reads it back as the same boards or sheets.
    #[test]
    fn a_thing_bought_is_written_as_a_line_quick_add_reads_back() {
        let inches = Rules::for_system(System::Imperial);
        let rack = vec![priced(
            board("w1", "Pine", TWO_BY_FOUR, 36.0 * IN, 5),
            "$3.40",
        )];
        let plan = plan(frame_parts(), &rack, &BTreeMap::new(), &inches);
        let line = bought_line(&plan.buy[0], &rack).unwrap();
        assert_eq!(line.said, format!("{} pine 2x4s, 8 foot", plan.buy[0].qty));
        assert_eq!(line.kind_name, "Pine");
        assert_eq!(line.each.as_ref().map(Money::words), Some("$9.07".into()));
        let item = quick_add(&line.said);
        let (a, c) = item.section_mm.unwrap();
        assert!((a - TWO_BY_FOUR.0).abs() < 1e-9 && (c - TWO_BY_FOUR.1).abs() < 1e-9);
        assert_eq!(item.qty as usize, plan.buy[0].qty);
        // A sheet: "1 sheet 3/4\" birch plywood".
        let ply = vec![sheet("w2", "Birch plywood", 19.05, (609.6, 1219.2), 1)];
        let parts = vec![
            part("Back", [19.0, 600.0, 1200.0], "Birch plywood"),
            part("Side", [19.0, 300.0, 600.0], "Birch plywood"),
        ];
        let plan = super::plan(parts, &ply, &BTreeMap::new(), &inches);
        let line = bought_line(&plan.buy[0], &ply).unwrap();
        let item = quick_add(&line.said);
        assert!(line.said.starts_with("1 sheet 3/4\""), "{}", line.said);
        assert!(
            (item.thickness_mm.unwrap() - 19.05).abs() < 0.01,
            "{:?}",
            item
        );
        // A section with no lumber name is not written: it is added by hand.
        let odd = vec![board("w3", "Pine", (30.0, 70.0), 914.4, 1)];
        let parts = vec![part("Leg", [30.0, 70.0, 800.0], "Pine"); 2];
        let parts: Vec<Part> = parts
            .into_iter()
            .enumerate()
            .map(|(i, mut p)| {
                p.name = format!("Leg {i}");
                p
            })
            .collect();
        let plan = super::plan(parts, &odd, &BTreeMap::new(), &metric());
        assert_eq!(plan.buy.len(), 1);
        assert_eq!(bought_line(&plan.buy[0], &odd), None);
    }

    #[test]
    fn a_budget_is_typed_like_a_price_or_is_only_what_you_have() {
        let b = budget_from(" $150 ", false, "GBP").unwrap().unwrap();
        assert_eq!((b.cap_minor, b.currency.as_str()), (15000, "USD"));
        assert!(!b.spend_only_if_needed);
        assert_eq!(budget_text(&b), "$150.00");
        let b = budget_from("80", false, "GBP").unwrap().unwrap();
        assert_eq!(
            (b.cap_minor, b.currency.as_str()),
            (8000, "GBP"),
            "no currency: the rack's"
        );
        let only = budget_from("$150", true, "$").unwrap().unwrap();
        assert!(only.spend_only_if_needed && only.cap_minor == 0);
        assert_eq!(only.currency, "USD");
        assert_eq!(budget_text(&only), "");
        assert_eq!(
            budget_from("  ", false, "USD"),
            Ok(None),
            "nothing typed: no budget"
        );
        assert!(budget_from("cheap", false, "USD")
            .unwrap_err()
            .contains("not an amount"));
        assert!(budget_from("$0", false, "USD")
            .unwrap_err()
            .contains("Only what I have"));
    }

    #[test]
    fn the_budget_is_held_against_what_is_to_buy_only() {
        let cap = |amount: &str| budget_from(amount, false, "USD").unwrap().unwrap();
        let spend = |text: &str| vec![money::read(text).unwrap()];
        let (words, over) = budget_words(&cap("$150"), &spend("$9.07"), false);
        assert_eq!(words, "Budget: about $9.07 to buy, of $150.00.");
        assert!(!over);
        // Everything from the rack (seen on the frame's screen as "about $-0.00 to buy").
        let (words, over) = budget_words(&cap("$50"), &[], false);
        assert_eq!(words, "Budget: $50.00, and nothing to buy.");
        assert!(!over);
        // Things to buy with no price are not "nothing to buy".
        let (words, _) = budget_words(&cap("$50"), &[], true);
        assert_eq!(words, "Budget: $50.00. What is to buy has no price yet.");
        let only = budget_from("", true, "USD").unwrap().unwrap();
        assert_eq!(
            budget_words(&only, &[], true),
            (
                "Only what you have: some things would need buying, with no price yet.".to_string(),
                true
            )
        );
        let (words, over) = budget_words(&cap("$150"), &spend("$130"), false);
        assert!(words.ends_with("That is most of it.") && !over, "{words}");
        let (words, over) = budget_words(&cap("$150"), &spend("$160"), true);
        assert!(over);
        assert!(words.contains("Over by about $10.00."), "{words}");
        assert!(
            words.ends_with("Some things to buy have no price yet."),
            "{words}"
        );
        let only = budget_from("", true, "USD").unwrap().unwrap();
        assert_eq!(
            budget_words(&only, &spend("$9.07"), false),
            (
                "Only what you have: about $9.07 more would be needed.".to_string(),
                true
            )
        );
        assert!(!budget_words(&only, &[], false).1);
        let (words, over) = budget_words(&cap("$150"), &spend("\u{a3}20"), false);
        assert!(words.contains("not compared") && !over, "{words}");
    }

    #[test]
    fn parts_are_read_from_solidcrafts_measure_thinnest_side_first() {
        let measured = json!({"bodies": [
            {"name": "Post 1", "material": "Pine",
             "bbox": {"min": [0.0, 0.0, 0.0], "max": [838.2, 88.9, 38.1]}},
            {"name": "Flat", "bbox": {"min": [0.0, 0.0, 5.0], "max": [10.0, 10.0, 5.0]}},
            {"name": "No box"},
        ]});
        let parts = parts_from_measure(&measured);
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].size, [38.1, 88.9, 838.2]);
        assert_eq!(parts[0].material, "Pine");
        assert_eq!(
            parts[0].words(&metric()),
            "38.1 \u{d7} 88.9 \u{d7} 838.2 mm"
        );
        assert!(parts_from_measure(&json!({})).is_empty());
    }

    /// The frame script builds 18 pine parts in SolidCraft, and its own measure gives the sizes
    /// the worked example uses.
    #[test]
    fn the_frame_script_builds_the_worked_examples_parts() {
        let mut d = crate::design::Design::from_script("Frame", &frame_script()).unwrap();
        let parts = d.parts();
        assert_eq!(parts.len(), 18);
        let posts: Vec<&Part> = parts
            .iter()
            .filter(|p| p.name.starts_with("Post"))
            .collect();
        assert_eq!(posts.len(), 4);
        assert!(
            (posts[0].size[2] - 33.0 * IN).abs() < 1e-6,
            "{:?}",
            posts[0].size
        );
        assert!(parts.iter().all(|p| p.material == "Pine"), "{:?}", parts[0]);
    }
}
