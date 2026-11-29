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

use crate::design::Size;
use crate::quantity;
use crate::quest_screen::{accent_button, plain_button};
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
}

impl Tool {
    /// The panel's heading, the same words as the step that opens it.
    pub fn heading(self) -> &'static str {
        match self {
            Tool::Outline => "Draw the outline",
            Tool::Solid => "Make it solid",
            Tool::Sizes => "Change a size",
        }
    }

    /// What the panel's button says: the verb, so the button names what will happen (S7.3).
    pub fn verb(self) -> &'static str {
        match self {
            Tool::Outline => "Draw it",
            Tool::Solid => "Make it solid",
            Tool::Sizes => "Change it",
        }
    }

    /// One line under the heading: what the tool does and where.
    fn lead(self) -> &'static str {
        match self {
            Tool::Outline => {
                "Drag on the grid to draw a rectangle (it snaps to the grid), or type the sizes \
                 any way you like. Enter keeps each one; right-drag moves the view."
            }
            Tool::Solid => {
                "Pull the outline up to make a part as thick as this. A board's thickness is a \
                 good start."
            }
            Tool::Sizes => {
                "Every size you have given, as it is now. Change any of them; the part follows, \
                 and one Undo puts them all back."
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
    /// Why the last attempt was refused, if it was (S7.5: what, why, what to do).
    pub refused: Option<String>,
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
            refused: None,
        }
    }

    /// A drag on the view from `a` to `b` (mm on the bench top) sets the outline's place and
    /// sizes, snapped to the project's grid, written in its system.
    pub fn drag(&mut self, a: (f64, f64), b: (f64, f64)) {
        if self.tool != Tool::Outline || self.rows.len() != 2 {
            return;
        }
        let (centre, w, d) = dragged(a, b, grid_mm(self.system));
        self.centre = centre;
        for (row, mm) in self.rows.iter_mut().zip([w, d]) {
            row.text = system::show(mm, self.system);
        }
        self.refused = None;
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
            Tool::Sizes => Self::with_rows(tool, system, &[]),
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
            (Tool::Solid, [h]) => Ok(Outcome::Solid { height_mm: *h }),
            (Tool::Sizes, _) => Ok(Outcome::Sizes(
                self.rows
                    .iter()
                    .zip(mm.iter().copied())
                    .filter(|(row, mm)| (mm - row.was_mm).abs() > 1e-9)
                    .map(|(row, mm)| (row.name.clone(), mm))
                    .collect(),
            )),
            _ => Err("The panel lost a box. Close it and open it again.".into()),
        }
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
        let system = self.system;
        for row in &mut self.rows {
            ui.label(RichText::new(&row.label).size(11.0).strong().color(p.ink));
            let response = ui.add(
                egui::TextEdit::singleline(&mut row.text)
                    .desired_width(ui.available_width())
                    .font(egui::FontId::proportional(13.0)),
            );
            quantity::confirm_on_leave(&response, &mut row.text, system);
            quantity::say(ui, p, &row.text, system);
        }
        let empty = self.rows.is_empty();
        if empty {
            ui.label(
                RichText::new("There are no sizes to change yet: draw the outline first.")
                    .size(13.0)
                    .color(p.ink),
            );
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

/// Paints the outline `panel` would draw, before it is drawn (S10.3: an answer has a visible
/// consequence at once): a dashed ink rectangle on the bench top, its width written beside one
/// edge and its depth beside the next, in the project's system. `to_screen` places a bench point
/// (mm) in the view; nothing is painted while any corner is out of sight.
pub fn paint_preview(
    painter: &egui::Painter,
    panel: &TaskPanel,
    p: &Palette,
    to_screen: impl Fn((f64, f64)) -> Option<egui::Pos2>,
) {
    let Some(((cx, cy), w, d)) = panel.preview() else {
        return;
    };
    let (x0, x1, y0, y1) = (cx - w / 2.0, cx + w / 2.0, cy - d / 2.0, cy + d / 2.0);
    let Some(c) = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
        .map(&to_screen)
        .into_iter()
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    let mut ring = c.clone();
    ring.push(c[0]);
    painter.extend(egui::Shape::dashed_line(
        &ring,
        Stroke::new(theme::line::EDGE, p.ink),
        8.0,
        5.0,
    ));
    let middle = c.iter().fold(vec2(0.0, 0.0), |s, q| s + q.to_vec2()) / 4.0;
    let font = egui::FontId::monospace(theme::size::LABEL);
    for (a, b, mm) in [(c[0], c[1], w), (c[1], c[2], d)] {
        let mid = a + (b - a) / 2.0;
        let out = (mid.to_vec2() - middle).normalized() * 16.0;
        let galley = painter.layout_no_wrap(system::show(mm, panel.system), font.clone(), p.ink);
        let at = egui::Rect::from_center_size(mid + out, galley.size());
        painter.rect_filled(
            at.expand(3.0),
            CornerRadius::same(theme::radius::SMALL),
            p.panel,
        );
        painter.galley(at.min, galley, p.ink);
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
