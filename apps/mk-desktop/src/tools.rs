//! The first modelling tools, as task panels (doc 19: S2.4, register P3), each the real command a
//! step of the strip names (S10.5: the journey *is* the first use of each tool).
//!
//! * **Draw the outline**: a rectangle on the bench top, dragged on the grid (snapped to it) or
//!   typed as a width and a depth around the origin. A dashed preview shows it before it is drawn.
//!   It runs SolidCraft's own sketch commands, as one undo step (S10.13), with its sides driven by
//!   named sizes.
//! * **Make it solid**: pulls the outline up by a height (`solid.extrude`), one undo step.
//! * **Change a size**: every named size of the design, changed in place with the same effect
//!   (S10.4: an answer stays editable at any time), all at once, one undo step.
//!
//! Every size is typed any way the maker likes and kept in the project's measuring system (D34,
//! `quantity.rs`). Every field starts with an answer, so Enter, Enter goes straight through
//! (S10.4): Enter in a box keeps it, Enter outside one runs the panel. Escape closes it.

use egui::{vec2, Align, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Ui};
use mk_units::system::{self, System};

use crate::design::{
    cams, contact, dowel_depths, edge_segments, joint_places, pockets, wood_screws, Contact, Edges,
    LetIn, PartBox, PickedEdge, Plane, Pull, Side, Size, Top, WoodScrew, CAM_FROM_END,
};
use crate::drafting;
use crate::hatch;
use crate::materials::{self, Kind};
use crate::quantity;
use crate::quest_screen::{accent_button, plain_button};
use crate::space::{self, Space};
use crate::theme::{self, Palette};

/// The largest size a tool takes, in millimetres (a 10 m room is the biggest thing MakerCAD
/// stages; past that a typo is likelier than a design).
pub const MAX_MM: f64 = 10_000.0;

/// A tool with a task panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    /// A rectangle on the bench top.
    Outline,
    /// Pull the outline up into a body.
    Solid,
    /// Change the design's named sizes.
    Sizes,
    /// A hole straight down through the part, placed on its top.
    Hole,
    /// Round the part's edges over.
    Round,
    /// Take the part's edges off at a slant (a chamfer).
    Bevel,
    /// Let one part into another it touches: a dado or a rabbet (doc 21).
    LetIn,
    /// Dowels across where two parts touch (doc 21).
    Dowels,
    /// Wood screws through one part into the end of another: a butt joint (doc 21).
    Screws,
    /// Pocket screws from the underside of one part into another, as a pocket-hole jig (doc 21).
    Pockets,
    /// Knock-down cam locks: a cam set into one part, its bolt screwed into the other (doc 21).
    Cams,
    /// A round outline on the bench top.
    Circle,
    /// An outline of straight sides through corners clicked one by one.
    Shape,
    /// What the project is called and what it is for: the journey's first question, asked
    /// over the canvas (doc 19 S10.1).
    Intent,
    /// What the part is made of (doc 20): a kind from the starter catalogue.
    Material,
    /// The space it has to fit in (the journey's second stage, asked over the canvas).
    Space,
}

/// The goal Enter keeps when nothing was typed (S10.4: every question has a default).
pub const DEFAULT_GOAL: &str = "Something to make";

impl Tool {
    /// The panel's heading, the same words as the step that opens it.
    pub fn heading(self) -> &'static str {
        match self {
            Tool::Outline => "Draw the outline",
            Tool::Solid => "Make it solid",
            Tool::Sizes => "Change a size",
            Tool::Hole => crate::design::HOLE_LABEL,
            Tool::Round => crate::design::ROUND_LABEL,
            Tool::Bevel => crate::design::BEVEL_LABEL,
            Tool::LetIn => "Dado or rabbet",
            Tool::Dowels => crate::design::DOWELS_LABEL,
            Tool::Screws => crate::design::SCREWS_LABEL,
            Tool::Pockets => crate::design::POCKETS_LABEL,
            Tool::Cams => crate::design::CAMS_LABEL,
            Tool::Circle => crate::design::CIRCLE_LABEL,
            Tool::Shape => crate::design::SHAPE_LABEL,
            Tool::Intent => "What it is for",
            Tool::Material => crate::design::MATERIAL_LABEL,
            Tool::Space => space::HEADING,
        }
    }

    /// Whether the tool works on the part's edges (Round over, Bevel): it asks which edges, and a
    /// click on the part can pick them.
    pub fn takes_edges(self) -> bool {
        matches!(self, Tool::Round | Tool::Bevel)
    }

    /// What the panel's button says: the verb, so the button names what will happen (S7.3).
    pub fn verb(self) -> &'static str {
        match self {
            Tool::Outline | Tool::Circle | Tool::Shape => "Draw it",
            Tool::Solid => "Make it solid",
            Tool::Sizes => "Change it",
            Tool::Hole => "Drill it",
            Tool::Round => "Round it",
            Tool::Bevel => "Bevel it",
            Tool::LetIn => "Let it in",
            Tool::Dowels => "Add the dowels",
            Tool::Screws => "Screw it together",
            Tool::Pockets => "Drill the pockets",
            Tool::Cams => "Fit the cam locks",
            Tool::Intent => "Keep it",
            Tool::Material => "Make it of this",
            Tool::Space => "Keep it",
        }
    }

    /// One line under the heading: what the tool does and where.
    fn lead(self) -> &'static str {
        match self {
            Tool::Outline => {
                "Drag on the grid to draw a rectangle (it snaps to the grid), or type the sizes \
                 any way you like. Enter keeps each one; right-drag turns the view."
            }
            Tool::Solid => {
                "Pull the outline up to make a part as thick as this. A board's thickness is a \
                 good start."
            }
            Tool::Sizes => {
                "Every size you have given, as it is now. Change any of them; the part follows, \
                 and one Undo puts them all back."
            }
            Tool::Hole => {
                "Click on the top of the part to place a hole (it snaps to the grid), or type \
                 where it goes, measured from the edges as you would mark it. Size it for a \
                 screw, and let it go right through or stop short."
            }
            Tool::Round => {
                "Round the edges over, as a round-over bit or sandpaper would, so they are kind \
                 to hands. Pick which edges, or click them on the part, and how round."
            }
            Tool::Bevel => {
                "Take the edges off at a slant, as a block plane or a sanding block would. Pick \
                 which edges, or click them on the part, and how far back from the edge."
            }
            Tool::LetIn => {
                "Let one part into another it touches, as a shelf into a side: a groove is cut \
                 exactly its size and it goes in by the depth. Across the middle it is a dado, \
                 at the edge a rabbet."
            }
            Tool::Dowels => {
                "Join two parts that touch with wooden dowels, as a dowel jig would: a hole in \
                 each, centred where they meet. Pick the two parts, how thick and how long."
            }
            Tool::Screws => {
                "Join two parts that touch with wood screws, as a butt joint: through one, \
                 countersunk for the head, into the end of the other, with a pilot hole for \
                 each. Pick the two parts, the screw and how long."
            }
            Tool::Pockets => {
                "Join two parts with pocket screws, as a pocket-hole jig would: angled pockets \
                 drilled into the underside of one part, each screw driven out of its end into \
                 the other. Nothing shows on the other part's far face."
            }
            Tool::Cams => {
                "Knock-down fittings, as flat-pack furniture has them: a round cam set into the \
                 underside of one part and a bolt screwed into the other, so it comes apart \
                 again. Pick the two parts and how far the cam sits from the end."
            }
            Tool::Circle => {
                "Drag on the grid from the middle outward to draw a circle (it snaps to the \
                 grid), or type how wide it is. Enter keeps it; right-drag turns the view."
            }
            Tool::Shape => {
                "Click each corner on the grid in turn (they snap to it); the last one joins back \
                 to the first. Three corners make a triangle; an L or a bracket takes six."
            }
            Tool::Intent => {
                "Give it a name and say in a line what it is for. Enter keeps what is here; \
                 you can change either at any time from the rail."
            }
            Tool::Material => {
                "Pick what the part is cut or printed from. Its look and its weight follow at \
                 once, and the cut list and the checks will use it."
            }
            Tool::Space => {
                "The space it has to go in: an alcove, a shelf, a spot on the bench. Measure it; \
                 it is drawn round the part, and you see at once whether the part fits."
            }
        }
    }
}

/// What the task panel asks the shell to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Draw a rectangle this wide and deep (mm), centred on `centre` (mm) on the bench top.
    Outline {
        centre: (f64, f64),
        width_mm: f64,
        depth_mm: f64,
    },
    /// Pull the outline up by this much (mm).
    Solid { height_mm: f64 },
    /// Set these named sizes (name, mm). Only the ones that changed.
    Sizes(Vec<(String, f64)>),
    /// Drill a hole this wide (mm) straight down from `at` (mm, on the part's top), right
    /// through, or `depth_mm` deep when it stops short.
    Hole {
        at: (f64, f64, f64),
        diameter_mm: f64,
        depth_mm: Option<f64>,
    },
    /// Round these edges of the part over by this radius (mm); `picked` are the clicked ones
    /// when `edges` is [`Edges::Picked`].
    Round {
        edges: Edges,
        radius_mm: f64,
        picked: Vec<PickedEdge>,
    },
    /// Bevel these edges of the part, this far back from each (mm) along both faces; `picked`
    /// as for `Round`.
    Bevel {
        edges: Edges,
        distance_mm: f64,
        picked: Vec<PickedEdge>,
    },
    /// Let the part `inner` into the part `outer` this deep (mm): a dado or a rabbet.
    LetIn {
        inner: String,
        outer: String,
        depth_mm: f64,
    },
    /// Dowels this thick and long (mm) across where `inner` meets `outer`.
    Dowels {
        inner: String,
        outer: String,
        diameter_mm: f64,
        length_mm: f64,
    },
    /// `screw` screws this long (mm) through `outer` into the end of `inner`: a butt joint.
    Screws {
        inner: String,
        outer: String,
        screw: WoodScrew,
        length_mm: f64,
    },
    /// Pocket screws this long (mm) from pockets in `inner` into `outer`.
    Pockets {
        inner: String,
        outer: String,
        length_mm: f64,
    },
    /// Cam locks set into `inner` this far (mm) from its end, their bolts into `outer`.
    Cams {
        inner: String,
        outer: String,
        from_end_mm: f64,
    },
    /// Draw a circle this wide (mm), centred on `centre` (mm) on the bench top.
    Circle {
        centre: (f64, f64),
        diameter_mm: f64,
    },
    /// Draw a closed outline of straight sides through these corners (mm), in order.
    Shape { corners: Vec<(f64, f64)> },
    /// The project is called `name` and is for `goal`.
    Intent { name: String, goal: String },
    /// The part is made of this kind (doc 20).
    Material { kind: &'static Kind },
    /// It has to fit in this space; `None`: it has no fixed space.
    Space(Option<Space>),
    /// Close the panel; nothing changes.
    Cancel,
}

/// One size box in a panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// The size's name in the design ("width"), or the tool's own name for it.
    pub name: String,
    /// What it measures, in a maker's words, shown above the box.
    pub label: String,
    /// The box's text, as typed.
    pub text: String,
    /// What it was when the panel opened, in mm (for "Change a size": only changes are sent).
    pub was_mm: f64,
}

/// An open task panel: which tool, and its sizes as typed.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskPanel {
    /// The tool.
    pub tool: Tool,
    /// The project's measuring system: sizes are shown and kept in it.
    pub system: System,
    /// The size boxes, in order.
    pub rows: Vec<Row>,
    /// Where the outline's middle is, on the bench top (mm): the origin, or where it was dragged.
    pub centre: (f64, f64),
    /// Where a drag on the view began, on the bench top (mm), while it lasts.
    pub drag_from: Option<(f64, f64)>,
    /// The part a hole goes into or whose edges are rounded (its box).
    pub top: Option<Top>,
    /// Which edges "Round over" takes.
    pub edges: Edges,
    /// Why the last attempt was refused, if it was (S7.5: what, why, what to do).
    pub refused: Option<String>,
    /// A hole stops short of going through (its depth is the fourth box).
    pub stops_short: bool,
    /// The screw a hole was sized for, if one was picked ("M4"): it filled in the diameter.
    pub screw: Option<&'static str>,
    /// The edges clicked for "Round over", in the order they were clicked.
    pub picked: Vec<PickedEdge>,
    /// The edge under the pointer, which a click would pick.
    pub hover: Option<PickedEdge>,
    /// The side of the part an outline, circle or shape is drawn on; `None`: the bench.
    pub on: Option<Side>,
    /// "Where it goes": the box round everything drawn (mm: least and greatest corner), which
    /// the space is checked against and drawn round.
    pub extent: Option<([f64; 3], [f64; 3])>,
    /// What "Make it solid" makes of the outline.
    pub pull: Pull,
    /// "Shape from points": the corners clicked so far (mm), in order.
    pub corners: Vec<(f64, f64)>,
    /// Where the pointer is over the drawing level (mm, snapped): the next corner's place.
    pub next: Option<(f64, f64)>,
    /// "What it is for": the name and the goal as typed.
    pub name_text: String,
    pub goal_text: String,
    /// "What it's made of": the kind picked, what the search box holds, and the part's volume
    /// (mm³), so its weight shows before anything changes.
    pub kind: Option<&'static Kind>,
    pub search_text: String,
    pub volume_mm3: Option<f64>,
    /// "Dado or rabbet": the parts' boxes, and which two (the one let in, the one it goes into).
    pub parts: Vec<PartBox>,
    pub pair: (usize, usize),
    /// "Screws": the screw picked, from the household sizes of the project's system.
    pub wood_screw: Option<WoodScrew>,
    /// A joint's panel: which chooser a click on a part fills next (0 the part let in, 1 the part
    /// it goes into).
    pub next_pick: usize,
    /// A joint's panel: the workshop's tools that can be used (each its taxonomy kind and its
    /// name; tools only wished for left out), to say what the joint is made with.
    pub workshop: Vec<(String, String)>,
}

/// What a material panel says with no part.
pub const NOTHING_TO_MAKE_OF: &str =
    "There is no part to say the material of yet: draw the outline and make it solid first.";

/// A material swatch: its colour and its hatch (S3.13), its name, picked or not. A click picks
/// it.
fn swatch(ui: &mut Ui, p: &Palette, kind: &Kind, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(128.0, 26.0), egui::Sense::click());
    let painter = ui.painter_at(rect);
    if on || response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(theme::radius::SMALL), p.chip);
    }
    let chip = egui::Rect::from_min_size(rect.min + vec2(4.0, 5.0), vec2(16.0, 16.0));
    let round = CornerRadius::same(theme::radius::SMALL);
    let fill = theme::material_swatch(kind.color);
    hatch::paint(
        &painter,
        chip,
        round,
        fill,
        hatch::of(Some(kind)),
        theme::INK,
    );
    painter.rect_stroke(
        chip,
        round,
        Stroke::new(theme::line::HAIR, p.line),
        egui::StrokeKind::Inside,
    );
    painter.text(
        chip.right_center() + vec2(6.0, 0.0),
        egui::Align2::LEFT_CENTER,
        kind.name,
        egui::FontId::proportional(theme::size::BODY),
        p.ink,
    );
    if on {
        painter.rect_stroke(
            rect,
            CornerRadius::same(theme::radius::SMALL),
            Stroke::new(theme::line::EDGE, p.ink),
            egui::StrokeKind::Inside,
        );
    }
    response.on_hover_text(format!(
        "{} \u{b7} {:.2} g/cm\u{b3}",
        kind.name, kind.density
    ))
}

/// What a shape panel says until it has enough corners to close.
pub const TOO_FEW_CORNERS: &str =
    "A shape needs at least three corners. Click them on the grid, one after another.";

/// What a round-over or bevel panel set to "The ones I click" says before any edge is clicked.
pub const NOTHING_PICKED: &str =
    "Click the edges on the part. A click picks one; a second click on it puts it back.";

/// The screws a hole can be sized for: the metric sizes a household drawer holds.
pub const SCREWS: [&str; 5] = ["M3", "M4", "M5", "M6", "M8"];

/// The hole a screw passes through freely: ISO 273's normal fit, from SolidCraft's own table.
pub fn screw_clearance(screw: &str) -> Option<f64> {
    solidcraft_engine::cmd::clearance_diameter(screw, "normal")
}

/// What a hole panel says with no part to go into.
const NOTHING_TO_DRILL: &str =
    "There is no part to drill yet: draw the outline and make it solid first.";

/// What a round-over panel says with no part.
const NOTHING_TO_ROUND: &str =
    "There is no part to round over yet: draw the outline and make it solid first.";

/// What a bevel panel says with no part.
const NOTHING_TO_BEVEL: &str =
    "There is no part to bevel yet: draw the outline and make it solid first.";

/// What a dado or rabbet panel says without two parts that touch.
const NOTHING_TO_LET_IN: &str =
    "A dado or a rabbet needs two parts that touch: make a second part against the first.";

/// What a dowels panel says without two parts that touch.
const NOTHING_TO_DOWEL: &str =
    "Dowels need two parts that touch: make a second part against the first.";

/// The dowel a joint starts with (doc 21 §21.2): the thickest standard dowel no more than half as
/// thick as the part let in (6, 8, 10 or 12 mm; 1/4, 5/16, 3/8 or 1/2 in), 30 mm (1 1/4 in) long.
pub fn dowel_default(c: &Contact, system: System) -> (f64, f64) {
    let others = [(c.axis + 1) % 3, (c.axis + 2) % 3];
    let thin = others
        .iter()
        .map(|&j| c.hi[j] - c.lo[j])
        .fold(f64::INFINITY, f64::min);
    let (sizes, length): (Vec<f64>, f64) = match system {
        System::Metric => (vec![6.0, 8.0, 10.0, 12.0], 30.0),
        System::Imperial => (
            [4.0, 5.0, 6.0, 8.0]
                .iter()
                .map(|s| s * 25.4 / 16.0)
                .collect(),
            31.75,
        ),
    };
    let fits = sizes.iter().copied().rfind(|&s| s <= thin / 2.0 + 0.01);
    (fits.unwrap_or(sizes[0]), length)
}

/// What a screws panel says without two parts that touch.
const NOTHING_TO_SCREW: &str =
    "Screws need two parts that touch: make a second part against the first.";

/// The screw a butt joint starts with (doc 21 §21.2): 4 mm (#8) through a part 12 mm thick or
/// more, 3.5 mm (#6) through a thinner one, as long as the longest standard length no more than
/// two and a half times that part's thickness (45 mm through 18 mm, 1 3/4 in through 3/4 in).
pub fn screw_default(c: &Contact, system: System) -> (WoodScrew, f64) {
    let screws = wood_screws(system);
    let screw = if c.thick < 12.0 { screws[0] } else { screws[1] };
    let lengths: Vec<f64> = match system {
        System::Metric => vec![
            16.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 60.0, 70.0, 80.0, 100.0,
        ],
        System::Imperial => [
            8.0, 10.0, 12.0, 16.0, 20.0, 24.0, 28.0, 32.0, 40.0, 48.0, 56.0, 64.0,
        ]
        .iter()
        .map(|s| s * 25.4 / 16.0)
        .collect(),
    };
    let longer = |l: &f64| *l > c.thick + 0.01;
    let length = lengths
        .iter()
        .copied()
        .rfind(|l| longer(l) && *l <= c.thick * 2.5 + 0.01)
        .or_else(|| lengths.iter().copied().find(longer))
        .unwrap_or(c.thick * 2.5);
    (screw, length)
}

/// A length as inches in 64ths, reduced (11/64"): how a drill bit for a screw is marked.
fn in_64ths(mm: f64) -> String {
    let (mut n, mut d) = ((mm / 25.4 * 64.0).round() as u32, 64);
    while n % 2 == 0 && d > 1 {
        n /= 2;
        d /= 2;
    }
    format!("{n}/{d}\"")
}

/// What a pocket screws panel says without two parts that touch.
const NOTHING_TO_POCKET: &str =
    "Pocket screws need two parts that touch: make a second part against the first.";

/// How thick the part let in is where it meets the other: the thin side of where they touch (mm).
fn across(c: &Contact) -> f64 {
    [(c.axis + 1) % 3, (c.axis + 2) % 3]
        .iter()
        .map(|&j| c.hi[j] - c.lo[j])
        .fold(f64::INFINITY, f64::min)
}

/// The pocket screw a joint starts with (doc 21 §21.2), by how thick the part with the pockets
/// is, as a jig's chart has it: 25 mm (1 in) under 14 mm, 32 mm (1 1/4 in) to 20 mm, 38 mm
/// (1 1/2 in) to 26 mm, 63 mm (2 1/2 in) for thicker.
pub fn pocket_default(c: &Contact, system: System) -> f64 {
    let t = across(c);
    let i = if t < 14.0 {
        0
    } else if t <= 20.0 + 0.01 {
        1
    } else if t <= 26.0 + 0.01 {
        2
    } else {
        3
    };
    match system {
        System::Metric => [25.0, 32.0, 38.0, 63.0][i],
        System::Imperial => [25.4, 31.75, 38.1, 63.5][i],
    }
}

/// The ways each joint can be made (doc 21 §21.2), any one will do: each way the taxonomy's
/// capabilities it takes (doc 04 §4.3.1), with what to call the tool when the workshop has none.
/// A groove is routed, or sawn and chiselled out: the taxonomy has no capability of its own for a
/// groove (doc 21 named one, `cut.groove`, that it does not have).
pub fn joint_ways(tool: Tool) -> &'static [&'static [(&'static str, &'static str)]] {
    match tool {
        Tool::LetIn => &[
            &[("shape.route", "a router")],
            &[("cut.straight", "a saw"), ("shape.plane", "chisels")],
        ],
        Tool::Dowels => &[&[("drill.hole", "a drill"), ("join.dowel", "a dowel jig")]],
        Tool::Screws => &[&[("drill.hole", "a drill"), ("join.screw", "a screwdriver")]],
        Tool::Pockets => &[&[
            ("drill.pocket", "a pocket-hole jig"),
            ("join.screw", "a screwdriver"),
        ]],
        Tool::Cams => &[&[
            ("drill.hole", "a drill with a 15 mm bit"),
            ("join.screw", "a screwdriver"),
        ]],
        _ => &[],
    }
}

/// "a", "a and b", "a, b and c".
fn and_list(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What a joint's panel says about the workshop (doc 06: say what the tools can make, and why):
/// the tools of `workshop` (each its kind and its name) the first way it has everything for is
/// made with ("With your router."), or what the way it lacks least for still needs ("Needs a
/// dowel jig: not in My workshop yet."). Nothing for a tool that is not a joint, or when the
/// workshop lists no tools at all.
pub fn joint_tools(tool: Tool, workshop: &[(String, String)]) -> Option<String> {
    joint_fit(tool, workshop).map(|(_, say)| say)
}

/// The joints, in the Join group's order: doc 21 §21.2's six, a dado and a rabbet being one
/// command (the parts say which).
pub const JOINTS: [Tool; 5] = [
    Tool::LetIn,
    Tool::Dowels,
    Tool::Screws,
    Tool::Pockets,
    Tool::Cams,
];

/// The joint menu (doc 21 §21.2, doc 06 §6.2): every joint, the ones `workshop`'s tools make
/// first, each with what [`joint_tools`] says about it; the Join group's order otherwise. A joint
/// the tools cannot make stays listed, last, with what it needs. With no tools listed, the Join
/// group's order and nothing said.
pub fn joint_menu(workshop: &[(String, String)]) -> Vec<(Tool, Option<String>)> {
    let mut menu: Vec<_> = JOINTS
        .iter()
        .map(|&t| (t, joint_fit(t, workshop)))
        .collect();
    menu.sort_by_key(|(_, fit)| !fit.as_ref().is_some_and(|(can, _)| *can));
    menu.into_iter()
        .map(|(t, fit)| (t, fit.map(|(_, say)| say)))
        .collect()
}

/// Whether `workshop` has everything one of a joint's ways takes, and what to say about it
/// ([`joint_tools`]).
fn joint_fit(tool: Tool, workshop: &[(String, String)]) -> Option<(bool, String)> {
    if workshop.is_empty() {
        return None;
    }
    let supplier = |cap: &str| {
        workshop.iter().find(|(kind, _)| {
            mk_inventory::taxonomy::tool(kind)
                .is_some_and(|t| t.supplies.iter().any(|s| s.split(':').next() == Some(cap)))
        })
    };
    let mut least: Option<Vec<String>> = None;
    for way in joint_ways(tool) {
        let mut with = Vec::new();
        let mut needs = Vec::new();
        for (cap, called) in way.iter() {
            match supplier(cap) {
                Some((kind, label)) => {
                    // My workshop keeps a tool given no name of its own under its kind's
                    // ("Router"): said mid-sentence, that is "router".
                    let kind_name = mk_inventory::taxonomy::tool(kind).map(|t| t.name);
                    let name = match label.trim() {
                        "" => {
                            kind_name.map_or_else(|| kind.replace('_', " "), |n| n.to_lowercase())
                        }
                        own if kind_name.is_some_and(|n| n.eq_ignore_ascii_case(own)) => {
                            own.to_lowercase()
                        }
                        own => own.to_string(),
                    };
                    if !with.contains(&name) {
                        with.push(name);
                    }
                }
                None => needs.push(called.to_string()),
            }
        }
        if needs.is_empty() {
            return Some((true, format!("With your {}.", and_list(&with))));
        }
        if least.as_ref().is_none_or(|l| needs.len() < l.len()) {
            least = Some(needs);
        }
    }
    least.map(|needs| {
        (
            false,
            format!("Needs {}: not in My workshop yet.", and_list(&needs)),
        )
    })
}

/// What a cam locks panel says without two parts that touch.
const NOTHING_TO_CAM: &str =
    "Cam locks need two parts that touch: make a second part against the first.";

/// The depth a dado or a rabbet starts with (doc 21 §21.2): a third of the part it goes into for
/// a dado, half for a rabbet, rounded down to 0.5 mm or a sixteenth of an inch.
pub fn let_in_default(c: &Contact, system: System) -> f64 {
    let share = match c.kind {
        LetIn::Dado => 3.0,
        LetIn::Rabbet => 2.0,
    };
    let step = match system {
        System::Metric => 0.5,
        System::Imperial => 25.4 / 16.0,
    };
    ((c.thick / share / step + 1e-9).floor() * step).max(step)
}

/// The circle a drag from `a` (its middle) to `b` (mm on the bench top) draws: its middle
/// snapped to `step`, and its diameter, twice the snapped distance, never less than two steps.
pub fn dragged_circle(a: (f64, f64), b: (f64, f64), step: f64) -> ((f64, f64), f64) {
    let centre = (snap(a.0, step), snap(a.1, step));
    let reach = (b.0 - centre.0).hypot(b.1 - centre.1);
    (centre, 2.0 * snap(reach, step).max(step))
}

/// The circle a panel starts with: 100 mm across, or 4 in.
pub fn circle_default(system: System) -> f64 {
    match system {
        System::Metric => 100.0,
        System::Imperial => 101.6,
    }
}

/// The round-over a panel starts with: a small bit's 3 mm, or 1/8 in.
pub fn round_default(system: System) -> f64 {
    match system {
        System::Metric => 3.0,
        System::Imperial => 3.175,
    }
}

/// The bevel a panel starts with: a few strokes of a block plane, 2 mm, or 1/16 in.
pub fn bevel_default(system: System) -> f64 {
    match system {
        System::Metric => 2.0,
        System::Imperial => 1.5875,
    }
}

/// The hole a panel starts with: a wood screw's clearance, 5 mm, or 3/16 in.
pub fn hole_default(system: System) -> f64 {
    match system {
        System::Metric => 5.0,
        System::Imperial => 4.7625,
    }
}

/// The grid a dragged outline snaps to (S3.12's graph paper): 10 mm, or a quarter inch.
pub fn grid_mm(system: System) -> f64 {
    match system {
        System::Metric => 10.0,
        System::Imperial => 6.35,
    }
}

/// `v` to the nearest multiple of `step`.
pub fn snap(v: f64, step: f64) -> f64 {
    (v / step).round() * step
}

/// The rectangle a drag from `a` to `b` (mm on the bench top) draws, its corners snapped to
/// `step`: its middle, width and depth, never smaller than one step either way.
pub fn dragged(a: (f64, f64), b: (f64, f64), step: f64) -> ((f64, f64), f64, f64) {
    let (x0, y0) = (snap(a.0, step), snap(a.1, step));
    let (mut x1, mut y1) = (snap(b.0, step), snap(b.1, step));
    if (x1 - x0).abs() < step {
        x1 = x0 + step;
    }
    if (y1 - y0).abs() < step {
        y1 = y0 + step;
    }
    (
        ((x0 + x1) / 2.0, (y0 + y1) / 2.0),
        (x1 - x0).abs(),
        (y1 - y0).abs(),
    )
}

/// The answers a panel starts with: a board you could hold, in the project's own units.
pub fn defaults(system: System) -> (f64, f64, f64) {
    match system {
        // 300 x 200 mm, 18 mm: a common sheet thickness.
        System::Metric => (300.0, 200.0, 18.0),
        // 12 x 8 in, 3/4 in.
        System::Imperial => (304.8, 203.2, 19.05),
    }
}

impl TaskPanel {
    fn with_rows(tool: Tool, system: System, rows: &[(&str, &str, f64)]) -> Self {
        Self {
            tool,
            system,
            rows: rows
                .iter()
                .map(|(name, label, mm)| Row {
                    name: (*name).to_string(),
                    label: (*label).to_string(),
                    text: system::show(*mm, system),
                    was_mm: *mm,
                })
                .collect(),
            centre: (0.0, 0.0),
            drag_from: None,
            top: None,
            edges: Edges::Top,
            refused: None,
            stops_short: false,
            screw: None,
            picked: Vec::new(),
            hover: None,
            on: None,
            extent: None,
            pull: Pull::NewPart,
            corners: Vec::new(),
            next: None,
            name_text: String::new(),
            goal_text: String::new(),
            kind: None,
            search_text: String::new(),
            volume_mm3: None,
            parts: Vec::new(),
            pair: (0, 0),
            wood_screw: None,
            next_pick: 0,
            workshop: Vec::new(),
        }
    }

    /// "Dado or rabbet" among `parts`: the first two that touch the right way round, let in by
    /// the depth a joint of that kind starts with.
    pub fn let_in(parts: Vec<PartBox>, system: System) -> Self {
        let mut panel = Self::with_rows(Tool::LetIn, system, &[]);
        let n = parts.len();
        panel.parts = parts;
        let first = (0..n)
            .flat_map(|i| (0..n).map(move |j| (i, j)))
            .find(|&(i, j)| i != j && contact(&panel.parts[i], &panel.parts[j]).is_ok());
        panel.pair = first.unwrap_or((usize::from(n > 1), 0));
        if n > 1 {
            panel.rows = vec![Row {
                name: "depth".into(),
                label: "How deep".into(),
                text: String::new(),
                was_mm: 0.0,
            }];
            panel.choose(panel.pair);
        }
        panel
    }

    /// Where the two parts chosen touch, or why they cannot be joined; `None` without two.
    pub fn contact(&self) -> Option<Result<Contact, String>> {
        let (inner, outer) = self.pair;
        if inner == outer {
            return Some(Err("Choose two different parts.".into()));
        }
        Some(contact(self.parts.get(inner)?, self.parts.get(outer)?))
    }

    /// "Dowels" among `parts`: the first two that touch the right way round, with the dowel that
    /// joint starts with.
    pub fn dowels(parts: Vec<PartBox>, system: System) -> Self {
        let mut panel = Self::let_in(parts, system);
        panel.tool = Tool::Dowels;
        if panel.parts.len() > 1 {
            let row = |name: &str, label: &str| Row {
                name: name.into(),
                label: label.into(),
                text: String::new(),
                was_mm: 0.0,
            };
            panel.rows = vec![
                row("diameter", "How thick the dowels are"),
                row("length", "How long each dowel is"),
            ];
            panel.choose(panel.pair);
        }
        panel
    }

    /// "Screws" among `parts`: the first two that touch the right way round, with the screw a
    /// butt joint through that thickness starts with.
    pub fn screws(parts: Vec<PartBox>, system: System) -> Self {
        let mut panel = Self::let_in(parts, system);
        panel.tool = Tool::Screws;
        if panel.parts.len() > 1 {
            panel.rows = vec![Row {
                name: "length".into(),
                label: "How long each screw is".into(),
                text: String::new(),
                was_mm: 0.0,
            }];
            panel.choose(panel.pair);
        }
        panel
    }

    /// "Pocket screws" among `parts`: the first two that touch the right way round, with the
    /// screw a jig's chart gives for that thickness.
    pub fn pockets(parts: Vec<PartBox>, system: System) -> Self {
        let mut panel = Self::let_in(parts, system);
        panel.tool = Tool::Pockets;
        if panel.parts.len() > 1 {
            panel.rows = vec![Row {
                name: "length".into(),
                label: "How long each pocket screw is".into(),
                text: String::new(),
                was_mm: 0.0,
            }];
            panel.choose(panel.pair);
        }
        panel
    }

    /// Whether the panel joins two parts ("Dado or rabbet", "Dowels", "Screws", "Pocket
    /// screws").
    pub fn joins(&self) -> bool {
        matches!(
            self.tool,
            Tool::LetIn | Tool::Dowels | Tool::Screws | Tool::Pockets | Tool::Cams
        )
    }

    /// "Cam locks" among `parts`: the first two that touch the right way round, each cam the
    /// usual distance from the end.
    pub fn cams(parts: Vec<PartBox>, system: System) -> Self {
        let mut panel = Self::let_in(parts, system);
        panel.tool = Tool::Cams;
        if panel.parts.len() > 1 {
            panel.rows = vec![Row {
                name: "from_end".into(),
                label: "How far each cam is from the end".into(),
                text: String::new(),
                was_mm: 0.0,
            }];
            panel.choose(panel.pair);
        }
        panel
    }

    /// A click on the part called `name` while a joint's panel is open: it fills the chooser
    /// whose turn it is (the part let in, then the part it goes into, then round again), as
    /// picking it from the list would. A name the panel does not list changes nothing.
    pub fn pick_part(&mut self, name: &str) {
        let Some(i) = self.parts.iter().position(|b| b.name == name) else {
            return;
        };
        let mut pair = self.pair;
        if self.next_pick == 0 {
            pair.0 = i;
        } else {
            pair.1 = i;
        }
        self.next_pick = 1 - self.next_pick;
        self.choose(pair);
    }

    /// Chooses the part let in and the part it goes into, and starts the sizes again from what
    /// that joint starts with.
    pub fn choose(&mut self, pair: (usize, usize)) {
        self.pair = pair;
        self.refused = None;
        let Some(Ok(c)) = self.contact() else {
            return;
        };
        let system = self.system;
        let (screw, screw_length) = screw_default(&c, system);
        let set = |row: &mut Row, mm: f64| {
            row.text = system::show(mm, system);
            row.was_mm = mm;
        };
        match (self.tool, self.rows.as_mut_slice()) {
            (Tool::LetIn, [depth]) => {
                set(depth, let_in_default(&c, system));
                depth.label = format!("How deep the {} goes", c.kind.words().to_lowercase());
            }
            (Tool::Dowels, [diameter, length]) => {
                let (d, l) = dowel_default(&c, system);
                set(diameter, d);
                set(length, l);
            }
            (Tool::Screws, [length]) => set(length, screw_length),
            (Tool::Pockets, [length]) => set(length, pocket_default(&c, system)),
            (Tool::Cams, [from_end]) => set(from_end, CAM_FROM_END),
            _ => {}
        }
        if self.tool == Tool::Screws {
            self.wood_screw = Some(screw);
        }
    }

    /// "What it's made of" for the part whose box is `top`, `volume_mm3` big, made of
    /// `current` now: the kind it is already, or birch plywood to start (S10.4).
    pub fn material(top: Top, volume_mm3: Option<f64>, current: &str, system: System) -> Self {
        let mut panel = Self::with_rows(Tool::Material, system, &[]);
        panel.kind = Some(materials::kind(current).unwrap_or_else(materials::default_kind));
        panel.top = Some(top);
        panel.volume_mm3 = volume_mm3;
        panel
    }

    /// What the part would weigh in the kind picked, as a person reads it.
    pub fn weight_words(&self) -> Option<String> {
        let (kind, mm3) = (self.kind?, self.volume_mm3?);
        Some(format!(
            "This part: about {} in {}.",
            materials::say_weight(materials::weight_kg(mm3, kind.density)),
            kind.name.to_lowercase()
        ))
    }

    /// The kinds picked from: the swatch grid, as the search box narrows it.
    fn material_choices(&mut self, ui: &mut Ui, p: &Palette) {
        ui.add(
            egui::TextEdit::singleline(&mut self.search_text)
                .desired_width(ui.available_width())
                .hint_text("Search: ply, pine, filament, steel")
                .font(egui::FontId::proportional(13.0)),
        );
        ui.add_space(4.0);
        let found = materials::search(&self.search_text);
        if found.is_empty() {
            ui.label(
                RichText::new("Nothing by that name in the starter list yet.")
                    .size(11.0)
                    .color(p.muted),
            );
        }
        egui::ScrollArea::vertical()
            .max_height(240.0)
            .show(ui, |ui| {
                let mut family = None;
                for chunk in found.chunk_by(|a, b| a.family == b.family) {
                    if family != Some(chunk[0].family) {
                        family = Some(chunk[0].family);
                        ui.label(
                            RichText::new(chunk[0].family.words())
                                .size(11.0)
                                .strong()
                                .color(p.muted),
                        );
                    }
                    ui.horizontal_wrapped(|ui| {
                        for kind in chunk {
                            let on = self.kind.is_some_and(|k| k.name == kind.name);
                            if swatch(ui, p, kind, on).clicked() {
                                self.kind = Some(kind);
                                self.refused = None;
                            }
                        }
                    });
                }
            });
        if let Some(words) = self.weight_words() {
            ui.label(RichText::new(words).size(13.0).color(p.ink));
        }
        if let Some(kind) = self.kind {
            ui.label(RichText::new(kind.note).size(11.0).color(p.muted));
        }
        ui.add_space(4.0);
    }

    /// "What it is for", filled with the project's name and goal as they are now.
    pub fn intent(name: &str, goal: &str, system: System) -> Self {
        let mut panel = Self::with_rows(Tool::Intent, system, &[]);
        panel.name_text = name.to_string();
        panel.goal_text = goal.to_string();
        panel
    }

    /// A click at `p` (mm on the drawing level) adds a corner there, snapped to the grid. A click
    /// on the corner just placed adds nothing (a double click is not two corners).
    pub fn add_corner(&mut self, p: (f64, f64)) {
        let step = grid_mm(self.system);
        let c = (snap(p.0, step), snap(p.1, step));
        if self.corners.last() != Some(&c) {
            self.corners.push(c);
        }
        self.refused = None;
    }

    /// Where the next corner would go if the pointer at `p` (mm) were clicked, snapped.
    pub fn point_at(&mut self, p: Option<(f64, f64)>) {
        let step = grid_mm(self.system);
        self.next = p.map(|p| (snap(p.0, step), snap(p.1, step)));
    }

    /// The part to draw on or make solid against, when there is one: "Draw on" and "Make it"
    /// then offer it. A new outline starts on the bench, so a person never draws on a part by
    /// surprise; "Make it solid" starts from adding onto the part when the outline is on it.
    pub fn with_part(mut self, top: Option<Top>, drawn_on_part: bool) -> Self {
        if self.tool == Tool::Solid && top.is_some() && drawn_on_part {
            self.pull = Pull::AddOn;
        }
        self.top = top;
        self
    }

    /// The outline is to go on the part (its top or a side) rather than the bench.
    pub fn on_part(&self) -> bool {
        self.on.is_some()
    }

    /// Where the drawing goes: the bench, or the side of the part it is drawn on (see
    /// [`Plane`]: on a side, (0, 0) is the middle of that side).
    pub fn plane(&self) -> Plane {
        match (self.on, &self.top) {
            (Some(side), Some(top)) => top.plane(side),
            _ => Plane::BENCH,
        }
    }

    /// Draws on `on` (`None`: the bench) from now on. A place on one plane means nothing on an
    /// upright one, so moving between them starts the outline again from the middle and lets the
    /// corners so far go. A size too big for the side it moves to is brought down to half that
    /// side (snapped to the grid), and the outline's second size is how tall it is on a side,
    /// how deep on the bench or the top.
    pub fn draw_on(&mut self, on: Option<Side>) {
        if on == self.on {
            return;
        }
        let was = self.plane();
        self.on = on;
        let now = self.plane();
        if !(was.is_level() && now.is_level()) {
            self.centre = (0.0, 0.0);
            self.corners.clear();
            self.next = None;
        }
        if self.tool == Tool::Outline && self.rows.len() == 2 {
            self.rows[1].label = if now.is_level() {
                "Depth (front to back)"
            } else {
                "How tall (up the side)"
            }
            .to_string();
        }
        let (Some(side), Some(top)) = (on, self.top.as_ref()) else {
            return;
        };
        let (across, up) = top.side_size(side);
        let step = grid_mm(self.system);
        let half = |mm: f64| snap(mm / 2.0, step).max(step);
        let fitted = match (self.preview(), self.circle_preview()) {
            (Some((_, w, d)), _) => vec![
                if w > across { half(across) } else { w },
                if d > up { half(up) } else { d },
            ],
            (None, Some((_, d))) if d > across.min(up) => vec![half(across.min(up))],
            _ => return,
        };
        for (row, mm) in self.rows.iter_mut().zip(fitted) {
            row.text = system::show(mm, self.system);
        }
    }

    /// Whether "Draw on" and "Make it" have a part to offer.
    fn offers_part(&self) -> bool {
        self.top.is_some()
            && matches!(
                self.tool,
                Tool::Outline | Tool::Circle | Tool::Shape | Tool::Solid
            )
    }

    /// "Draw on" (outline, circle, shape: the bench, or a side of the part) or "Make it"
    /// (solid): the choices a part opens.
    fn part_choices(&mut self, ui: &mut Ui, p: &Palette) {
        if self.top.is_none() {
            return;
        }
        if self.tool == Tool::Solid {
            ui.label(RichText::new("Make it").size(11.0).strong().color(p.ink));
            ui.horizontal_wrapped(|ui| {
                for pull in Pull::ALL {
                    ui.selectable_value(&mut self.pull, pull, pull.words());
                }
            });
        } else {
            ui.label(RichText::new("Draw on").size(11.0).strong().color(p.ink));
            let mut on = self.on;
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut on, None, "The bench");
                for side in Side::ALL {
                    ui.selectable_value(&mut on, Some(side), side.words());
                }
            });
            self.draw_on(on);
        }
        ui.add_space(4.0);
    }

    /// "Dado or rabbet": which part is let in, which it goes into, and what joint that makes.
    fn let_in_choices(&mut self, ui: &mut Ui, p: &Palette) {
        let names: Vec<String> = self.parts.iter().map(|b| b.name.clone()).collect();
        let mut pair = self.pair;
        let (first, second) = match self.tool {
            Tool::Dowels => ("The end of", "Meets"),
            Tool::Screws => ("Into the end of", "Through"),
            Tool::Pockets => ("Pockets in", "Screwed into"),
            Tool::Cams => ("Cams in", "Bolted into"),
            _ => ("Let in", "Goes into"),
        };
        for (label, which, salt) in [(first, 0, "let-in-inner"), (second, 1, "let-in-outer")] {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).size(11.0).strong().color(p.ink));
                let at = if which == 0 { &mut pair.0 } else { &mut pair.1 };
                egui::ComboBox::from_id_salt(salt)
                    .selected_text(names.get(*at).cloned().unwrap_or_default())
                    .show_ui(ui, |ui| {
                        for (i, name) in names.iter().enumerate() {
                            ui.selectable_value(at, i, name);
                        }
                    });
            });
        }
        let next = if self.next_pick == 0 { first } else { second };
        ui.label(
            RichText::new(format!(
                "Or click the parts on the model, in this order: the next click sets \u{201c}{next}\u{201d}."
            ))
            .size(11.0)
            .color(p.muted),
        );
        if pair != self.pair {
            self.choose(pair);
        }
        let said = match self.contact() {
            Some(Ok(c))
                if matches!(
                    self.tool,
                    Tool::Dowels | Tool::Screws | Tool::Pockets | Tool::Cams
                ) =>
            {
                let places = joint_places(&c);
                let apart = places
                    .windows(2)
                    .next()
                    .map(|w| {
                        let gap = (0..3)
                            .map(|j| (w[1][j] - w[0][j]).abs())
                            .fold(0.0, f64::max);
                        format!(", {} apart", system::show(gap, self.system))
                    })
                    .unwrap_or_default();
                let (inner, outer) = (&names[self.pair.0], &names[self.pair.1]);
                if self.tool == Tool::Cams {
                    format!(
                        "{} cam locks in {inner}, bolted into {outer}{apart}.",
                        places.len()
                    )
                } else if self.tool == Tool::Pockets {
                    format!(
                        "{} pockets in {inner}, screwed into {outer}{apart}.",
                        places.len()
                    )
                } else if self.tool == Tool::Screws {
                    format!(
                        "{} screws through {outer} into {inner}{apart}.",
                        places.len()
                    )
                } else {
                    format!(
                        "{} dowels where {inner} meets {outer}{apart}.",
                        places.len()
                    )
                }
            }
            Some(Ok(c)) => format!(
                "A {} in {} for {}.",
                c.kind.words().to_lowercase(),
                names[self.pair.1],
                names[self.pair.0]
            ),
            Some(Err(why)) => why,
            None => NOTHING_TO_LET_IN.into(),
        };
        ui.label(RichText::new(said).size(11.0).color(p.muted));
        if let Some(tools) = joint_tools(self.tool, &self.workshop) {
            ui.label(RichText::new(tools).size(11.0).color(p.ink));
        }
        ui.add_space(4.0);
    }

    /// A butt joint's screw, from the household sizes of the project's system, and the holes it
    /// makes.
    fn screw_choices(&mut self, ui: &mut Ui, p: &Palette) {
        ui.label(RichText::new("The screw").size(11.0).strong().color(p.ink));
        let current = self.wood_screw.map(|s| s.name);
        ui.horizontal(|ui| {
            for screw in wood_screws(self.system) {
                if ui
                    .selectable_label(current == Some(screw.name), screw.name)
                    .clicked()
                {
                    self.wood_screw = Some(*screw);
                    self.refused = None;
                }
            }
        });
        if let Some(s) = self.wood_screw {
            let show = |mm: f64| match self.system {
                System::Metric => system::show(mm, System::Metric),
                System::Imperial => in_64ths(mm),
            };
            ui.label(
                RichText::new(format!(
                    "Through a {} hole countersunk {} across, into a {} pilot.",
                    show(s.clearance),
                    show(s.head),
                    show(s.pilot)
                ))
                .size(11.0)
                .color(p.muted),
            );
        }
        ui.add_space(4.0);
    }

    /// Whether a click on the part picks an edge: a round-over or a bevel set to "The ones I
    /// click".
    pub fn picks_edges(&self) -> bool {
        self.tool.takes_edges() && self.edges == Edges::Picked && self.top.is_some()
    }

    /// A click on `edge`: picks it, or puts it back when it was picked already.
    pub fn toggle(&mut self, edge: PickedEdge) {
        if let Some(i) = self.picked.iter().position(|e| e.same(&edge)) {
            self.picked.remove(i);
        } else {
            self.picked.push(edge);
        }
        self.refused = None;
    }

    /// "Round over" on the part whose box is `top`: its top edges, 3 mm (1/8 in).
    pub fn round(top: Top, system: System) -> Self {
        let mut panel = Self::with_rows(
            Tool::Round,
            system,
            &[("radius", "How round (the radius)", round_default(system))],
        );
        panel.top = Some(top);
        panel
    }

    /// "Bevel" on the part whose box is `top`: its top edges, 2 mm (1/16 in) back.
    pub fn bevel(top: Top, system: System) -> Self {
        let mut panel = Self::with_rows(
            Tool::Bevel,
            system,
            &[(
                "distance",
                "How far back from the edge",
                bevel_default(system),
            )],
        );
        panel.top = Some(top);
        panel
    }

    /// "Round over" (`tool` Round) or "Bevel" with `edges` already picked (the marking menu on
    /// an edge or a corner): set to "The ones I click", so a click on the part picks more or puts
    /// one back.
    pub fn on_edges(tool: Tool, top: Top, system: System, edges: Vec<PickedEdge>) -> Self {
        let mut panel = match tool {
            Tool::Bevel => Self::bevel(top, system),
            _ => Self::round(top, system),
        };
        panel.edges = Edges::Picked;
        panel.picked = edges;
        panel
    }

    /// "Drill a hole" into the part whose top is `top`: 5 mm (3/16 in) across, in the middle of
    /// its top, each place measured from the left and the front edge, right through. Its fourth
    /// box, how deep, counts only once the hole stops short (half the part, to start).
    pub fn hole(top: Top, system: System) -> Self {
        let (w, d) = (top.max.0 - top.min.0, top.max.1 - top.min.1);
        let mut panel = Self::with_rows(
            Tool::Hole,
            system,
            &[
                ("diameter", "Diameter", hole_default(system)),
                ("from_left", "Distance from the left edge", w / 2.0),
                ("from_front", "Distance from the front edge", d / 2.0),
                ("depth", "How deep", (top.z - top.base) / 2.0),
            ],
        );
        panel.top = Some(top);
        panel
    }

    /// A click on the part's top at `p` (mm, on its plane) places the hole there, each distance
    /// snapped to the project's grid from its edge. A click off the top says so.
    pub fn place(&mut self, p: (f64, f64)) {
        let Some(top) = &self.top else {
            return;
        };
        if self.tool != Tool::Hole || self.rows.len() < 3 {
            return;
        }
        let inside = |v: f64, lo: f64, hi: f64| v > lo && v < hi;
        if !(inside(p.0, top.min.0, top.max.0) && inside(p.1, top.min.1, top.max.1)) {
            self.refused = Some("That is off the part. Click on its top.".into());
            return;
        }
        let step = grid_mm(self.system);
        let left = snap(p.0 - top.min.0, step);
        let front = snap(p.1 - top.min.1, step);
        self.rows[1].text = system::show(left, self.system);
        self.rows[2].text = system::show(front, self.system);
        self.refused = None;
    }

    /// The hole the panel would drill now (where on the top, and how wide, mm), when its boxes
    /// read and it is on the part: shown before it is drilled (S10.3).
    pub fn hole_preview(&self) -> Option<((f64, f64, f64), f64)> {
        match self.outcome() {
            Ok(Outcome::Hole {
                at, diameter_mm, ..
            }) => Some((at, diameter_mm)),
            _ => None,
        }
    }

    /// A drag on the view from `a` to `b` (mm on the bench top) sets the outline's place and
    /// sizes (a rectangle corner to corner, a circle from its middle outward), snapped to the
    /// project's grid, written in its system.
    pub fn drag(&mut self, a: (f64, f64), b: (f64, f64)) {
        let step = grid_mm(self.system);
        let sizes = match (self.tool, self.rows.len()) {
            (Tool::Outline, 2) => {
                let (centre, w, d) = dragged(a, b, step);
                self.centre = centre;
                vec![w, d]
            }
            (Tool::Circle, 1) => {
                let (centre, across) = dragged_circle(a, b, step);
                self.centre = centre;
                vec![across]
            }
            _ => return,
        };
        for (row, mm) in self.rows.iter_mut().zip(sizes) {
            row.text = system::show(mm, self.system);
        }
        self.refused = None;
    }

    /// The circle the panel would draw now (its middle and diameter, mm), when its box reads.
    pub fn circle_preview(&self) -> Option<((f64, f64), f64)> {
        match self.outcome() {
            Ok(Outcome::Circle {
                centre,
                diameter_mm,
            }) => Some((centre, diameter_mm)),
            _ => None,
        }
    }

    /// The outline the panel would draw now (its middle, width and depth, mm), when its boxes
    /// read: shown on the bench before it is drawn, so the answer has a visible consequence at
    /// once (S10.3).
    pub fn preview(&self) -> Option<((f64, f64), f64, f64)> {
        match self.outcome() {
            Ok(Outcome::Outline {
                centre,
                width_mm,
                depth_mm,
            }) => Some((centre, width_mm, depth_mm)),
            _ => None,
        }
    }

    /// A panel for `tool`, filled with the defaults, in `system`. ("Change a size" opens with
    /// the design's sizes: [`TaskPanel::sizes`].)
    pub fn new(tool: Tool, system: System) -> Self {
        let (w, d, h) = defaults(system);
        match tool {
            Tool::Outline => Self::with_rows(
                tool,
                system,
                &[
                    ("width", "Width (left to right)", w),
                    ("depth", "Depth (front to back)", d),
                ],
            ),
            Tool::Solid => Self::with_rows(tool, system, &[("height", "Height", h)]),
            Tool::Circle => Self::with_rows(
                tool,
                system,
                &[("diameter", "Diameter (across)", circle_default(system))],
            ),
            // With no part, a hole or round-over panel has nothing to ask ([`TaskPanel::hole`],
            // [`TaskPanel::round`]).
            // A shape's sizes are its corners, clicked on the view.
            Tool::Sizes
            | Tool::Hole
            | Tool::Round
            | Tool::Bevel
            | Tool::LetIn
            | Tool::Dowels
            | Tool::Screws
            | Tool::Pockets
            | Tool::Cams
            | Tool::Shape
            | Tool::Intent
            | Tool::Material => Self::with_rows(tool, system, &[]),
            Tool::Space => Self::space(None, None, system),
        }
    }

    /// "Where it goes": the space said before, else one with room round the part (or a
    /// shelf's alcove), to check the design against (`extent`: the box round it).
    pub fn space(
        current: Option<Space>,
        extent: Option<([f64; 3], [f64; 3])>,
        system: System,
    ) -> Self {
        let size = extent.map(|(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]);
        let s = current.unwrap_or_else(|| space::default_for(size, grid_mm(system), system));
        let mut panel = Self::with_rows(
            Tool::Space,
            system,
            &[
                ("space_width", "Width of the space (left to right)", s.width),
                ("space_depth", "Depth of the space (front to back)", s.depth),
                ("space_height", "Height of the space", s.height),
            ],
        );
        panel.extent = extent;
        panel
    }

    /// The space the panel says now, when its boxes read.
    pub fn space_preview(&self) -> Option<Space> {
        match self.outcome() {
            Ok(Outcome::Space(s)) => s,
            _ => None,
        }
    }

    /// "Change a size", filled with the design's named sizes as they are now.
    pub fn sizes(sizes: &[Size], system: System) -> Self {
        let rows: Vec<(&str, &str, f64)> = sizes
            .iter()
            .map(|s| {
                let label = if s.note.is_empty() { &s.name } else { &s.note };
                (s.name.as_str(), label.as_str(), s.mm)
            })
            .collect();
        Self::with_rows(Tool::Sizes, system, &rows)
    }

    /// The sizes read back, in millimetres, or why not. Each must read, and lie between nothing
    /// and [`MAX_MM`].
    pub fn outcome(&self) -> Result<Outcome, String> {
        let read = |row: &Row| -> Result<f64, String> {
            let label = row.label.to_lowercase();
            let r = system::read(&row.text, self.system).map_err(|_| {
                format!(
                    "The {label} \"{}\" doesn't read as a length. Type it like {}.",
                    row.text.trim(),
                    self.system.examples()
                )
            })?;
            if r.kept_mm <= 0.0 {
                return Err(format!(
                    "The {label} is zero. A part needs some of it to be made."
                ));
            }
            if r.kept_mm > MAX_MM {
                return Err(format!(
                    "The {label} is {}, more than the 10 m MakerCAD stages. Check the number.",
                    r.shown
                ));
            }
            Ok(r.kept_mm)
        };
        let mm: Vec<f64> = self.rows.iter().map(read).collect::<Result<_, _>>()?;
        match (self.tool, mm.as_slice()) {
            (Tool::Outline, [w, d]) => Ok(Outcome::Outline {
                centre: self.centre,
                width_mm: *w,
                depth_mm: *d,
            }),
            (Tool::Circle, [across]) => Ok(Outcome::Circle {
                centre: self.centre,
                diameter_mm: *across,
            }),
            (Tool::Solid, [h]) => Ok(Outcome::Solid { height_mm: *h }),
            (Tool::Space, [w, d, h]) => Ok(Outcome::Space(Some(Space {
                width: *w,
                depth: *d,
                height: *h,
            }))),
            (Tool::Shape, []) if self.corners.len() >= 3 => Ok(Outcome::Shape {
                corners: self.corners.clone(),
            }),
            (Tool::Shape, []) => Err(TOO_FEW_CORNERS.into()),
            (Tool::Material, []) => match (self.kind, &self.top) {
                (Some(kind), Some(_)) => Ok(Outcome::Material { kind }),
                (_, None) => Err(NOTHING_TO_MAKE_OF.into()),
                (None, _) => Err("Pick what it is made of.".into()),
            },
            // Nothing typed keeps a sensible answer: the name it has, a plain goal.
            (Tool::Intent, []) => {
                let or = |text: &str, default: &str| match text.trim() {
                    "" => default.to_string(),
                    t => t.to_string(),
                };
                Ok(Outcome::Intent {
                    name: or(&self.name_text, "My project"),
                    goal: or(&self.goal_text, DEFAULT_GOAL),
                })
            }
            (Tool::Sizes, _) => Ok(Outcome::Sizes(
                self.rows
                    .iter()
                    .zip(mm.iter().copied())
                    .filter(|(row, mm)| (mm - row.was_mm).abs() > 1e-9)
                    .map(|(row, mm)| (row.name.clone(), mm))
                    .collect(),
            )),
            (Tool::Hole, [diameter, left, front, depth]) => {
                let Some(top) = &self.top else {
                    return Err(NOTHING_TO_DRILL.into());
                };
                let (w, d) = (top.max.0 - top.min.0, top.max.1 - top.min.1);
                let off = |what: &str, mm: f64, size: f64, across: &str| {
                    format!(
                        "The hole's middle is {} from the {what} edge, past the part, which is \
                         {} {across}. Click on the part's top, or type a smaller distance.",
                        system::show(mm, self.system),
                        system::show(size, self.system)
                    )
                };
                if *left >= w {
                    return Err(off("left", *left, w, "wide"));
                }
                if *front >= d {
                    return Err(off("front", *front, d, "deep"));
                }
                let thick = top.z - top.base;
                if self.stops_short && *depth >= thick {
                    return Err(format!(
                        "A hole {} deep goes through the part, which is {} thick. Choose \
                         \"Right through\", or type a shallower depth.",
                        system::show(*depth, self.system),
                        system::show(thick, self.system)
                    ));
                }
                Ok(Outcome::Hole {
                    at: (top.min.0 + left, top.min.1 + front, top.z),
                    diameter_mm: *diameter,
                    depth_mm: self.stops_short.then_some(*depth),
                })
            }
            (Tool::Hole, []) => Err(NOTHING_TO_DRILL.into()),
            (Tool::Round | Tool::Bevel, [_]) if self.picks_edges() && self.picked.is_empty() => {
                Err(NOTHING_PICKED.into())
            }
            (Tool::Round, [radius]) if self.top.is_some() => Ok(Outcome::Round {
                edges: self.edges,
                radius_mm: *radius,
                picked: if self.edges == Edges::Picked {
                    self.picked.clone()
                } else {
                    Vec::new()
                },
            }),
            (Tool::Round, _) => Err(NOTHING_TO_ROUND.into()),
            (Tool::Bevel, [distance]) if self.top.is_some() => Ok(Outcome::Bevel {
                edges: self.edges,
                distance_mm: *distance,
                picked: if self.edges == Edges::Picked {
                    self.picked.clone()
                } else {
                    Vec::new()
                },
            }),
            (Tool::Bevel, _) => Err(NOTHING_TO_BEVEL.into()),
            (Tool::LetIn, [depth]) => match self.contact() {
                Some(Ok(c)) if *depth >= c.thick => Err(format!(
                    "A {} {} deep would go through it: the part it goes into is {} thick.",
                    c.kind.words().to_lowercase(),
                    system::show(*depth, self.system),
                    system::show(c.thick, self.system)
                )),
                Some(Ok(_)) => Ok(Outcome::LetIn {
                    inner: self.parts[self.pair.0].name.clone(),
                    outer: self.parts[self.pair.1].name.clone(),
                    depth_mm: *depth,
                }),
                Some(Err(why)) => Err(why),
                None => Err(NOTHING_TO_LET_IN.into()),
            },
            (Tool::LetIn, _) => Err(NOTHING_TO_LET_IN.into()),
            (Tool::Dowels, [diameter, length]) => match self.contact() {
                Some(Ok(c)) => {
                    let others = [(c.axis + 1) % 3, (c.axis + 2) % 3];
                    let thin = others
                        .iter()
                        .map(|&j| c.hi[j] - c.lo[j])
                        .fold(f64::INFINITY, f64::min);
                    if *diameter >= thin {
                        Err(format!(
                            "A dowel {} thick is as thick as the part it goes into ({}).",
                            system::show(*diameter, self.system),
                            system::show(thin, self.system)
                        ))
                    } else {
                        Ok(Outcome::Dowels {
                            inner: self.parts[self.pair.0].name.clone(),
                            outer: self.parts[self.pair.1].name.clone(),
                            diameter_mm: *diameter,
                            length_mm: *length,
                        })
                    }
                }
                Some(Err(why)) => Err(why),
                None => Err(NOTHING_TO_DOWEL.into()),
            },
            (Tool::Dowels, _) => Err(NOTHING_TO_DOWEL.into()),
            (Tool::Screws, [length]) => match self.contact() {
                Some(Ok(c)) => {
                    let inner = &self.parts[self.pair.0];
                    let outer = &self.parts[self.pair.1];
                    let room = inner.hi[c.axis] - inner.lo[c.axis];
                    let show = |mm: f64| system::show(mm, self.system);
                    if *length <= c.thick {
                        Err(format!(
                            "A screw {} long would not reach {}: {} is {} thick.",
                            show(*length),
                            inner.name,
                            outer.name,
                            show(c.thick)
                        ))
                    } else if *length >= c.thick + room {
                        Err(format!(
                            "A screw {} long would come out of the far end of {}.",
                            show(*length),
                            inner.name
                        ))
                    } else {
                        Ok(Outcome::Screws {
                            inner: inner.name.clone(),
                            outer: outer.name.clone(),
                            screw: self
                                .wood_screw
                                .unwrap_or_else(|| screw_default(&c, self.system).0),
                            length_mm: *length,
                        })
                    }
                }
                Some(Err(why)) => Err(why),
                None => Err(NOTHING_TO_SCREW.into()),
            },
            (Tool::Screws, _) => Err(NOTHING_TO_SCREW.into()),
            (Tool::Pockets, [length]) => match self.contact() {
                Some(Ok(c)) => match pockets(&c, *length) {
                    Ok(_) => Ok(Outcome::Pockets {
                        inner: self.parts[self.pair.0].name.clone(),
                        outer: self.parts[self.pair.1].name.clone(),
                        length_mm: *length,
                    }),
                    Err(no) => Err(no.say(|mm| system::show(mm, self.system))),
                },
                Some(Err(why)) => Err(why),
                None => Err(NOTHING_TO_POCKET.into()),
            },
            (Tool::Pockets, _) => Err(NOTHING_TO_POCKET.into()),
            (Tool::Cams, [from_end]) => match self.contact() {
                Some(Ok(c)) => match cams(&c, &self.parts[self.pair.0], *from_end) {
                    Ok(_) => Ok(Outcome::Cams {
                        inner: self.parts[self.pair.0].name.clone(),
                        outer: self.parts[self.pair.1].name.clone(),
                        from_end_mm: *from_end,
                    }),
                    Err(no) => Err(no.say(|mm| system::show(mm, self.system))),
                },
                Some(Err(why)) => Err(why),
                None => Err(NOTHING_TO_CAM.into()),
            },
            (Tool::Cams, _) => Err(NOTHING_TO_CAM.into()),
            _ => Err("The panel lost a box. Close it and open it again.".into()),
        }
    }

    /// Sizes the hole for `screw` ("M4"): its diameter becomes the hole that screw passes
    /// through freely. The diameter stays a plain size, to change by hand.
    pub fn size_for(&mut self, screw: &'static str) {
        if let (Some(mm), Some(row)) = (screw_clearance(screw), self.rows.first_mut()) {
            row.text = system::show(mm, self.system);
            self.screw = Some(screw);
            self.refused = None;
        }
    }

    /// The screw the diameter is still sized for: none once it was typed over.
    pub fn sized_for(&self) -> Option<&'static str> {
        let screw = self.screw?;
        let row = self.rows.first()?;
        let now = system::read(&row.text, self.system).ok()?.kept_mm;
        screw_clearance(screw)
            .filter(|mm| (mm - now).abs() < 1e-6)
            .map(|_| screw)
    }

    /// A hole's two choices: the screw it is for, and whether it goes right through.
    fn hole_choices(&mut self, ui: &mut Ui, p: &Palette) {
        ui.label(
            RichText::new("Sized for a screw")
                .size(11.0)
                .strong()
                .color(p.ink),
        );
        let current = self.sized_for();
        ui.horizontal(|ui| {
            for screw in SCREWS {
                if ui.selectable_label(current == Some(screw), screw).clicked() {
                    self.size_for(screw);
                }
            }
        });
        if let Some(screw) = current {
            ui.label(
                RichText::new(format!(
                    "The hole an {screw} screw passes through freely (ISO 273, normal fit)."
                ))
                .size(11.0)
                .color(p.muted),
            );
        }
        ui.add_space(4.0);
        ui.label(RichText::new("How far").size(11.0).strong().color(p.ink));
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.stops_short, false, "Right through");
            ui.selectable_value(&mut self.stops_short, true, "Stops short");
        });
        ui.add_space(4.0);
    }

    /// Draws the panel's contents into `ui`. `enter` is true when Enter was pressed this frame
    /// with no box being typed in (it runs the panel, S10.4). Returns what to do, if anything.
    pub fn show(&mut self, ui: &mut Ui, p: &Palette, enter: bool) -> Option<Outcome> {
        let mut out = None;
        ui.label(
            RichText::new(self.tool.heading())
                .size(16.0)
                .strong()
                .color(p.ink),
        );
        ui.add(egui::Label::new(RichText::new(self.tool.lead()).size(11.0).color(p.muted)).wrap());
        ui.add_space(8.0);
        if self.tool.takes_edges() && self.top.is_some() {
            ui.label(
                RichText::new("Which edges")
                    .size(11.0)
                    .strong()
                    .color(p.ink),
            );
            ui.horizontal_wrapped(|ui| {
                for which in Edges::ALL {
                    ui.selectable_value(&mut self.edges, which, which.words());
                }
            });
            if self.edges == Edges::Picked {
                let said = match self.picked.len() {
                    0 => NOTHING_PICKED.to_string(),
                    1 => "1 edge picked. Click another, or click it again to put it back.".into(),
                    n => format!("{n} edges picked. Click one again to put it back."),
                };
                ui.label(RichText::new(said).size(11.0).color(p.muted));
            }
            ui.add_space(4.0);
        }
        if self.joins() && self.parts.len() > 1 {
            self.let_in_choices(ui, p);
            if self.tool == Tool::Screws {
                self.screw_choices(ui, p);
            }
        }
        if self.tool == Tool::Hole && self.top.is_some() && self.rows.len() == 4 {
            self.hole_choices(ui, p);
        }
        if self.offers_part() {
            self.part_choices(ui, p);
        }
        let system = self.system;
        let hides_depth = self.tool == Tool::Hole && !self.stops_short;
        let pocket = self.tool == Tool::Solid && self.pull == Pull::CutIn;
        for (i, row) in self.rows.iter_mut().enumerate() {
            if hides_depth && i == 3 {
                continue;
            }
            let label = if pocket {
                "How deep the pocket goes"
            } else {
                &row.label
            };
            ui.label(RichText::new(label).size(11.0).strong().color(p.ink));
            let response = ui.add(
                egui::TextEdit::singleline(&mut row.text)
                    .desired_width(ui.available_width())
                    .font(egui::FontId::proportional(13.0)),
            );
            quantity::confirm_on_leave(&response, &mut row.text, system);
            quantity::say(ui, p, &row.text, system);
        }
        // A shape has no boxes: its corners are its answer. "What it is for" has words.
        let empty = self.rows.is_empty()
            && !matches!(self.tool, Tool::Shape | Tool::Intent)
            && !(self.tool == Tool::Material && self.top.is_some());
        if self.tool == Tool::Material && self.top.is_some() {
            self.material_choices(ui, p);
        }
        if self.tool == Tool::Intent {
            ui.label(
                RichText::new("What it's called")
                    .size(11.0)
                    .strong()
                    .color(p.ink),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.name_text)
                    .desired_width(ui.available_width())
                    .hint_text("My project")
                    .font(egui::FontId::proportional(13.0)),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("What it is for")
                    .size(11.0)
                    .strong()
                    .color(p.ink),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.goal_text)
                    .desired_width(ui.available_width())
                    .hint_text("A small shelf for the spice jars, on the kitchen wall")
                    .font(egui::FontId::proportional(13.0)),
            );
            ui.add_space(4.0);
        }
        if self.tool == Tool::Space {
            let size = self
                .extent
                .map(|(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]);
            let said = match (size, self.space_preview()) {
                (Some(size), Some(s)) => space::fit_words(&space::fit(size, &s), self.system),
                (None, _) => "Nothing is drawn yet: the space is kept for when it is.".into(),
                (_, None) => String::new(),
            };
            if !said.is_empty() {
                ui.label(RichText::new(said).size(13.0).color(p.ink));
            }
            if ui.add(plain_button(p, "It has no fixed space")).clicked() {
                out = Some(Outcome::Space(None));
            }
            ui.add_space(4.0);
        }
        if self.tool == Tool::Shape {
            let said = match self.corners.len() {
                0 => "No corners yet: click the first one on the grid.".to_string(),
                1 => "1 corner. Click the next.".to_string(),
                2 => "2 corners. One more makes a triangle.".to_string(),
                n => format!("{n} corners. The last joins back to the first when you draw it."),
            };
            ui.label(RichText::new(said).size(13.0).color(p.ink));
            if !self.corners.is_empty()
                && ui
                    .add(plain_button(p, "Take the last corner back"))
                    .clicked()
            {
                self.corners.pop();
            }
            ui.add_space(4.0);
        }
        if empty {
            let why = match self.tool {
                Tool::Hole => NOTHING_TO_DRILL,
                Tool::Round => NOTHING_TO_ROUND,
                Tool::Bevel => NOTHING_TO_BEVEL,
                Tool::LetIn => NOTHING_TO_LET_IN,
                Tool::Dowels => NOTHING_TO_DOWEL,
                Tool::Screws => NOTHING_TO_SCREW,
                Tool::Pockets => NOTHING_TO_POCKET,
                Tool::Cams => NOTHING_TO_CAM,
                Tool::Material => NOTHING_TO_MAKE_OF,
                _ => "There are no sizes to change yet: draw the outline first.",
            };
            ui.label(RichText::new(why).size(13.0).color(p.ink));
        }
        if let Some(why) = &self.refused {
            ui.horizontal_wrapped(|ui| {
                // A refusal is the alert's job: a mark and words, never colour alone (S3.5).
                ui.label(
                    RichText::new("Not done:")
                        .size(11.0)
                        .strong()
                        .color(theme::ALERT),
                );
                ui.label(RichText::new(why).size(11.0).color(p.ink));
            });
        }
        ui.add_space(6.0);
        let mut run = enter && !empty;
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            if !empty && ui.add(accent_button(self.tool.verb())).clicked() {
                run = true;
            }
            if ui
                .add(plain_button(p, if empty { "Close" } else { "Cancel" }))
                .on_hover_text("Close the panel. Nothing changes (Esc).")
                .clicked()
            {
                out = Some(Outcome::Cancel);
            }
        });
        if run && out.is_none() {
            match self.outcome() {
                Ok(o) => out = Some(o),
                Err(why) => self.refused = Some(why),
            }
        }
        out
    }
}

/// The frame every task panel sits in: the panel paper, a hairline edge, the panel radius and
/// the one shadow (S3.9: the task panel is one of the two things allowed it).
pub fn frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .shadow(theme::shadow(p))
}

/// The panel's width.
pub const WIDTH: f32 = 300.0;

/// Where the space stands: round the middle of what is drawn, on what that stands on; at the
/// origin on the bench when nothing is drawn.
pub fn space_place(extent: Option<([f64; 3], [f64; 3])>) -> ((f64, f64), f64) {
    match extent {
        Some((lo, hi)) => (((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0), lo[2]),
        None => ((0.0, 0.0), 0.0),
    }
}

/// The space it has to fit in, as a dashed box round the part (S10.3: the answer shows): in ink
/// with its three sizes drawn as dimensions in `system` while its panel is `open`, faint and bare
/// after. Nothing is drawn while a corner it needs is out of sight.
#[allow(clippy::too_many_arguments)]
pub fn paint_space(
    painter: &egui::Painter,
    space: &Space,
    extent: Option<([f64; 3], [f64; 3])>,
    p: &Palette,
    system: System,
    to_screen: &dyn Fn((f64, f64, f64)) -> Option<egui::Pos2>,
    open: bool,
) {
    let (centre, floor) = space_place(extent);
    let edges = space::box_edges(space, centre, floor);
    let Some(shown) = edges
        .iter()
        .map(|[a, b]| Some([to_screen(*a)?, to_screen(*b)?]))
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    let stroke = if open {
        Stroke::new(theme::line::EDGE, p.ink)
    } else {
        Stroke::new(theme::line::HAIR, p.muted)
    };
    for [a, b] in shown {
        painter.extend(egui::Shape::dashed_line(&[a, b], stroke, 6.0, 4.0));
    }
    if !open {
        return;
    }
    let (hw, hd) = (space.width / 2.0, space.depth / 2.0);
    let lo = [centre.0 - hw, centre.1 - hd, floor];
    let hi = [centre.0 + hw, centre.1 + hd, floor + space.height];
    paint_box_sizes(painter, (lo, hi), p, system, to_screen);
}

/// A box's three sizes drawn as dimensions (S3.14): its width along the front, its depth along
/// the right, its height up the front right corner, each stood off the box with its extension
/// lines along the box's own sides. For the space it goes in, and the part's overall sizes.
pub fn paint_box_sizes(
    painter: &egui::Painter,
    (lo, hi): ([f64; 3], [f64; 3]),
    p: &Palette,
    system: System,
    to_screen: &dyn Fn((f64, f64, f64)) -> Option<egui::Pos2>,
) {
    let way = |q: (f64, f64, f64), d: (f64, f64, f64)| -> Option<egui::Vec2> {
        let a = to_screen(q)?;
        let b = to_screen((q.0 + d.0, q.1 + d.1, q.2 + d.2))?;
        let v = b - a;
        if v.length() > 1e-3 {
            Some(v.normalized())
        } else {
            None
        }
    };
    let ([x0, y0, z0], [x1, y1, z1]) = (lo, hi);
    let mut placed = Vec::new();
    let sides = [
        ((x0, y0, z0), (x1, y0, z0), (0.0, -10.0, 0.0), x1 - x0),
        ((x1, y0, z0), (x1, y1, z0), (10.0, 0.0, 0.0), y1 - y0),
        ((x1, y0, z0), (x1, y0, z1), (10.0, 0.0, 0.0), z1 - z0),
    ];
    for (a, b, out, mm) in sides {
        let (Some(sa), Some(sb)) = (to_screen(a), to_screen(b)) else {
            continue;
        };
        let square = drafting::outward(sa, sb, sa + (sb - sa) / 2.0 - egui::vec2(1.0, 1.0));
        let ends = (way(a, out).unwrap_or(square), way(b, out).unwrap_or(square));
        let words = system::show(mm, system);
        drafting::dimension(
            painter,
            p,
            (sa, sb),
            ends,
            drafting::OFF,
            &words,
            &mut placed,
        );
    }
}

/// Paints what `panel` would make, before it is made (S10.3: an answer has a visible consequence
/// at once), in dashed ink, its sizes drawn as dimensions (S3.14) in the project's system:
///
/// * the outline: its rectangle on the bench top, its width along the front edge and its depth
///   along the right-hand one;
/// * a shape from points: its corners so far, and the length of the side the next click adds;
/// * a circle: its ring on the bench top, and its width across it;
/// * a hole: its circle on the part's top with a centre mark, its distance from the left edge and
///   from the front edge along the lines you would mark it out with, and its size on a leader;
/// * a round-over: the edges it takes, heavy, and its size on a leader.
///
/// A dimension stands off the part with its extension lines along the part's own sides, so it
/// reads at any angle. `to_screen` places a point of the design (mm) in the view; nothing is
/// painted while a point it needs is out of sight.
pub fn paint_preview(
    painter: &egui::Painter,
    panel: &TaskPanel,
    p: &Palette,
    to_screen: impl Fn((f64, f64, f64)) -> Option<egui::Pos2>,
) {
    let dashed = |points: &[egui::Pos2]| {
        painter.extend(egui::Shape::dashed_line(
            points,
            Stroke::new(theme::line::EDGE, p.ink),
            8.0,
            5.0,
        ));
    };
    // A dimension or note whose words would cover one already written is left out (see
    // `drafting::dimension`).
    let mut placed: Vec<egui::Rect> = Vec::new();
    let size = |mm: f64| system::show(mm, panel.system);
    // Where the drawing goes: the bench, or a part's top or side. Its points are (a, b) on it.
    let plane = panel.plane();
    // The way a step of `d` (mm, on the drawing's plane) from `q` runs on the screen: where an
    // extension line from `q` goes, so that it follows the part's own sides even when the part
    // is seen at an angle. `None` when the step is out of sight or seen end on.
    let way = |q: (f64, f64), d: (f64, f64)| -> Option<egui::Vec2> {
        let a = to_screen(plane.at(q))?;
        let b = to_screen(plane.at((q.0 + d.0, q.1 + d.1)))?;
        let v = b - a;
        if v.length() > 1e-3 {
            Some(v.normalized())
        } else {
            None
        }
    };
    if let Some(((cx, cy), w, d)) = panel.preview() {
        let (x0, x1, y0, y1) = (cx - w / 2.0, cx + w / 2.0, cy - d / 2.0, cy + d / 2.0);
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        let Some(c) = corners
            .map(|q| to_screen(plane.at(q)))
            .into_iter()
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        let mut ring = c.clone();
        ring.push(c[0]);
        dashed(&ring);
        let middle = (c.iter().fold(vec2(0.0, 0.0), |s, q| s + q.to_vec2()) / 4.0).to_pos2();
        // The width out in front of the front edge, the depth out to the right of the right one.
        for (i, j, step, mm) in [(0, 1, (0.0, -10.0), w), (1, 2, (10.0, 0.0), d)] {
            let square = drafting::outward(c[i], c[j], middle);
            let out = |k: usize| way(corners[k], step).unwrap_or(square);
            drafting::dimension(
                painter,
                p,
                (c[i], c[j]),
                (out(i), out(j)),
                drafting::OFF,
                &size(mm),
                &mut placed,
            );
        }
    }
    if panel.tool == Tool::Shape {
        // The corners so far, joined in order; the side the next click would add, with its
        // length; and, from three corners, the side that closes it back to the first.
        let at = |c: (f64, f64)| to_screen(plane.at(c));
        let shown: Vec<egui::Pos2> = panel.corners.iter().filter_map(|&c| at(c)).collect();
        if shown.len() == panel.corners.len() {
            if shown.len() >= 2 {
                dashed(&shown);
            }
            if shown.len() >= 3 {
                dashed(&[shown[shown.len() - 1], shown[0]]);
            }
            for q in &shown {
                painter.circle_filled(*q, 3.0, p.ink);
            }
            if let (Some(&last), Some(next)) = (panel.corners.last(), panel.next) {
                if let (Some(a), Some(b)) = (at(last), at(next)) {
                    painter.line_segment([a, b], Stroke::new(theme::line::HAIR, p.ink));
                    let mm = (next.0 - last.0).hypot(next.1 - last.1);
                    if mm > 0.0 {
                        // Its length, stood off on the outside of the corners so far.
                        let k = panel.corners.len() as f64;
                        let (sx, sy) = panel
                            .corners
                            .iter()
                            .fold((0.0, 0.0), |s, q| (s.0 + q.0, s.1 + q.1));
                        let (mx, my) = ((last.0 + next.0) / 2.0, (last.1 + next.1) / 2.0);
                        let s = 10.0 / mm;
                        let mut step = (-(next.1 - last.1) * s, (next.0 - last.0) * s);
                        if (mx - sx / k) * step.0 + (my - sy / k) * step.1 < 0.0 {
                            step = (-step.0, -step.1);
                        }
                        let middle = shown.iter().fold(vec2(0.0, 0.0), |s, q| s + q.to_vec2())
                            / shown.len() as f32;
                        let square = drafting::outward(a, b, middle.to_pos2());
                        let out = |q: (f64, f64)| way(q, step).unwrap_or(square);
                        drafting::dimension(
                            painter,
                            p,
                            (a, b),
                            (out(last), out(next)),
                            drafting::OFF,
                            &size(mm),
                            &mut placed,
                        );
                    }
                }
            }
        }
    }
    if let Some(((x, y), across)) = panel.circle_preview() {
        let r = across / 2.0;
        let Some(ring) = (0..=64)
            .map(|k| {
                let a = std::f64::consts::TAU * f64::from(k) / 64.0;
                to_screen(plane.at((x + r * a.cos(), y + r * a.sin())))
            })
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        dashed(&ring);
        // Its width across it, through its middle, the arrows touching the rim.
        let rim = |side: f64| to_screen(plane.at((x + side * r, y)));
        if let (Some(a), Some(b)) = (rim(-1.0), rim(1.0)) {
            let none = (egui::Vec2::ZERO, egui::Vec2::ZERO);
            drafting::dimension(painter, p, (a, b), none, 0.0, &size(across), &mut placed);
        }
    }
    if let (Some(((x, y, z), diameter)), Some(top)) = (panel.hole_preview(), &panel.top) {
        let r = diameter / 2.0;
        let Some(circle) = (0..=40)
            .map(|k| {
                let a = std::f64::consts::TAU * f64::from(k) / 40.0;
                to_screen((x + r * a.cos(), y + r * a.sin(), z))
            })
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        dashed(&circle);
        // A centre punch's cross, the same size however far away: where the hole goes, even
        // when the hole itself is a few pixels across.
        if let Some(c) = to_screen((x, y, z)) {
            let ink = Stroke::new(theme::line::HAIR, p.ink);
            painter.line_segment([c - vec2(6.0, 0.0), c + vec2(6.0, 0.0)], ink);
            painter.line_segment([c - vec2(0.0, 6.0), c + vec2(0.0, 6.0)], ink);
        }
        // Where it goes: from the left edge and from the front edge to the centre mark, along the
        // two lines you would mark it out with. Its size hangs on a leader from the rim.
        let marks = [
            ((top.min.0, y), x - top.min.0),
            ((x, top.min.1), y - top.min.1),
        ];
        for ((ex, ey), mm) in marks {
            if let (Some(edge), Some(middle)) = (to_screen((ex, ey, z)), to_screen((x, y, z))) {
                let none = (egui::Vec2::ZERO, egui::Vec2::ZERO);
                drafting::dimension(
                    painter,
                    p,
                    (edge, middle),
                    none,
                    0.0,
                    &size(mm),
                    &mut placed,
                );
            }
        }
        if let Some(rim) = to_screen((x + r, y, z)) {
            let note = format!("{} hole", size(diameter));
            drafting::leader(painter, p, rim, &note, &mut placed);
        }
    }
    if let (Tool::Space, Some(space)) = (panel.tool, panel.space_preview()) {
        paint_space(
            painter,
            &space,
            panel.extent,
            p,
            panel.system,
            &to_screen,
            true,
        );
    }
    // The edge under the pointer, which a click would pick: a plain line, lighter than a pick.
    if panel.picks_edges() {
        if let Some(edge) = &panel.hover {
            let shown: Option<Vec<_>> = edge.polyline().iter().map(|&q| to_screen(q)).collect();
            if let Some(shown) = shown {
                painter.add(egui::Shape::line(
                    shown,
                    Stroke::new(theme::line::EDGE, p.ink),
                ));
            }
        }
    }
    // A dado or rabbet: the groove's box where it will be cut, and its depth on a leader.
    if let (Tool::LetIn, Ok(Outcome::LetIn { depth_mm, .. }), Some(Ok(c))) =
        (panel.tool, panel.outcome(), panel.contact())
    {
        let k = c.axis;
        let deep = |q: [f64; 3]| {
            let mut q = q;
            q[k] += c.toward * depth_mm;
            q
        };
        let others = [(k + 1) % 3, (k + 2) % 3];
        let corner = |a: bool, b: bool| {
            let mut q = c.lo;
            q[others[0]] = if a { c.hi[others[0]] } else { c.lo[others[0]] };
            q[others[1]] = if b { c.hi[others[1]] } else { c.lo[others[1]] };
            q
        };
        let ring = [
            corner(false, false),
            corner(true, false),
            corner(true, true),
            corner(false, true),
        ];
        let heavy = Stroke::new(theme::line::STRUCTURE, p.ink);
        let at = |q: [f64; 3]| to_screen((q[0], q[1], q[2]));
        for i in 0..4 {
            let (a, b) = (ring[i], ring[(i + 1) % 4]);
            for (a, b) in [(a, b), (deep(a), deep(b)), (a, deep(a))] {
                if let (Some(a), Some(b)) = (at(a), at(b)) {
                    painter.line_segment([a, b], heavy);
                }
            }
        }
        if let Some(tip) = at(deep(corner(true, true))) {
            let note = format!("{} {}", size(depth_mm), c.kind.words().to_lowercase());
            drafting::leader(painter, p, tip, &note, &mut placed);
        }
    }
    // Dowels: each one across where the parts meet, as long as it is, and their size on a leader.
    if let (
        Tool::Dowels,
        Ok(Outcome::Dowels {
            diameter_mm,
            length_mm,
            ..
        }),
        Some(Ok(c)),
    ) = (panel.tool, panel.outcome(), panel.contact())
    {
        let (into_outer, into_inner) = dowel_depths(&c, length_mm);
        let heavy = Stroke::new(theme::line::STRUCTURE, p.ink);
        let places = joint_places(&c);
        let along = |q: [f64; 3], by: f64| {
            let mut q = q;
            q[c.axis] += c.toward * by;
            to_screen((q[0], q[1], q[2]))
        };
        for &q in &places {
            if let (Some(a), Some(b)) = (along(q, -into_inner), along(q, into_outer)) {
                painter.line_segment([a, b], heavy);
                painter.circle_filled(a + (b - a) / 2.0, 2.5, p.ink);
            }
        }
        if let Some(tip) = places.last().and_then(|&q| along(q, into_outer)) {
            let note = format!("{} \u{d7} {} dowels", places.len(), size(diameter_mm));
            drafting::leader(painter, p, tip, &note, &mut placed);
        }
    }
    // Screws: each one from its head on the far face through to its tip, and their size on a leader.
    if let (
        Tool::Screws,
        Ok(Outcome::Screws {
            screw, length_mm, ..
        }),
        Some(Ok(c)),
    ) = (panel.tool, panel.outcome(), panel.contact())
    {
        let heavy = Stroke::new(theme::line::STRUCTURE, p.ink);
        let places = joint_places(&c);
        let along = |q: [f64; 3], by: f64| {
            let mut q = q;
            q[c.axis] += c.toward * by;
            to_screen((q[0], q[1], q[2]))
        };
        for &q in &places {
            if let (Some(head), Some(tip)) = (along(q, c.thick), along(q, c.thick - length_mm)) {
                painter.line_segment([head, tip], heavy);
                painter.circle_filled(head, 3.0, p.ink);
            }
        }
        if let Some(tip) = places.last().and_then(|&q| along(q, c.thick)) {
            let note = format!(
                "{} \u{d7} {} \u{d7} {} screws",
                places.len(),
                screw.name,
                size(length_mm)
            );
            drafting::leader(painter, p, tip, &note, &mut placed);
        }
    }
    // Pocket screws: each from its pocket's mouth on the underside, out of the end and on into
    // the other part, and their length on a leader.
    if let (Tool::Pockets, Ok(Outcome::Pockets { length_mm, .. }), Some(Ok(c))) =
        (panel.tool, panel.outcome(), panel.contact())
    {
        if let Ok(pk) = pockets(&c, length_mm) {
            let heavy = Stroke::new(theme::line::STRUCTURE, p.ink);
            let at = |m: &[f64; 3], by: f64| {
                to_screen((
                    m[0] + pk.way[0] * by,
                    m[1] + pk.way[1] * by,
                    m[2] + pk.way[2] * by,
                ))
            };
            for m in &pk.mouths {
                if let (Some(mouth), Some(tip)) = (at(m, 0.0), at(m, pk.reach + pk.into_outer)) {
                    painter.line_segment([mouth, tip], heavy);
                    painter.circle_filled(mouth, 3.0, p.ink);
                }
            }
            if let Some(tip) = pk.mouths.last().and_then(|m| at(m, 0.0)) {
                let note = format!("{} pocket screws, {}", pk.mouths.len(), size(length_mm));
                drafting::leader(painter, p, tip, &note, &mut placed);
            }
        }
    }
    // Cam locks: each cam's housing as a ring on the face it is set in, and the bolt from the
    // other part to the cam's middle; the distance on a leader.
    if let (Tool::Cams, Ok(Outcome::Cams { from_end_mm, .. }), Some(Ok(c))) =
        (panel.tool, panel.outcome(), panel.contact())
    {
        if let Ok(k) = cams(&c, &panel.parts[panel.pair.0], from_end_mm) {
            let heavy = Stroke::new(theme::line::STRUCTURE, p.ink);
            let at = |q: &[f64; 3], by: f64| {
                to_screen((
                    q[0] + k.toward[0] * by,
                    q[1] + k.toward[1] * by,
                    q[2] + k.toward[2] * by,
                ))
            };
            for (q, h) in k.places.iter().zip(&k.housings) {
                if let (Some(head), Some(tip)) = (at(q, -from_end_mm), at(q, k.bolt_depth)) {
                    painter.line_segment([head, tip], heavy);
                }
                if let Some(ring) = at(h, 0.0) {
                    painter.circle_stroke(ring, 5.0, heavy);
                }
            }
            if let Some(tip) = k.housings.last().and_then(|h| at(h, 0.0)) {
                let note = format!("{} cam locks, {} in", k.places.len(), size(from_end_mm));
                drafting::leader(painter, p, tip, &note, &mut placed);
            }
        }
    }
    let treated = match panel.outcome() {
        Ok(Outcome::Round {
            edges,
            radius_mm,
            picked,
        }) => Some((edges, picked, format!("{} round", size(radius_mm)))),
        Ok(Outcome::Bevel {
            edges,
            distance_mm,
            picked,
        }) => Some((edges, picked, format!("{} bevel", size(distance_mm)))),
        _ => None,
    };
    if let (Some(top), Some((edges, picked, note))) = (&panel.top, treated) {
        // The edges it takes, heavy, as a pencil line along each one before the bit goes in.
        let heavy = Stroke::new(theme::line::STRUCTURE, p.ink);
        let mut first = None;
        let pieces = edge_segments(top, edges).into_iter().chain(
            picked
                .iter()
                .flat_map(|e| [[e.start, e.mid], [e.mid, e.end]]),
        );
        for [a, b] in pieces {
            if let (Some(a), Some(b)) = (to_screen(a), to_screen(b)) {
                painter.line_segment([a, b], heavy);
                first.get_or_insert(a + (b - a) / 2.0);
            }
        }
        if let Some(at) = first {
            drafting::leader(painter, p, at, &note, &mut placed);
        }
    }
}

/// Shows `panel` in a fixed area at the top left of `canvas` (attached to the ribbon above it,
/// S2.4). Returns what to do, if anything.
pub fn show_over(
    ctx: &egui::Context,
    canvas: egui::Rect,
    panel: &mut TaskPanel,
    p: &Palette,
    enter: bool,
) -> Option<Outcome> {
    let mut out = None;
    egui::Area::new(egui::Id::unique("task-panel"))
        .fixed_pos(canvas.min + vec2(12.0, 12.0))
        .movable(false)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            frame(p).show(ui, |ui| {
                ui.set_width(WIDTH);
                out = panel.show(ui, p, enter);
            });
        });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Dado or rabbet" finds the shelf against the side and starts the dado a third deep (6 mm
    /// in an 18 mm side, 1/4 in in a 3/4 in one), a rabbet half deep; a depth through the side is
    /// refused with both sizes, and one part alone has nothing to let in.
    #[test]
    fn a_dado_panel_finds_the_parts_and_starts_a_third_deep() {
        let b = |name: &str, lo: [f64; 3], hi: [f64; 3]| PartBox {
            name: name.into(),
            lo,
            hi,
        };
        let side = b("Side", [-9.0, -150.0, 0.0], [9.0, 150.0, 400.0]);
        let shelf = b("Shelf", [9.0, -150.0, 200.0], [409.0, 150.0, 218.0]);
        let mut panel = TaskPanel::let_in(vec![side.clone(), shelf], System::Metric);
        assert_eq!(panel.pair, (1, 0), "the shelf into the side");
        assert_eq!(panel.rows[0].text, "6 mm");
        assert_eq!(
            panel.outcome(),
            Ok(Outcome::LetIn {
                inner: "Shelf".into(),
                outer: "Side".into(),
                depth_mm: 6.0
            })
        );
        panel.rows[0].text = "18 mm".into();
        let through = panel.outcome().unwrap_err();
        assert!(
            through.contains("would go through") && through.contains("18 mm thick"),
            "{through}"
        );

        let inch_side = b("Side", [-9.525, -150.0, 0.0], [9.525, 150.0, 400.0]);
        let inch_shelf = b("Shelf", [9.525, -150.0, 200.0], [409.525, 150.0, 218.0]);
        let inches = TaskPanel::let_in(vec![inch_side, inch_shelf], System::Imperial);
        assert_eq!(inches.rows[0].text, "1/4\"");

        let low = b("Shelf", [9.0, -150.0, 0.0], [409.0, 150.0, 18.0]);
        let rabbet = TaskPanel::let_in(vec![side.clone(), low], System::Metric);
        assert_eq!(rabbet.rows[0].text, "9 mm");
        assert!(
            rabbet.rows[0].label.contains("rabbet"),
            "{}",
            rabbet.rows[0].label
        );

        let one = TaskPanel::let_in(vec![side], System::Metric);
        assert_eq!(one.outcome(), Err(NOTHING_TO_LET_IN.to_string()));
    }

    #[test]
    fn a_dowels_panel_starts_with_the_thickest_dowel_that_fits() {
        let b = |name: &str, lo: [f64; 3], hi: [f64; 3]| PartBox {
            name: name.into(),
            lo,
            hi,
        };
        let side = b("Side", [-9.0, -150.0, 0.0], [9.0, 150.0, 400.0]);
        let shelf = b("Shelf", [9.0, -150.0, 200.0], [409.0, 150.0, 218.0]);
        let mut panel = TaskPanel::dowels(vec![side.clone(), shelf], System::Metric);
        assert_eq!(panel.tool, Tool::Dowels);
        assert_eq!(panel.pair, (1, 0), "the shelf's end against the side");
        assert_eq!(
            texts(&panel),
            ["8 mm", "30 mm"],
            "18 mm stock takes 8 mm dowels"
        );
        assert_eq!(
            panel.outcome(),
            Ok(Outcome::Dowels {
                inner: "Shelf".into(),
                outer: "Side".into(),
                diameter_mm: 8.0,
                length_mm: 30.0
            })
        );
        panel.rows[0].text = "18 mm".into();
        let thick = panel.outcome().unwrap_err();
        assert!(thick.contains("as thick as"), "{thick}");

        let inch_side = b("Side", [-9.525, -150.0, 0.0], [9.525, 150.0, 400.0]);
        let inch_shelf = b("Shelf", [9.525, -150.0, 200.0], [409.525, 150.0, 219.05]);
        let inches = TaskPanel::dowels(vec![inch_side, inch_shelf], System::Imperial);
        assert_eq!(
            texts(&inches),
            ["3/8\"", "1 1/4\""],
            "3/4 in stock takes 3/8 in"
        );

        let one = TaskPanel::dowels(vec![side], System::Metric);
        assert_eq!(one.outcome(), Err(NOTHING_TO_DOWEL.to_string()));
    }

    #[test]
    fn a_screws_panel_starts_with_a_screw_two_and_a_half_times_the_side() {
        let b = |name: &str, lo: [f64; 3], hi: [f64; 3]| PartBox {
            name: name.into(),
            lo,
            hi,
        };
        let side = b("Side", [-9.0, -150.0, 0.0], [9.0, 150.0, 400.0]);
        let shelf = b("Shelf", [9.0, -150.0, 200.0], [409.0, 150.0, 218.0]);
        let mut panel = TaskPanel::screws(vec![side.clone(), shelf], System::Metric);
        assert_eq!(panel.tool, Tool::Screws);
        assert_eq!(panel.pair, (1, 0), "through the side into the shelf's end");
        assert_eq!(texts(&panel), ["45 mm"], "18 mm stock takes a 45 mm screw");
        assert_eq!(panel.wood_screw.map(|s| s.name), Some("4 mm"));
        assert_eq!(
            panel.outcome(),
            Ok(Outcome::Screws {
                inner: "Shelf".into(),
                outer: "Side".into(),
                screw: crate::design::WOOD_SCREWS[1],
                length_mm: 45.0
            })
        );
        panel.rows[0].text = "18 mm".into();
        let short = panel.outcome().unwrap_err();
        assert!(short.contains("would not reach Shelf"), "{short}");
        panel.rows[0].text = "500 mm".into();
        let long = panel.outcome().unwrap_err();
        assert!(long.contains("far end of Shelf"), "{long}");

        let inch_side = b("Side", [-9.525, -150.0, 0.0], [9.525, 150.0, 400.0]);
        let inch_shelf = b("Shelf", [9.525, -150.0, 200.0], [409.525, 150.0, 219.05]);
        let inches = TaskPanel::screws(vec![inch_side, inch_shelf], System::Imperial);
        assert_eq!(
            texts(&inches),
            ["1 3/4\""],
            "3/4 in stock takes a 1 3/4 in screw"
        );
        assert_eq!(inches.wood_screw.map(|s| s.name), Some("#8"));
        assert_eq!(in_64ths(inches.wood_screw.unwrap().clearance), "11/64\"");
        assert_eq!(in_64ths(inches.wood_screw.unwrap().pilot), "3/32\"");

        let one = TaskPanel::screws(vec![side], System::Metric);
        assert_eq!(one.outcome(), Err(NOTHING_TO_SCREW.to_string()));
    }

    #[test]
    fn a_pocket_screws_panel_starts_from_the_jigs_chart() {
        let b = |name: &str, lo: [f64; 3], hi: [f64; 3]| PartBox {
            name: name.into(),
            lo,
            hi,
        };
        let side = b("Side", [-9.0, -150.0, 0.0], [9.0, 150.0, 400.0]);
        let shelf = b("Shelf", [9.0, -150.0, 200.0], [409.0, 150.0, 218.0]);
        let mut panel = TaskPanel::pockets(vec![side.clone(), shelf], System::Metric);
        assert_eq!(panel.tool, Tool::Pockets);
        assert_eq!(
            panel.pair,
            (1, 0),
            "pockets in the shelf, screwed into the side"
        );
        assert_eq!(
            texts(&panel),
            ["32 mm"],
            "18 mm stock takes 32 mm pocket screws"
        );
        assert_eq!(
            panel.outcome(),
            Ok(Outcome::Pockets {
                inner: "Shelf".into(),
                outer: "Side".into(),
                length_mm: 32.0
            })
        );
        panel.rows[0].text = "63 mm".into();
        let long = panel.outcome().unwrap_err();
        assert!(long.contains("too long for a part 18 mm thick"), "{long}");

        let inch_side = b("Side", [-9.525, -150.0, 0.0], [9.525, 150.0, 400.0]);
        let inch_shelf = b("Shelf", [9.525, -150.0, 200.0], [409.525, 150.0, 219.05]);
        let inches = TaskPanel::pockets(vec![inch_side, inch_shelf], System::Imperial);
        assert_eq!(
            texts(&inches),
            ["1 1/4\""],
            "3/4 in stock takes 1 1/4 in screws"
        );

        let thin = b("Shelf", [9.0, -150.0, 200.0], [409.0, 150.0, 210.0]);
        let thin = TaskPanel::pockets(vec![side.clone(), thin], System::Metric);
        let why = thin.outcome().unwrap_err();
        assert!(why.contains("at least 12 mm thick"), "{why}");

        let one = TaskPanel::pockets(vec![side], System::Metric);
        assert_eq!(one.outcome(), Err(NOTHING_TO_POCKET.to_string()));
    }

    #[test]
    fn a_cam_locks_panel_starts_34_mm_from_the_end() {
        let b = |name: &str, lo: [f64; 3], hi: [f64; 3]| PartBox {
            name: name.into(),
            lo,
            hi,
        };
        let side = b("Side", [-9.0, -150.0, 0.0], [9.0, 150.0, 400.0]);
        let shelf = b("Shelf", [9.0, -150.0, 200.0], [409.0, 150.0, 218.0]);
        let mut panel = TaskPanel::cams(vec![side.clone(), shelf], System::Metric);
        assert_eq!(panel.tool, Tool::Cams);
        assert_eq!(
            panel.pair,
            (1, 0),
            "cams in the shelf, bolted into the side"
        );
        assert_eq!(texts(&panel), ["34 mm"]);
        assert_eq!(
            panel.outcome(),
            Ok(Outcome::Cams {
                inner: "Shelf".into(),
                outer: "Side".into(),
                from_end_mm: 34.0
            })
        );
        panel.rows[0].text = "5 mm".into();
        let near = panel.outcome().unwrap_err();
        assert!(near.contains("would break out"), "{near}");

        let thin = b("Shelf", [9.0, -150.0, 200.0], [409.0, 150.0, 212.0]);
        let thin = TaskPanel::cams(vec![side.clone(), thin], System::Metric);
        let why = thin.outcome().unwrap_err();
        assert!(why.contains("15 mm to 22 mm thick"), "{why}");

        let one = TaskPanel::cams(vec![side], System::Metric);
        assert_eq!(one.outcome(), Err(NOTHING_TO_CAM.to_string()));
    }

    /// Clicks on the parts fill a joint's choosers in turn, the part let in and then the part it
    /// goes into, and the panel says what that pair makes; a name it does not list changes
    /// nothing.
    #[test]
    fn clicking_the_parts_fills_the_choosers_in_turn() {
        let b = |name: &str, lo: [f64; 3], hi: [f64; 3]| PartBox {
            name: name.into(),
            lo,
            hi,
        };
        let side = b("Side", [-9.0, -150.0, 0.0], [9.0, 150.0, 400.0]);
        let shelf = b("Shelf", [9.0, -150.0, 200.0], [409.0, 150.0, 218.0]);
        let mut panel = TaskPanel::dowels(vec![side, shelf], System::Metric);
        assert_eq!(panel.pair, (1, 0));
        panel.pick_part("Side");
        assert_eq!(panel.pair, (0, 0));
        assert_eq!(
            panel.outcome(),
            Err("Choose two different parts.".to_string())
        );
        panel.pick_part("Shelf");
        assert_eq!(panel.pair, (0, 1));
        let wrong = panel.outcome().unwrap_err();
        assert!(wrong.contains("instead"), "{wrong}");
        panel.pick_part("Shelf");
        panel.pick_part("Side");
        assert_eq!(panel.pair, (1, 0));
        assert!(panel.outcome().is_ok(), "{:?}", panel.outcome());
        panel.pick_part("Bench");
        assert_eq!(panel.pair, (1, 0), "not a part: nothing changes");
        assert_eq!(panel.next_pick, 0);
    }

    /// A joint's panel says what the workshop makes it with, by the taxonomy's capabilities and
    /// the maker's own names for the tools, or what it still needs; nothing with no workshop.
    #[test]
    fn a_joint_says_which_of_your_tools_make_it() {
        let shop = |tools: &[(&str, &str)]| -> Vec<(String, String)> {
            tools
                .iter()
                .map(|(k, l)| (k.to_string(), l.to_string()))
                .collect()
        };
        assert_eq!(
            joint_tools(Tool::LetIn, &shop(&[("router", "")])),
            Some("With your router.".into())
        );
        assert_eq!(
            joint_tools(Tool::Screws, &shop(&[("drill_driver", "Drill driver")])),
            Some("With your drill driver.".into()),
            "My workshop keeps an unnamed tool under its kind's name"
        );
        assert_eq!(
            joint_tools(Tool::LetIn, &shop(&[("hand_saw", ""), ("chisels", "")])),
            Some("With your hand saw and chisels.".into()),
            "no router: sawn and chiselled out"
        );
        assert_eq!(
            joint_tools(Tool::Dowels, &shop(&[("drill_driver", "Cordless drill")])),
            Some("Needs a dowel jig: not in My workshop yet.".into())
        );
        assert_eq!(
            joint_tools(
                Tool::Pockets,
                &shop(&[("drill_driver", "Cordless drill"), ("pocket_hole_jig", "")])
            ),
            Some("With your pocket-hole jig and Cordless drill.".into())
        );
        assert_eq!(
            joint_tools(Tool::Screws, &shop(&[("drill_driver", "")])),
            Some("With your drill driver.".into()),
            "one tool for both: named once"
        );
        assert_eq!(joint_tools(Tool::Cams, &[]), None, "no workshop yet");
        assert_eq!(joint_tools(Tool::Round, &shop(&[("router", "")])), None);

        // The joint menu: what the tools make first, in the Join group's order; the rest after.
        let menu = joint_menu(&shop(&[("drill_driver", ""), ("pocket_hole_jig", "")]));
        let order: Vec<Tool> = menu.iter().map(|(t, _)| *t).collect();
        assert_eq!(
            order,
            [
                Tool::Screws,
                Tool::Pockets,
                Tool::Cams,
                Tool::LetIn,
                Tool::Dowels
            ]
        );
        assert_eq!(menu[0].1.as_deref(), Some("With your drill driver."));
        assert_eq!(
            menu[4].1.as_deref(),
            Some("Needs a dowel jig: not in My workshop yet.")
        );
        let menu = joint_menu(&[]);
        assert_eq!(
            menu.iter().map(|(t, _)| *t).collect::<Vec<_>>(),
            JOINTS,
            "no workshop: the group's order"
        );
        assert!(menu.iter().all(|(_, say)| say.is_none()));
    }

    fn texts(panel: &TaskPanel) -> Vec<&str> {
        panel.rows.iter().map(|r| r.text.as_str()).collect()
    }

    #[test]
    fn a_new_panel_offers_a_board_in_the_projects_units() {
        let m = TaskPanel::new(Tool::Outline, System::Metric);
        assert_eq!(texts(&m), ["300 mm", "200 mm"]);
        assert_eq!(
            texts(&TaskPanel::new(Tool::Solid, System::Metric)),
            ["18 mm"]
        );
        let i = TaskPanel::new(Tool::Solid, System::Imperial);
        assert_eq!(i.rows[0].text, system::show(19.05, System::Imperial));
        // 3/4 in, kept to the document's 1/64 in (floating point, not an exact 19.05).
        let Ok(Outcome::Solid { height_mm }) = i.outcome() else {
            panic!("the default reads")
        };
        assert!((height_mm - 19.05).abs() < 1e-9, "{height_mm}");
    }

    #[test]
    fn enter_through_the_defaults_draws_a_sensible_outline() {
        let m = TaskPanel::new(Tool::Outline, System::Metric);
        assert_eq!(
            m.outcome(),
            Ok(Outcome::Outline {
                centre: (0.0, 0.0),
                width_mm: 300.0,
                depth_mm: 200.0
            })
        );
    }

    /// The worked examples of a drag: corners snap to the 10 mm grid, either direction works, and
    /// a drag shorter than one square still draws one square.
    #[test]
    fn a_drag_draws_the_rectangle_between_its_snapped_corners() {
        for (a, b, want) in [
            ((-3.0, 4.0), (148.0, 101.0), ((75.0, 50.0), 150.0, 100.0)),
            ((100.0, 100.0), (-52.0, 38.0), ((25.0, 70.0), 150.0, 60.0)),
            ((0.0, 0.0), (2.0, -3.0), ((5.0, 5.0), 10.0, 10.0)),
        ] {
            assert_eq!(dragged(a, b, 10.0), want, "{a:?} to {b:?}");
        }
    }

    /// The worked examples of a circle's drag: the middle snaps, the reach snaps, and a short drag
    /// still draws a circle two squares across.
    #[test]
    fn a_circle_is_dragged_from_its_middle_outward() {
        for (a, b, want) in [
            ((3.0, -4.0), (0.0, 48.0), ((0.0, 0.0), 100.0)),
            ((52.0, 0.0), (52.0, 33.0), ((50.0, 0.0), 60.0)),
            ((0.0, 0.0), (30.0, 40.0), ((0.0, 0.0), 100.0)),
            ((0.0, 0.0), (1.0, 1.0), ((0.0, 0.0), 20.0)),
        ] {
            assert_eq!(dragged_circle(a, b, 10.0), want, "{a:?} to {b:?}");
        }
        let mut m = TaskPanel::new(Tool::Circle, System::Metric);
        assert_eq!(texts(&m), ["100 mm"]);
        m.drag((52.0, 0.0), (52.0, 33.0));
        assert_eq!(texts(&m), ["60 mm"]);
        assert_eq!(m.circle_preview(), Some(((50.0, 0.0), 60.0)));
        assert_eq!(m.preview(), None, "not a rectangle");
        let i = TaskPanel::new(Tool::Circle, System::Imperial);
        assert_eq!(i.rows[0].text, system::show(101.6, System::Imperial));
    }

    #[test]
    fn a_drag_fills_in_the_sizes_and_the_place() {
        let mut m = TaskPanel::new(Tool::Outline, System::Metric);
        m.refused = Some("an earlier refusal".into());
        m.drag((-3.0, 4.0), (148.0, 101.0));
        assert_eq!(texts(&m), ["150 mm", "100 mm"]);
        assert_eq!(m.preview(), Some(((75.0, 50.0), 150.0, 100.0)));
        assert_eq!(m.refused, None, "the drag is a new answer");
        // An imperial project snaps to the quarter inch: 4 in by 2 in.
        let mut i = TaskPanel::new(Tool::Outline, System::Imperial);
        i.drag((0.0, 0.0), (100.0, 50.0));
        let Some((_, w, d)) = i.preview() else {
            panic!("reads")
        };
        assert!((w - 101.6).abs() < 0.2 && (d - 50.8).abs() < 0.2, "{w} {d}");
        // Only the outline is drawn by dragging.
        let mut s = TaskPanel::new(Tool::Solid, System::Metric);
        s.drag((0.0, 0.0), (100.0, 50.0));
        assert_eq!(texts(&s), ["18 mm"]);
        assert_eq!(s.preview(), None);
    }

    /// The top of a 300 x 200 x 18 mm board centred on the origin.
    fn board_top() -> Top {
        Top {
            body: "Body1".into(),
            min: (-150.0, -100.0),
            max: (150.0, 100.0),
            z: 18.0,
            base: 0.0,
        }
    }

    #[test]
    fn a_round_over_panel_starts_on_the_top_edges_with_a_small_bit() {
        let mut m = TaskPanel::round(board_top(), System::Metric);
        assert_eq!(texts(&m), ["3 mm"]);
        assert_eq!(
            m.outcome(),
            Ok(Outcome::Round {
                edges: Edges::Top,
                radius_mm: 3.0,
                picked: Vec::new()
            })
        );
        m.edges = Edges::All;
        m.rows[0].text = "6 mm".into();
        assert_eq!(
            m.outcome(),
            Ok(Outcome::Round {
                edges: Edges::All,
                radius_mm: 6.0,
                picked: Vec::new()
            })
        );
        let i = TaskPanel::round(board_top(), System::Imperial);
        assert_eq!(i.rows[0].text, system::show(3.175, System::Imperial));
        assert_eq!(
            TaskPanel::new(Tool::Round, System::Metric).outcome(),
            Err(NOTHING_TO_ROUND.to_string()),
            "no part, nothing to ask"
        );
    }

    #[test]
    fn a_hole_panel_starts_in_the_middle_of_the_top_with_a_screw_hole() {
        let m = TaskPanel::hole(board_top(), System::Metric);
        assert_eq!(texts(&m), ["5 mm", "150 mm", "100 mm", "9 mm"]);
        assert_eq!(
            m.outcome(),
            Ok(Outcome::Hole {
                at: (0.0, 0.0, 18.0),
                diameter_mm: 5.0,
                depth_mm: None
            }),
            "right through until it is told to stop short"
        );
        let i = TaskPanel::hole(board_top(), System::Imperial);
        assert_eq!(i.rows[0].text, system::show(4.7625, System::Imperial));
        assert_eq!(
            TaskPanel::new(Tool::Hole, System::Metric).outcome(),
            Err(NOTHING_TO_DRILL.to_string()),
            "no part, nothing to ask"
        );
    }

    /// "What it's made of" starts on the kind the part is, or birch plywood, says the part's
    /// weight in the kind picked before anything changes, and needs a part.
    #[test]
    fn the_material_panel_starts_on_a_kind_and_says_the_weight() {
        let mm3 = Some(300.0 * 200.0 * 18.0);
        let m = TaskPanel::material(board_top(), mm3, "Default", System::Metric);
        assert_eq!(m.kind.map(|k| k.name), Some("Birch plywood"));
        assert_eq!(
            m.weight_words().as_deref(),
            Some("This part: about 734 g in birch plywood.")
        );
        let mut m = TaskPanel::material(board_top(), mm3, "Oak", System::Metric);
        assert_eq!(m.kind.map(|k| k.name), Some("Oak"));
        m.kind = materials::kind("Steel");
        assert!(matches!(m.outcome(), Ok(Outcome::Material { kind }) if kind.name == "Steel"));
        assert_eq!(
            TaskPanel::new(Tool::Material, System::Metric).outcome(),
            Err(NOTHING_TO_MAKE_OF.to_string())
        );
    }

    /// "What it is for" keeps what is typed, trimmed; Enter through it untouched keeps the name
    /// it has and a plain goal, so the question never blocks (S10.4).
    #[test]
    fn what_it_is_for_has_a_default_enter_keeps() {
        let m = TaskPanel::intent("Spice rack", "", System::Metric);
        assert_eq!(
            m.outcome(),
            Ok(Outcome::Intent {
                name: "Spice rack".into(),
                goal: DEFAULT_GOAL.into()
            })
        );
        let mut m = TaskPanel::intent("", "", System::Metric);
        m.goal_text = "  A shelf for the hall  ".into();
        assert_eq!(
            m.outcome(),
            Ok(Outcome::Intent {
                name: "My project".into(),
                goal: "A shelf for the hall".into()
            })
        );
    }

    /// A shape's corners snap to the grid, a click on the corner just placed is not a second
    /// one, and fewer than three are refused with what to do.
    #[test]
    fn a_shape_is_clicked_corner_by_corner() {
        let mut m = TaskPanel::new(Tool::Shape, System::Metric);
        assert_eq!(m.outcome(), Err(TOO_FEW_CORNERS.to_string()));
        m.add_corner((1.0, -2.0));
        m.add_corner((1.0, -2.0));
        m.add_corner((98.0, 3.0));
        assert_eq!(m.corners, vec![(0.0, 0.0), (100.0, 0.0)]);
        assert_eq!(m.outcome(), Err(TOO_FEW_CORNERS.to_string()));
        m.add_corner((52.0, 81.0));
        assert_eq!(
            m.outcome(),
            Ok(Outcome::Shape {
                corners: vec![(0.0, 0.0), (100.0, 0.0), (50.0, 80.0)]
            })
        );
        m.point_at(Some((14.0, 26.0)));
        assert_eq!(m.next, Some((10.0, 30.0)));
    }

    /// With a part, a new outline still starts on the bench (never on the part by surprise), and
    /// "Make it solid" starts from adding onto the part only when the outline is on it.
    #[test]
    fn a_part_opens_drawing_on_it_and_adding_to_it() {
        let o = TaskPanel::new(Tool::Outline, System::Metric).with_part(Some(board_top()), false);
        assert!(!o.on_part(), "the bench first");
        assert_eq!(o.plane(), Plane::BENCH);
        assert!(o.offers_part());
        let s = TaskPanel::new(Tool::Solid, System::Metric).with_part(Some(board_top()), false);
        assert_eq!(
            s.pull,
            Pull::NewPart,
            "an outline on the bench is a new part"
        );
        let s = TaskPanel::new(Tool::Solid, System::Metric).with_part(Some(board_top()), true);
        assert_eq!(s.pull, Pull::AddOn, "an outline on the part adds onto it");
        let s = TaskPanel::new(Tool::Solid, System::Metric).with_part(None, false);
        assert!(!s.offers_part(), "no part, nothing to offer");
    }

    /// "Where it goes": a space with room round the part to start, read back as typed, refused
    /// when a size is nothing; a space said before opens as it was.
    #[test]
    fn where_it_goes_starts_with_room_round_the_part() {
        let extent = Some(([-150.0, -100.0, 0.0], [150.0, 100.0, 18.0]));
        let mut s = TaskPanel::space(None, extent, System::Metric);
        let roomy = Space {
            width: 350.0,
            depth: 250.0,
            height: 50.0,
        };
        assert_eq!(s.space_preview(), Some(roomy));
        s.rows[0].text = "320 mm".into();
        assert_eq!(
            s.outcome(),
            Ok(Outcome::Space(Some(Space {
                width: 320.0,
                ..roomy
            })))
        );
        s.rows[2].text = "0".into();
        let refused = s.outcome().unwrap_err();
        assert!(refused.contains("height of the space is zero"), "{refused}");
        let kept = Space {
            width: 600.0,
            depth: 300.0,
            height: 400.0,
        };
        let again = TaskPanel::space(Some(kept), extent, System::Metric);
        assert_eq!(again.space_preview(), Some(kept));
        assert_eq!(space_place(extent), ((0.0, 0.0), 0.0));
        assert_eq!(Tool::Space.heading(), "Where it goes");
        assert_eq!(
            crate::design::Answer::Space {
                before: None,
                after: Some(kept)
            }
            .label(),
            "Where it goes"
        );
    }

    /// Drawing on a side of the part: the outline starts again from the middle of that side, a
    /// size too big for it comes down to half the side, and the second size is how tall it is.
    /// The bench and the top share the design's own x and y, so moving between them keeps the
    /// place.
    #[test]
    fn drawing_on_a_side_starts_in_its_middle_and_fits_it() {
        let mut o =
            TaskPanel::new(Tool::Outline, System::Metric).with_part(Some(board_top()), false);
        o.drag((40.0, 20.0), (100.0, 80.0));
        let ((cx, cy), w, d) = o.preview().expect("dragged");
        o.draw_on(Some(Side::Top));
        assert_eq!(o.plane(), Plane::level(18.0));
        assert_eq!(o.preview(), Some(((cx, cy), w, d)), "same place on the top");

        // The board's front is 300 wide and 18 tall: the 60 mm comes down to 10 (half of 18,
        // snapped, never under one square).
        o.draw_on(Some(Side::Front));
        assert!(!o.plane().is_level());
        assert_eq!(o.preview(), Some(((0.0, 0.0), 60.0, 10.0)));
        assert_eq!(o.rows[1].label, "How tall (up the side)");
        o.draw_on(None);
        assert_eq!(o.rows[1].label, "Depth (front to back)");
        assert_eq!(o.plane(), Plane::BENCH);

        // A shape's corners are let go when it moves to an upright side.
        let mut s = TaskPanel::new(Tool::Shape, System::Metric).with_part(Some(board_top()), false);
        s.add_corner((0.0, 0.0));
        s.add_corner((100.0, 0.0));
        s.draw_on(Some(Side::Right));
        assert!(s.corners.is_empty());
    }

    /// "The ones I click": nothing picked is refused with what to do; a click picks an edge, a
    /// second click on the same edge puts it back; the outcome carries the picks in order.
    #[test]
    fn round_over_picks_edges_one_click_at_a_time() {
        let edge = |x: f64| PickedEdge {
            start: (x - 1.0, -100.0, 18.0),
            mid: (x, -100.0, 18.0),
            end: (x + 1.0, -100.0, 18.0),
        };
        let mut m = TaskPanel::round(board_top(), System::Metric);
        assert!(!m.picks_edges(), "the top edges until told otherwise");
        m.edges = Edges::Picked;
        assert!(m.picks_edges());
        assert_eq!(m.outcome(), Err(NOTHING_PICKED.to_string()));
        m.toggle(edge(0.0));
        m.toggle(edge(50.0));
        m.toggle(edge(0.0));
        assert_eq!(m.picked, vec![edge(50.0)], "the second click put it back");
        assert_eq!(
            m.outcome(),
            Ok(Outcome::Round {
                edges: Edges::Picked,
                radius_mm: 3.0,
                picked: vec![edge(50.0)]
            })
        );
        m.edges = Edges::Top;
        assert!(
            matches!(m.outcome(), Ok(Outcome::Round { picked, .. }) if picked.is_empty()),
            "picks count only while picking"
        );
    }

    /// Picking a screw fills in the hole it passes through, from SolidCraft's ISO 273 table;
    /// typing over the diameter forgets the screw. A hole that stops short carries its depth, and
    /// one as deep as the part is refused, since it would go through.
    #[test]
    fn a_hole_is_sized_for_a_screw_and_can_stop_short() {
        let mut m = TaskPanel::hole(board_top(), System::Metric);
        m.size_for("M4");
        assert_eq!(m.rows[0].text, "4.5 mm");
        assert_eq!(m.sized_for(), Some("M4"));
        m.size_for("M8");
        assert_eq!(m.rows[0].text, "9 mm");
        m.rows[0].text = "8 mm".into();
        assert_eq!(m.sized_for(), None, "typed over: no longer the screw's");
        assert!(SCREWS.iter().all(|s| screw_clearance(s).is_some()));

        m.stops_short = true;
        assert!(matches!(
            m.outcome(),
            Ok(Outcome::Hole {
                depth_mm: Some(d),
                ..
            }) if (d - 9.0).abs() < 1e-9
        ));
        m.rows[3].text = "18 mm".into();
        let why = m.outcome().unwrap_err();
        assert!(
            why.starts_with("A hole 18 mm deep goes through the part"),
            "{why}"
        );
        m.stops_short = false;
        assert!(
            m.outcome().is_ok(),
            "right through, the depth does not count"
        );
    }

    #[test]
    fn a_click_on_the_top_places_the_hole_measured_from_the_edges() {
        let mut m = TaskPanel::hole(board_top(), System::Metric);
        // 37 mm from the left edge and 142 mm from the front, snapped to the 10 mm grid.
        m.place((-113.0, 42.0));
        assert_eq!(texts(&m)[..3], ["5 mm", "40 mm", "140 mm"]);
        assert_eq!(m.hole_preview(), Some(((-110.0, 40.0, 18.0), 5.0)));
        m.place((400.0, 0.0));
        assert_eq!(
            m.refused.as_deref(),
            Some("That is off the part. Click on its top.")
        );
        assert_eq!(
            texts(&m)[..3],
            ["5 mm", "40 mm", "140 mm"],
            "a click off the part moves nothing"
        );
        m.place((0.0, 0.0));
        assert_eq!(m.refused, None, "a click on it is a new answer");
    }

    #[test]
    fn a_hole_typed_past_the_part_is_refused_with_its_reason() {
        let mut m = TaskPanel::hole(board_top(), System::Metric);
        m.rows[1].text = "320 mm".into();
        let why = m.outcome().unwrap_err();
        assert!(
            why.starts_with(
                "The hole's middle is 320 mm from the left edge, past the part, which is 300 mm \
                 wide."
            ),
            "{why}"
        );
        assert_eq!(m.hole_preview(), None, "nothing to show");
        m.rows[1].text = "40 mm".into();
        m.rows[2].text = "1 m".into();
        assert!(m.outcome().unwrap_err().contains("200 mm deep"));
    }

    #[test]
    fn sizes_typed_any_way_are_read_in_millimetres() {
        let mut m = TaskPanel::new(Tool::Outline, System::Metric);
        m.rows[0].text = "1 ft".into();
        m.rows[1].text = "15 cm".into();
        assert_eq!(
            m.outcome(),
            Ok(Outcome::Outline {
                centre: (0.0, 0.0),
                width_mm: 304.8,
                depth_mm: 150.0
            })
        );
        let mut i = TaskPanel::new(Tool::Solid, System::Imperial);
        i.rows[0].text = "18 mm".into();
        // Kept at the document's precision, 1/64 in.
        let Ok(Outcome::Solid { height_mm }) = i.outcome() else {
            panic!("reads")
        };
        assert!((height_mm - 18.0).abs() < 0.4, "{height_mm}");
    }

    #[test]
    fn a_size_that_does_not_read_or_is_out_of_range_is_refused_with_its_reason() {
        let mut m = TaskPanel::new(Tool::Outline, System::Metric);
        m.rows[0].text = "wide".into();
        let why = m.outcome().unwrap_err();
        assert!(
            why.starts_with("The width (left to right) \"wide\" doesn't read as a length."),
            "{why}"
        );
        m.rows[0].text = "0".into();
        assert!(m.outcome().unwrap_err().contains("zero"));
        m.rows[0].text = "11 m".into();
        assert!(m.outcome().unwrap_err().contains("more than the 10 m"));
        let mut s = TaskPanel::new(Tool::Solid, System::Metric);
        s.rows[0].text = "-3".into();
        assert!(s.outcome().is_err());
    }

    #[test]
    fn change_a_size_sends_only_what_changed() {
        let sizes = [
            Size {
                name: "width".into(),
                mm: 300.0,
                note: "Width (left to right)".into(),
            },
            Size {
                name: "height".into(),
                mm: 18.0,
                note: String::new(),
            },
        ];
        let mut panel = TaskPanel::sizes(&sizes, System::Metric);
        assert_eq!(texts(&panel), ["300 mm", "18 mm"]);
        assert_eq!(panel.rows[1].label, "height", "no note: the name stands in");
        assert_eq!(panel.outcome(), Ok(Outcome::Sizes(vec![])));
        panel.rows[1].text = "1 in".into();
        assert_eq!(
            panel.outcome(),
            Ok(Outcome::Sizes(vec![("height".into(), 25.4)]))
        );
        assert!(TaskPanel::sizes(&[], System::Metric).rows.is_empty());
    }

    #[test]
    fn the_panels_speak_in_the_steps_words() {
        assert_eq!(Tool::Outline.heading(), crate::journey::OUTLINE_VERB);
        assert_eq!(Tool::Solid.heading(), crate::journey::SOLID_VERB);
    }
}
