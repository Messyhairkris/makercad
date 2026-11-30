//! MakerCAD's visual language (doc 19, "drawn, not rendered"): five colour roles and no sixth
//! (S3.3), three ladders for lines, corners and type (S3.6 to S3.8), and one shadow (S3.9).
//!
//! The roles: `env` is the stage behind the model, `surface` the paper of every bar and panel,
//! `ink` every line and every word, `material` the model's own colour (set per material, with the
//! meshes), `accent` selection and the **one** next action, `alert` a warning, always with a
//! symbol and a word. `tools/style_lint.py` keeps the ladders and keeps colours in this file.

use egui::{Color32, CornerRadius, FontId, Shadow, Stroke, TextStyle, Theme, Visuals};

/// A look the person can pick in Settings. Every look paints the same five roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    /// Warm paper on a pale blue-green stage: the style guide's own colours, and the default.
    Daydream,
    /// A cooler, paler paper.
    Pastel,
    /// Dark, for evenings in the shop.
    NightWorkshop,
}

impl Look {
    /// Every look, in the order Settings lists them.
    pub const ALL: [Look; 3] = [Look::Daydream, Look::Pastel, Look::NightWorkshop];

    /// The name a person sees.
    pub fn name(self) -> &'static str {
        match self {
            Look::Daydream => "Drawing board",
            Look::Pastel => "Pale paper",
            Look::NightWorkshop => "Night Workshop",
        }
    }

    /// The key stored in the settings file. Never change one: old settings files keep it (C3).
    pub fn key(self) -> &'static str {
        match self {
            Look::Daydream => "daydream",
            Look::Pastel => "pastel",
            Look::NightWorkshop => "night-workshop",
        }
    }

    /// The look stored under `key`, if it is one.
    pub fn from_key(key: &str) -> Option<Look> {
        Look::ALL.into_iter().find(|l| l.key() == key)
    }

    /// The colours of this look.
    pub fn palette(self) -> Palette {
        match self {
            Look::Daydream => Palette {
                bg_top: hex(0xDFE6E4),
                bg_bottom: hex(0xDFE6E4),
                bg2: hex(0xF4F2EC),
                panel: hex(0xF8F6F1),
                ink: INK,
                // The guide's #6b7075, a shade darker so it clears 4.5:1 on a chip too.
                muted: hex(0x62676C),
                line: hex(0xC9C7C1),
                shadow: hex(0xC3CCD2),
                chip: hex(0xEAE7DF),
                grid: hex(0x9FB3BA),
                dark: false,
            },
            Look::Pastel => Palette {
                bg_top: hex(0xE4E8EE),
                bg_bottom: hex(0xE4E8EE),
                bg2: hex(0xF5F4F7),
                panel: hex(0xFAF9FB),
                ink: hex(0x2C2A36),
                muted: hex(0x66627A),
                line: hex(0xD2CFDA),
                shadow: hex(0xCCD1DD),
                chip: hex(0xECEAF1),
                grid: hex(0xA7B0C4),
                dark: false,
            },
            Look::NightWorkshop => Palette {
                bg_top: hex(0x1E2225),
                bg_bottom: hex(0x1E2225),
                bg2: hex(0x2A2D30),
                panel: hex(0x303336),
                ink: hex(0xECE8DF),
                muted: hex(0xB3AFA6),
                line: hex(0x46494C),
                shadow: hex(0x141618),
                chip: hex(0x3A3D40),
                grid: hex(0x4E5A60),
                dark: true,
            },
        }
    }
}

/// The colours one look paints with: `env` (the stage), `surface` (bars, panels, cards, chips),
/// and `ink` (text, lines). Accent and alert are the same in every look.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// `env`: the stage at the top of the view. The stage is flat paper-blue, not a sky.
    pub bg_top: Color32,
    /// `env`: the stage at the bottom of the view.
    pub bg_bottom: Color32,
    /// `surface`: the paper of the bars and side panels.
    pub bg2: Color32,
    /// `surface`: cards, windows and the task panel, a step lighter than the bars.
    pub panel: Color32,
    /// `ink`: text and every line.
    pub ink: Color32,
    /// `ink`, muted: secondary text.
    pub muted: Color32,
    /// `ink` thinned on paper: 1 px dividers and borders.
    pub line: Color32,
    /// The one shadow (S3.9), graphite-blue, never black (S3.2).
    pub shadow: Color32,
    /// `surface`, a step darker: chips and the selected state.
    pub chip: Color32,
    /// The graph paper's lines on the stage (S3.12): faint blue-grey.
    pub grid: Color32,
    /// Whether this is a dark look.
    pub dark: bool,
}

/// `accent`: selection and the one next action (S3.4). Warm ochre; never two on a screen.
pub const ACCENT: Color32 = hex(0xB5763C);
/// `alert`: warning, danger, refusal (S3.5). Brick red, and never alone: always a symbol and a
/// word beside it, because the references use warm red for ordinary notes.
pub const ALERT: Color32 = hex(0x8F2F1F);
/// `ink` with a blue bias: Sancho's outline and text on paper or accent, the same in every look.
pub const INK: Color32 = hex(0x26292B);
/// Sancho's outline (the same ink in every look).
pub const SANCHO_INK: Color32 = INK;
/// `surface`: paper, for Sancho's speech and text on ink.
pub const PAPER: Color32 = hex(0xF4F2EC);
/// `material`: timber, Sancho's own colour.
pub const WOOD: Color32 = hex(0xD9BE9A);

/// The type ladder (S3.8): four sizes, two weights.
pub mod size {
    /// Labels and secondary text; the only size for a letter-spaced section label.
    pub const LABEL: f32 = 11.0;
    /// Body text.
    pub const BODY: f32 = 13.0;
    /// A panel heading.
    pub const PANEL: f32 = 16.0;
    /// A screen heading.
    pub const SCREEN: f32 = 22.0;
}

/// The radius ladder (S3.7).
pub mod radius {
    /// Chips and small controls.
    pub const SMALL: u8 = 4;
    /// Panels and buttons.
    pub const PANEL: u8 = 10;
    /// The one card shape.
    pub const CARD: u8 = 16;
}

/// The line ladder (S3.6): the weight carries the meaning, as in a drafting sheet.
pub mod line {
    /// A hidden edge, a construction line, a dimension or a divider.
    pub const HAIR: f32 = 1.0;
    /// A visible edge.
    pub const EDGE: f32 = 1.5;
    /// Structure: a silhouette, a selected edge, a cut boundary.
    pub const STRUCTURE: f32 = 3.0;
}

/// The one shadow (S3.9), for the task panel and the notice only.
pub fn shadow(p: &Palette) -> Shadow {
    Shadow {
        offset: [0, 2],
        blur: 8,
        spread: 0,
        color: p.shadow,
    }
}

/// A colour from `0xRRGGBB`.
pub const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// A material's own colour, for its swatch (doc 20): data about the stuff, not one of the
/// interface's roles, so it is the same in every look.
pub const fn material_swatch(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Sets egui's colours, corners and text sizes for `look`.
pub fn apply(ctx: &egui::Context, look: Look) {
    let p = look.palette();
    let mut v = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.override_text_color = Some(p.ink);
    v.panel_fill = p.bg2;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.window_corner_radius = CornerRadius::same(10);
    v.window_shadow = shadow(&p);
    v.popup_shadow = shadow(&p);
    v.extreme_bg_color = p.panel;
    // A link is ink, underlined: no sixth colour (S3.3).
    v.hyperlink_color = p.ink;
    v.selection.bg_fill = if p.dark {
        ACCENT.gamma_multiply(0.45)
    } else {
        hex(0xEBD5BE)
    };
    v.selection.stroke = Stroke::new(1.0, p.ink);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(10);
        w.fg_stroke = Stroke::new(1.5, p.ink);
        w.expansion = 0.0;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    v.widgets.noninteractive.bg_fill = p.panel;
    v.widgets.inactive.bg_fill = p.panel;
    v.widgets.inactive.weak_bg_fill = p.panel;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.line);
    // Hover darkens the paper and the edge; only selection and the next action are accented.
    v.widgets.hovered.bg_fill = p.chip;
    v.widgets.hovered.weak_bg_fill = p.chip;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.muted);
    v.widgets.active.bg_fill = p.chip;
    v.widgets.active.weak_bg_fill = p.chip;
    v.widgets.active.bg_stroke = Stroke::new(1.5, p.ink);
    v.widgets.open.bg_fill = p.chip;
    v.widgets.open.weak_bg_fill = p.chip;
    ctx.set_theme(if p.dark { Theme::Dark } else { Theme::Light });
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.text_styles
            .insert(TextStyle::Heading, FontId::proportional(22.0));
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(13.0));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(13.0));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(11.0));
        s.text_styles
            .insert(TextStyle::Monospace, FontId::monospace(13.0));
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.interact_size.y = 32.0;
        s.animation_time = 0.1;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_round_trips_through_its_key() {
        for look in Look::ALL {
            assert_eq!(Look::from_key(look.key()), Some(look));
        }
        assert_eq!(Look::from_key("sepia"), None);
    }

    #[test]
    fn hex_reads_rgb() {
        assert_eq!(hex(0xB5763C), Color32::from_rgb(0xB5, 0x76, 0x3C));
    }

    /// WCAG relative luminance of an sRGB colour.
    fn luminance(c: Color32) -> f64 {
        let f = |x: u8| {
            let x = f64::from(x) / 255.0;
            if x <= 0.039_28 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn text_is_readable_on_every_surface() {
        // Kimi's review of the Quest: "text is tiny and low-contrast". Body ink must clear
        // WCAG AA (4.5:1) on every paper, and muted text must too.
        for look in Look::ALL {
            let p = look.palette();
            for paper in [p.bg2, p.panel, p.chip] {
                assert!(contrast(p.ink, paper) >= 7.0, "{}: ink", look.name());
                assert!(contrast(p.muted, paper) >= 4.5, "{}: muted", look.name());
            }
        }
        // The one filled button: strong ink on the guide's ochre measures 3.9:1, which clears
        // WCAG's 3:1 for large or bold UI text but not 4.5:1 for small text (an open question
        // for the PM: a lighter ochre, #c98a4e, measures 5.0:1).
        assert!(contrast(INK, ACCENT) >= 3.0);
    }

    #[test]
    fn the_stage_is_flat_and_not_the_paper() {
        for look in Look::ALL {
            let p = look.palette();
            assert_eq!(p.bg_top, p.bg_bottom, "{}: no sky gradient", look.name());
            assert_ne!(
                p.bg_top,
                p.bg2,
                "{}: the stage reads apart from the chrome",
                look.name()
            );
        }
    }
}
