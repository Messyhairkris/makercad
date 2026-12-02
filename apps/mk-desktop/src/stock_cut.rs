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
//!   fewer boards when there are few pieces), the saw's kerf counted and offcuts of 150 mm or more
//!   kept; sheets in strips ripped the length of the sheet and cut across (every cut edge to edge,
//!   as a circular saw makes them). Part lengths run along the grain: parts are not turned.
//! - **Buying** (doc 08 §8.7): what does not fit what there is, in the fewest standard lengths
//!   (8, 10 or 12 ft) or 4 x 8 ft sheets that hold it.

use std::collections::BTreeMap;

use egui::{vec2, Align, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense, Stroke, Ui};
use mk_inventory::library::Material as Line;
use mk_inventory::quickadd::{quick_add, Item, Kind as Form};
use serde_json::{json, Value};

use crate::materials;
use crate::quest_screen::{accent_button, card, muted, plain_button};
use crate::theme::{self, Palette};

/// The saw's kerf (mm): a circular saw's ⅛ inch, until each cut knows its tool (doc 08 §8.6).
pub const KERF_MM: f64 = 3.2;
/// An offcut at least this long (mm) goes back on the rack (doc 08 §8.4: 6 inches).
pub const USABLE_MM: f64 = 150.0;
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

    /// Its size as a person reads it: "38 × 89 × 838 mm".
    pub fn words(&self) -> String {
        let [t, w, l] = self.size;
        format!("{} \u{d7} {} \u{d7} {} mm", mm(t), mm(w), mm(l))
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

    /// One board or sheet of it: "pine board 38 × 89 mm, 914 mm long".
    pub fn one(&self) -> String {
        match self.shape {
            Shape::Board {
                section: (a, b),
                length,
            } => format!(
                "{} board {} \u{d7} {} mm, {} mm long",
                self.stuff(),
                mm(a),
                mm(b),
                mm(length)
            ),
            Shape::Sheet {
                thickness,
                sides: (a, b),
            } => format!(
                "{} sheet {} mm, {} \u{d7} {} mm",
                self.stuff(),
                mm(thickness),
                mm(a),
                mm(b)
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
    /// A board's offcut at the far end (mm); a sheet's is not counted.
    pub offcut: f64,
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

/// The cut plan for `parts` from `sources`, with what the person chose.
pub fn plan(parts: Vec<Part>, sources: &[Source], choices: &BTreeMap<String, Choice>) -> Plan {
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
        let used = lay_out(source, &mine, Some(source.qty));
        if !used.short.is_empty() {
            let short: Vec<&Part> = mine
                .iter()
                .copied()
                .filter(|p| used.short.contains(&p.name))
                .collect();
            buy.extend(to_buy(source, &short));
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
            .entry(format!("{stuff} for a part {}", part.words()))
            .or_default()
            .push(part.name.clone());
    }
    for (what, names) in loose {
        buy.push(Buy {
            qty: names.len(),
            what,
            parts: names,
        });
    }
    Plan {
        parts,
        from,
        uses,
        buy,
    }
}

/// Lays `parts` out on `count` of `source`'s boards or sheets (None: as many as it takes).
fn lay_out(source: &Source, parts: &[&Part], count: Option<u32>) -> Use {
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
            let laid = mk_nest::lay_out(&stock, &wanted, KERF_MM, USABLE_MM);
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
                            at += KERF_MM.min(length - at).max(0.0);
                            cut
                        })
                        .collect();
                    Piece {
                        length,
                        width: wide,
                        cuts,
                        offcut: b.offcut,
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
            let (pieces, short) = strips((a, b), n as usize, parts);
            let area: f64 = pieces
                .iter()
                .flat_map(|s| &s.cuts)
                .map(|c| c.length * c.width)
                .sum();
            let total = pieces.len() as f64 * a * b;
            Use {
                source: 0,
                pieces,
                of: n,
                waste: if total > 0.0 { 1.0 - area / total } else { 0.0 },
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
/// left along it), else a new strip on the first sheet with room across, else a new sheet.
fn strips(sheet: (f64, f64), count: usize, parts: &[&Part]) -> (Vec<Piece>, Vec<String>) {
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
                    row.used = (row.used + l + KERF_MM).min(long);
                    placed = true;
                    break 'sheets;
                }
            }
            if *next + w <= side + 1e-6 {
                piece.cuts.push(cut(0.0, *next));
                rows.push(Strip {
                    across: *next,
                    width: w,
                    used: (l + KERF_MM).min(long),
                });
                *next = (*next + w + KERF_MM).min(side);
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
                },
                vec![Strip {
                    across: 0.0,
                    width: w,
                    used: (l + KERF_MM).min(long),
                }],
                (w + KERF_MM).min(side),
            ));
            placed = true;
        }
        if !placed {
            short.push(part.name.clone());
        }
    }
    (sheets.into_iter().map(|(p, _, _)| p).collect(), short)
}

/// What to buy for the parts that did not fit on `source`: the same stuff, in the fewest
/// standard boards (the least length, then the fewest) or 4 x 8 ft sheets.
fn to_buy(source: &Source, short: &[&Part]) -> Vec<Buy> {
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
                    let laid = lay_out(&sold, short, None);
                    let n = laid.pieces.len();
                    laid.short
                        .is_empty()
                        .then_some((n as f64 * length, n, words))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            match best {
                Some((_, qty, words)) => vec![Buy {
                    qty,
                    what: format!(
                        "{} board {} \u{d7} {} mm, {words}",
                        source.stuff(),
                        mm(section.0),
                        mm(section.1)
                    ),
                    parts: names,
                }],
                None => vec![Buy {
                    qty: short.len(),
                    what: format!(
                        "{} longer than a 12 ft board: glue it up, or change the part",
                        source.stuff()
                    ),
                    parts: names,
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
            let laid = lay_out(&sold, short, None);
            let mut out = Vec::new();
            if !laid.pieces.is_empty() {
                out.push(Buy {
                    qty: laid.pieces.len(),
                    what: format!(
                        "{} sheet {} mm, 1220 \u{d7} 2440 mm (4 \u{d7} 8 ft)",
                        source.stuff(),
                        mm(thickness)
                    ),
                    parts: names
                        .iter()
                        .filter(|n| !laid.short.contains(n))
                        .cloned()
                        .collect(),
                });
            }
            if !laid.short.is_empty() {
                out.push(Buy {
                    qty: laid.short.len(),
                    what: format!("{} larger than a 4 \u{d7} 8 ft sheet", source.stuff()),
                    parts: laid.short,
                });
            }
            out
        }
    }
}

impl Plan {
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
                "{loose} part{} to buy for",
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

/// The kept plan as the project file has it: each part and what it is cut from.
pub fn plan_json(plan: &Plan, sources: &[Source], choices: &BTreeMap<String, Choice>) -> Vec<u8> {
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
    serde_json::to_vec_pretty(&json!({ "version": 1, "parts": parts })).unwrap_or_default()
}

/// What a kept plan says was chosen, and the parts it was kept for (sorted).
pub fn read_plan(bytes: &[u8]) -> (BTreeMap<String, Choice>, Vec<String>) {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return (BTreeMap::new(), Vec::new());
    };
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
    (choices, names)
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
}

impl StockCut {
    /// A plan for `parts` from `sources`, with what was chosen before.
    pub fn new(
        stamp: u64,
        parts: Vec<Part>,
        sources: Vec<Source>,
        choices: BTreeMap<String, Choice>,
        kept: Option<Vec<String>>,
    ) -> Self {
        let plan = plan(parts, &sources, &choices);
        Self {
            stamp,
            design: 0,
            sources,
            choices,
            plan,
            kept,
            hint: None,
        }
    }

    /// Changes what a part is cut from, and lays the cuts out again.
    pub fn choose(&mut self, part: &str, choice: Choice) {
        if choice == Choice::Auto {
            self.choices.remove(part);
        } else {
            self.choices.insert(part.to_string(), choice);
        }
        let parts = std::mem::take(&mut self.plan.parts);
        self.plan = plan(parts, &self.sources, &self.choices);
    }

    /// Whether the plan kept is for the parts the design has now.
    pub fn is_kept(&self) -> bool {
        self.kept.as_ref() == Some(&self.plan.names()) && !self.plan.parts.is_empty()
    }

    /// The bytes to keep in the project, and marks it kept.
    pub fn keep(&mut self) -> Vec<u8> {
        self.kept = Some(self.plan.names());
        plan_json(&self.plan, &self.sources, &self.choices)
    }
}

/// What the person did on the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CutAction {
    /// "Keep this cut plan".
    Keep,
    /// "Open My workshop" (to add stock).
    Workshop,
}

/// Draws Stock & Cut.
pub fn show(ui: &mut Ui, cut: &mut StockCut, p: &Palette) -> Option<CutAction> {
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
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("What it's cut from")
                                    .size(22.0)
                                    .strong()
                                    .color(p.ink),
                            );
                            muted(
                                ui,
                                p,
                                &format!(
                                    "Each part from a board or sheet you have; the cuts laid out \
                                     with a {KERF_MM} mm saw kerf, offcuts of {USABLE_MM:.0} mm or \
                                     more kept, and what is short to buy."
                                ),
                            );
                        });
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
                        });
                    });
                    if let Some(hint) = &cut.hint {
                        muted(ui, p, hint);
                    }
                    ui.add_space(8.0);
                    if cut.plan.parts.is_empty() {
                        card(ui, p, |ui| {
                            muted(ui, p, "There are no parts yet: make one solid first.");
                        });
                        return;
                    }
                    // The picture first (the meter and the cuts), then what to buy, then the
                    // parts with their choices.
                    card(ui, p, |ui| meter(ui, cut, p));
                    ui.add_space(10.0);
                    card(ui, p, |ui| cuts(ui, cut, p));
                    ui.add_space(10.0);
                    card(ui, p, |ui| shopping(ui, cut, p));
                    ui.add_space(10.0);
                    card(ui, p, |ui| chosen = parts_table(ui, cut, p));
                });
        });
    if let Some((part, choice)) = chosen {
        cut.choose(&part, choice);
    }
    action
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
                egui::Label::new(RichText::new(s.one()).size(13.0).color(p.ink)).truncate(),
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
            if !u.keep.is_empty() {
                words.push_str(&format!(
                    " \u{b7} {} offcut{} to keep",
                    u.keep.len(),
                    if u.keep.len() == 1 { "" } else { "s" }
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
    if cut.sources.is_empty() {
        muted(
            ui,
            p,
            "No boards or sheets with sizes yet: add them in My workshop (\u{201c}15 pine 2x4s, 3 \
             foot\u{201d}).",
        );
    }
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
                ui.label(RichText::new(part.words()).size(13.0).color(p.ink));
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
                    .map_or("Buy it".to_string(), |s| fit_words(part, s));
                egui::ComboBox::from_id_salt(("cut-from", &part.name))
                    .width(360.0)
                    .selected_text(now)
                    .show_ui(ui, |ui| {
                        for (i, s) in cut.sources.iter().enumerate() {
                            if fit(part, s).is_none() || !kind_allows(part, s) {
                                continue;
                            }
                            if ui
                                .selectable_label(*from == Some(i), fit_words(part, s))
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
fn fit_words(part: &Part, s: &Source) -> String {
    let whose = if s.workshop { "" } else { ", this project's" };
    match fit(part, s) {
        Some(Fit::Rip) => format!("{}{whose} (rip it narrower)", s.one()),
        _ => format!("{}{whose}", s.one()),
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
        ui.label(RichText::new(s.one()).size(13.0).strong().color(p.ink));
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
                        draw_piece(ui, rect, piece, scale, s, p, true);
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
                        draw_piece(ui, rect, piece, scale, s, p, false);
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

/// One board (a bar) or sheet (a rectangle) with its cuts.
fn draw_piece(
    ui: &mut Ui,
    rect: Rect,
    piece: &Piece,
    scale: f32,
    s: &Source,
    p: &Palette,
    board: bool,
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
    if board && piece.offcut >= USABLE_MM {
        let keep = Rect::from_min_max(
            egui::pos2(rect.right() - piece.offcut as f32 * scale, rect.top()),
            rect.right_bottom(),
        );
        painter.rect_filled(keep, 0.0, p.chip);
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
        painter.rect_filled(r, 0.0, s.colour());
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

fn shopping(ui: &mut Ui, cut: &StockCut, p: &Palette) {
    heading(ui, p, "To buy");
    if cut.plan.buy.is_empty() {
        muted(ui, p, "Nothing: every part comes from what you have.");
        return;
    }
    for b in &cut.plan.buy {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("{} \u{d7} {}", b.qty, b.what))
                    .size(13.0)
                    .strong()
                    .color(p.ink),
            );
            ui.label(
                RichText::new(format!("for {}", b.parts.join(", ")))
                    .size(13.0)
                    .color(p.muted),
            );
        });
    }
    muted(
        ui,
        p,
        "Prices and \u{201c}on order\u{201d} come with the next slice; nothing is looked up.",
    );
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

#[cfg(test)]
mod tests {
    use super::*;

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
        }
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
        let plan = plan(frame_parts(), &rack, &BTreeMap::new());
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
                assert!((gap - KERF_MM).abs() < 1e-9, "{gap}");
            }
            let last = piece.cuts.last().unwrap();
            assert!(last.at + last.length <= piece.length + 1e-9);
        }
    }

    #[test]
    fn what_does_not_fit_is_bought_in_the_fewest_standard_boards() {
        // Only 5 boards: the 4 posts take 4, and 14 rails need more.
        let rack = vec![board("w1", "Pine", TWO_BY_FOUR, 36.0 * IN, 5)];
        let plan = plan(frame_parts(), &rack, &BTreeMap::new());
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
        let total: f64 = u.short.len() as f64 * KERF_MM
            + frame_parts()
                .iter()
                .filter(|p| u.short.contains(&p.name))
                .map(|p| p.size[2])
                .sum::<f64>();
        assert!(b.qty as f64 * length >= total - KERF_MM * b.qty as f64);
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
        let plan = plan(vec![walnut], &rack, &BTreeMap::new());
        assert_eq!(plan.from, [None]);
        assert_eq!(plan.buy.len(), 1);
        assert!(
            plan.buy[0].what.starts_with("walnut for a part 38.1"),
            "{}",
            plan.buy[0].what
        );
    }

    #[test]
    fn a_choice_moves_a_part_and_buy_takes_it_off_the_rack() {
        let rack = vec![
            board("w1", "Pine", TWO_BY_FOUR, 914.4, 2),
            board("w2", "Pine", TWO_BY_FOUR, 2438.4, 1),
        ];
        let parts = vec![part("Leg", [38.1, 88.9, 800.0], "Pine")];
        let mut cut = StockCut::new(1, parts, rack, BTreeMap::new(), None);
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
        let plan = plan(parts, &ply, &BTreeMap::new());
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
        let plan = super::plan(plan.parts, &full, &BTreeMap::new());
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
        let mut cut = StockCut::new(1, parts, rack, BTreeMap::new(), None);
        cut.choose("Arm", Choice::Buy);
        assert!(!cut.is_kept());
        let bytes = cut.keep();
        assert!(cut.is_kept());
        let (choices, names) = read_plan(&bytes);
        assert_eq!(names, ["Arm", "Leg"]);
        assert_eq!(choices.get("Arm"), Some(&Choice::Buy));
        assert_eq!(choices.get("Leg"), None, "auto is not a choice");
        assert_eq!(read_plan(b"not json"), (BTreeMap::new(), Vec::new()));
        // A design with another part is a plan not kept for it.
        cut.plan
            .parts
            .push(part("Seat", [19.0, 300.0, 400.0], "Pine"));
        assert!(!cut.is_kept());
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
        assert_eq!(parts[0].words(), "38.1 \u{d7} 88.9 \u{d7} 838.2 mm");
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
