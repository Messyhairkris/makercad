//! The first modelling tools, as task panels (doc 19: S2.4, register P3), each the real command a
//! step of the strip names (S10.5: the journey *is* the first use of each tool).
//!
//! * **Draw the outline**: a rectangle on the bench top, centred on the origin, from a width and a
//!   depth. It runs SolidCraft's own `sketch.create`, `sketch.rectangle.two_point` and
//!   `sketch.finish`, as one undo step (S10.13).
//! * **Make it solid**: pulls the outline up by a height (`solid.extrude`), one undo step.
//!
//! Every size is typed any way the maker likes and kept in the project's measuring system (D34,
//! `quantity.rs`). Every field starts with an answer, so Enter, Enter goes straight through
//! (S10.4): Enter in a box keeps it, Enter outside one runs the panel. Escape closes it.

use egui::{vec2, Align, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Ui};
use mk_units::system::{self, System};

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
}

impl Tool {
    /// The panel's heading, the same words as the step that opens it.
    pub fn heading(self) -> &'static str {
        match self {
            Tool::Outline => "Draw the outline",
            Tool::Solid => "Make it solid",
        }
    }

    /// What the panel's button says: the verb, so the button names what will happen (S7.3).
    pub fn verb(self) -> &'static str {
        match self {
            Tool::Outline => "Draw it",
            Tool::Solid => "Make it solid",
        }
    }
}

/// What the task panel asks the shell to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// Draw a rectangle this wide and deep (mm), centred on the origin of the bench top.
    Outline { width_mm: f64, depth_mm: f64 },
    /// Pull the outline up by this much (mm).
    Solid { height_mm: f64 },
    /// Close the panel; nothing changes.
    Cancel,
}

/// An open task panel: which tool, and the sizes as typed.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskPanel {
    /// The tool.
    pub tool: Tool,
    /// The project's measuring system: sizes are shown and kept in it.
    pub system: System,
    /// Width (the outline) as typed.
    pub width: String,
    /// Depth (the outline) as typed.
    pub depth: String,
    /// Height (make it solid) as typed.
    pub height: String,
    /// Why the last attempt was refused, if it was (S7.5: what, why, what to do).
    pub refused: Option<String>,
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
    /// A panel for `tool`, filled with the defaults, in `system`.
    pub fn new(tool: Tool, system: System) -> Self {
        let (w, d, h) = defaults(system);
        Self {
            tool,
            system,
            width: system::show(w, system),
            depth: system::show(d, system),
            height: system::show(h, system),
            refused: None,
        }
    }

    /// The sizes read back, in millimetres, or why not. Each must read, and lie between nothing
    /// and [`MAX_MM`].
    pub fn outcome(&self) -> Result<Outcome, String> {
        let size = |label: &str, text: &str| -> Result<f64, String> {
            let r = system::read(text, self.system).map_err(|_| {
                format!(
                    "The {label} \"{}\" doesn't read as a length. Type it like {}.",
                    text.trim(),
                    self.system.examples()
                )
            })?;
            if r.kept_mm <= 0.0 {
                return Err(format!(
                    "The {label} is zero. A part needs some {label} to be made."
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
        match self.tool {
            Tool::Outline => Ok(Outcome::Outline {
                width_mm: size("width", &self.width)?,
                depth_mm: size("depth", &self.depth)?,
            }),
            Tool::Solid => Ok(Outcome::Solid {
                height_mm: size("height", &self.height)?,
            }),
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
        let lead = match self.tool {
            Tool::Outline => {
                "A rectangle on the bench top, centred where the axes meet. Type the sizes any \
                 way you like; Enter keeps each one."
            }
            Tool::Solid => {
                "Pull the outline up to make a part as thick as this. A board's thickness is a \
                 good start."
            }
        };
        ui.add(egui::Label::new(RichText::new(lead).size(11.0).color(p.muted)).wrap());
        ui.add_space(8.0);
        let system = self.system;
        let row = |ui: &mut Ui, label: &str, text: &mut String| {
            ui.label(RichText::new(label).size(11.0).strong().color(p.ink));
            let response = ui.add(
                egui::TextEdit::singleline(text)
                    .desired_width(ui.available_width())
                    .font(egui::FontId::proportional(13.0)),
            );
            quantity::confirm_on_leave(&response, text, system);
            quantity::say(ui, p, text, system);
        };
        match self.tool {
            Tool::Outline => {
                row(ui, "Width (left to right)", &mut self.width);
                row(ui, "Depth (front to back)", &mut self.depth);
            }
            Tool::Solid => row(ui, "Height", &mut self.height),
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
        let mut run = enter;
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            if ui.add(accent_button(self.tool.verb())).clicked() {
                run = true;
            }
            if ui
                .add(plain_button(p, "Cancel"))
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

    #[test]
    fn a_new_panel_offers_a_board_in_the_projects_units() {
        let m = TaskPanel::new(Tool::Outline, System::Metric);
        assert_eq!(
            (m.width.as_str(), m.depth.as_str(), m.height.as_str()),
            ("300 mm", "200 mm", "18 mm")
        );
        let i = TaskPanel::new(Tool::Solid, System::Imperial);
        assert_eq!(i.width, system::show(304.8, System::Imperial));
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
                width_mm: 300.0,
                depth_mm: 200.0
            })
        );
    }

    #[test]
    fn sizes_typed_any_way_are_read_in_millimetres() {
        let mut m = TaskPanel::new(Tool::Outline, System::Metric);
        m.width = "1 ft".into();
        m.depth = "15 cm".into();
        assert_eq!(
            m.outcome(),
            Ok(Outcome::Outline {
                width_mm: 304.8,
                depth_mm: 150.0
            })
        );
        let mut i = TaskPanel::new(Tool::Solid, System::Imperial);
        i.height = "18 mm".into();
        // Kept at the document's precision, 1/64 in.
        let Ok(Outcome::Solid { height_mm }) = i.outcome() else {
            panic!("reads")
        };
        assert!((height_mm - 18.0).abs() < 0.4, "{height_mm}");
    }

    #[test]
    fn a_size_that_does_not_read_or_is_out_of_range_is_refused_with_its_reason() {
        let mut m = TaskPanel::new(Tool::Outline, System::Metric);
        m.width = "wide".into();
        let why = m.outcome().unwrap_err();
        assert!(
            why.starts_with("The width \"wide\" doesn't read as a length."),
            "{why}"
        );
        m.width = "0".into();
        assert!(m.outcome().unwrap_err().contains("zero"));
        m.width = "11 m".into();
        assert!(m.outcome().unwrap_err().contains("more than the 10 m"));
        let mut s = TaskPanel::new(Tool::Solid, System::Metric);
        s.height = "-3".into();
        assert!(s.outcome().is_err());
    }

    #[test]
    fn the_panels_speak_in_the_steps_words() {
        assert_eq!(Tool::Outline.heading(), crate::journey::OUTLINE_VERB);
        assert_eq!(Tool::Solid.heading(), crate::journey::SOLID_VERB);
    }
}
