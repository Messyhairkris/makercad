//! The workspace's shell around a design (doc 11 §11.4; doc 19, the style guide): the
//! application bar along the top, the environment tabs under it, the **Project rail** down the
//! left and the **step strip** along the bottom (both Guided only, S4.4), the view bar and the
//! title block over the canvas, the status bar, and command search over all of it (Ctrl+K).
//!
//! Each piece draws itself and returns the [`Act`] the person asked for; `lib.rs` carries it
//! out, so a click, a search result and a shortcut all go the same way. Icons come from the
//! Crew's set (doc 18); one that has not landed yet is drawn as a painted stand-in.

use egui::{
    pos2, vec2, Align, Align2, Color32, Context, CornerRadius, FontId, Frame, Id, Key, Layout,
    Margin, Modifiers, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextureHandle,
    Ui,
};
use solidcraft_viewport::StandardView;

use crate::commands::{self, Act, Command, Later, Units};
use crate::design::Under;
use crate::environments::{Env, MORE};
use crate::icons::Icons;
use crate::journey::{Stage, State, Step};
use crate::theme::{self, Look, Palette, ACCENT, SANCHO_INK};
use crate::tools::Tool;

/// The project bar's height.
pub const BAR_H: f32 = 52.0;
/// The environment tabs' height.
pub const TABS_H: f32 = 40.0;
/// The Project rail's width.
pub const RAIL_W: f32 = 188.0;
/// The step strip's height, open: a label, the step, and its why line.
pub const STRIP_H: f32 = 76.0;
/// The folded step strip's height (S10.10: one line).
pub const STRIP_FOLDED_H: f32 = 30.0;
/// The ribbon's height: a row of tools over their groups' names.
pub const RIBBON_H: f32 = 56.0;
/// The timeline's height: one row of steps.
pub const TIMELINE_H: f32 = 34.0;

/// The Design tab's ribbon (S2.1): the tools that exist, in the groups Fusion gives them, each
/// group named in a maker's word.
pub const DESIGN_RIBBON: &[(&str, &[Tool])] = &[
    ("Sketch", &[Tool::Outline, Tool::Circle, Tool::Shape]),
    ("Create", &[Tool::Solid, Tool::Hole]),
    ("Modify", &[Tool::Round, Tool::Bevel, Tool::Sizes]),
    ("Join", &crate::tools::JOINTS),
    ("Choose", &[Tool::Material, Tool::Space]),
];

/// The group whose menu sorts its tools by My workshop's ([`crate::tools::joint_menu`]).
const JOIN_GROUP: &str = "Join";

/// What the ribbon shows about the design.
pub struct RibbonModel<'a> {
    /// The tool whose panel is open: shown pressed.
    pub open: Option<Tool>,
    /// Whether there is a part (a hole, a round-over and a material need one).
    pub has_part: bool,
    /// The joint menu, worked out only when the Join group's menu is open (it reads My
    /// workshop): [`crate::tools::joint_menu`].
    pub joints: &'a dyn Fn() -> Vec<(Tool, Option<String>)>,
    /// A group whose menu to open now, by its name in any case (`--menu join`, for screenshots).
    pub open_menu: Option<String>,
}

/// Whether `tool` works on a part, so is dimmed while there is none.
fn needs_part(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Hole
            | Tool::Round
            | Tool::Bevel
            | Tool::LetIn
            | Tool::Dowels
            | Tool::Screws
            | Tool::Pockets
            | Tool::Cams
            | Tool::Material
    )
}

/// What a dimmed tool says on hover.
fn needs_part_tip(name: &str, key: &str) -> String {
    format!("{name}{key}: it needs a part; draw the outline and make it solid first")
}

/// What the shell's pieces draw with: the look's colours and the icons.
pub struct Kit<'a> {
    /// The look's colours.
    pub p: Palette,
    look: Look,
    icons: &'a mut Icons,
}

impl<'a> Kit<'a> {
    /// A kit for `look`.
    pub fn new(look: Look, icons: &'a mut Icons) -> Self {
        Self {
            p: look.palette(),
            look,
            icons,
        }
    }

    fn texture(&mut self, ctx: &Context, id: &str, points: f32) -> Option<TextureHandle> {
        let px = (points * ctx.pixels_per_point()).round().clamp(1.0, 512.0) as u32;
        self.icons.get(ctx, id, self.look, px)
    }

    /// Paints icon `id` to fill `rect`; faded when `dim`. An icon that has not landed is drawn as
    /// a rounded square with the first letter of `label`.
    pub fn paint(&mut self, ui: &Ui, id: &str, rect: Rect, label: &str, dim: bool) {
        let tint = if dim {
            Color32::from_white_alpha(90)
        } else {
            Color32::WHITE
        };
        if let Some(texture) = self.texture(ui.ctx(), id, rect.height()) {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(texture.id(), rect, uv, tint);
            return;
        }
        let ink = if dim {
            self.p.muted.gamma_multiply(0.6)
        } else {
            self.p.ink
        };
        let r = rect.shrink(rect.width() * 0.1);
        ui.painter().rect(
            r,
            CornerRadius::same((r.width() * 0.25) as u8),
            self.p.panel,
            Stroke::new((r.width() / 14.0).max(1.0), ink),
            StrokeKind::Inside,
        );
        let letter: String = label.chars().take(1).collect();
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            letter,
            FontId::proportional(r.height() * 0.6),
            ink,
        );
    }
}

/// A square icon button with a hint; `selected` shows it as on.
#[allow(clippy::too_many_arguments)]
fn icon_button(
    ui: &mut Ui,
    kit: &mut Kit<'_>,
    id: &str,
    label: &str,
    hint: &str,
    enabled: bool,
    selected: bool,
    size: f32,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), sense);
    let hovered = enabled && response.hovered();
    if selected || hovered {
        ui.painter().rect(
            rect,
            CornerRadius::same(10),
            kit.p.chip,
            Stroke::new(1.0, if hovered { kit.p.muted } else { kit.p.line }),
            StrokeKind::Inside,
        );
    }
    kit.paint(ui, id, rect.shrink(size * 0.15), label, !enabled);
    response.on_hover_text(hint)
}

/// A small filled triangle pointing down (the default font has no ▾).
fn paint_caret(ui: &Ui, at: egui::Pos2, colour: Color32) {
    ui.painter().add(Shape::convex_polygon(
        vec![
            at + vec2(-5.0, -3.0),
            at + vec2(5.0, -3.0),
            at + vec2(0.0, 3.0),
        ],
        colour,
        Stroke::NONE,
    ));
}

/// What the project bar shows.
pub struct BarModel<'a> {
    /// The project's name.
    pub name: &'a str,
    /// What it is (for an example), shown in the intent pill.
    pub about: Option<&'a str>,
    /// What Undo would take back, if anything.
    pub undo: Option<&'a str>,
    /// What Redo would put back, if anything.
    pub redo: Option<&'a str>,
    /// Sancho: shown or not, and his label ("Sancho 1.68 m"); `None` when there is no figure.
    pub sancho: Option<(bool, String)>,
    /// SolidCraft's examples (name, one line), for the name's menu.
    pub examples: &'a [(&'static str, &'static str)],
    /// Guided (the rail and the step strip) or Direct.
    pub guided: bool,
}

/// The application bar (doc 19 S2.1): home, the project's name and its menu, command search, undo
/// and redo, the mode switch right of them (S4.3), Sancho, help and settings. What the project is
/// for lives in the title block, its one home (S10.9), not here.
pub fn project_bar(ui: &mut Ui, kit: &mut Kit<'_>, m: &BarModel<'_>) -> Option<Act> {
    let mut act = None;
    ui.horizontal_centered(|ui| {
        if icon_button(
            ui,
            kit,
            "app.home",
            "Home",
            "Home: the opening screen",
            true,
            false,
            40.0,
        )
        .clicked()
        {
            act = Some(Act::Home);
        }
        ui.add_space(4.0);
        let menu = ui.menu_button(
            RichText::new(format!("{}     ", m.name))
                .size(16.0)
                .strong()
                .color(kit.p.ink),
            |ui| {
                ui.label(
                    RichText::new("Open an example")
                        .size(13.0)
                        .color(kit.p.muted),
                );
                for (i, (name, about)) in m.examples.iter().enumerate() {
                    if ui.button(*name).on_hover_text(*about).clicked() {
                        act = Some(Act::OpenExample(i));
                        ui.close();
                    }
                }
                ui.separator();
                if ui.button("Go to the opening screen").clicked() {
                    act = Some(Act::Home);
                    ui.close();
                }
            },
        );
        let r = menu.response.rect;
        paint_caret(ui, pos2(r.right() - 16.0, r.center().y), kit.p.muted);

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(
                ui,
                kit,
                "app.settings",
                "Settings",
                "Settings",
                true,
                false,
                40.0,
            )
            .clicked()
            {
                act = Some(Act::Settings);
            }
            if icon_button(
                ui,
                kit,
                "app.help",
                "Help",
                "About MakerCAD",
                true,
                false,
                40.0,
            )
            .clicked()
            {
                act = Some(Act::About);
            }
            if let Some((shown, label)) = &m.sancho {
                let hint = if *shown {
                    format!("{label}, standing beside the design. Click to hide him")
                } else {
                    format!("Show {label} beside the design, at true size")
                };
                if icon_button(ui, kit, "app.sancho", "Sancho", &hint, true, *shown, 40.0).clicked()
                {
                    act = Some(Act::Sancho);
                }
            }
            ui.add_space(8.0);
            if let Some(guided) = mode_switch(ui, kit, m.guided) {
                act = Some(Act::SetGuided(guided));
            }
            ui.add_space(8.0);
            let redo_hint = m.redo.map_or("Nothing to redo".to_string(), |l| {
                format!("Redo: {l} (Ctrl+Y)")
            });
            if icon_button(
                ui,
                kit,
                "app.redo",
                "Redo",
                &redo_hint,
                m.redo.is_some(),
                false,
                36.0,
            )
            .clicked()
            {
                act = Some(Act::Redo);
            }
            let undo_hint = m.undo.map_or("Nothing to undo".to_string(), |l| {
                format!("Undo: {l} (Ctrl+Z)")
            });
            if icon_button(
                ui,
                kit,
                "app.undo",
                "Undo",
                &undo_hint,
                m.undo.is_some(),
                false,
                36.0,
            )
            .clicked()
            {
                act = Some(Act::Undo);
            }
            ui.add_space(8.0);
            if search_box(ui, kit).clicked() {
                act = Some(Act::Search);
            }
        });
    });
    act
}

/// The mode switch (doc 19 S4.3): one control, always here, the current mode in a word. It never
/// asks or warns (S4.6). Returns the mode chosen this frame, if any.
fn mode_switch(ui: &mut Ui, kit: &mut Kit<'_>, guided: bool) -> Option<bool> {
    let mut chosen = None;
    // Right to left: Direct is drawn first so Guided reads first.
    let segments = [
        (
            false,
            "Direct",
            "Direct: the steps and the stages are folded away; every command is still in search \
             (Ctrl+K). Click to switch. Nothing is lost.",
        ),
        (
            true,
            "Guided",
            "Guided: the stages down the left and one next step along the bottom. Click to \
             switch. Nothing is lost.",
        ),
    ];
    let font = FontId::proportional(11.0);
    // The two halves touch: one control, not two buttons.
    let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 0.0);
    for (value, label, hint) in segments {
        let on = guided == value;
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            font.clone(),
            if on { kit.p.ink } else { kit.p.muted },
        );
        let (rect, response) =
            ui.allocate_exact_size(vec2(galley.size().x + 20.0, 26.0), Sense::click());
        let corners = if value {
            CornerRadius {
                nw: 4,
                sw: 4,
                ne: 0,
                se: 0,
            }
        } else {
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: 4,
                se: 4,
            }
        };
        ui.painter().rect(
            rect,
            corners,
            if on { kit.p.chip } else { kit.p.panel },
            Stroke::new(1.0, if on { kit.p.ink } else { kit.p.line }),
            StrokeKind::Inside,
        );
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, kit.p.ink);
        if response.on_hover_text(hint).clicked() && !on {
            chosen = Some(value);
        }
    }
    ui.spacing_mut().item_spacing.x = gap;
    chosen
}

/// The search box in the project bar; a click opens command search.
fn search_box(ui: &mut Ui, kit: &mut Kit<'_>) -> Response {
    let w = 300.0_f32.min((ui.available_width() - 40.0).max(160.0));
    let (rect, response) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    let stroke = if response.hovered() {
        kit.p.muted
    } else {
        kit.p.line
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        kit.p.panel,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    kit.paint(
        ui,
        "app.search",
        Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(22.0, 22.0)),
        "Search",
        false,
    );
    ui.painter().text(
        pos2(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        "Search or say what to do\u{2026}",
        FontId::proportional(13.0),
        kit.p.muted,
    );
    if rect.width() > 230.0 {
        let chip =
            Rect::from_center_size(pos2(rect.right() - 32.0, rect.center().y), vec2(46.0, 22.0));
        ui.painter()
            .rect_filled(chip, CornerRadius::same(4), kit.p.chip);
        ui.painter().text(
            chip.center(),
            Align2::CENTER_CENTER,
            "Ctrl K",
            FontId::proportional(11.0),
            kit.p.muted,
        );
    }
    response.on_hover_text("Command search: type what you want to do, in your own words (Ctrl+K)")
}

/// The ribbon under the tabs (S2.1): the tab's tools in named groups. Each is its command's icon,
/// the same command search lists, with its name and its key on hover, so a click, a search and
/// a key all run it (S6.1). The tool whose panel is open is shown pressed (a chip behind it:
/// S3.10, never a colour); one that needs a part while there is none is dimmed, and says why.
/// Each group's name opens its menu ([`group_menu`]).
pub fn ribbon(
    ui: &mut Ui,
    kit: &mut Kit<'_>,
    commands: &[Command],
    m: &RibbonModel<'_>,
) -> Option<Act> {
    let mut act = None;
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        for (i, (group, tools)) in DESIGN_RIBBON.iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            ui.vertical(|ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for tool in tools.iter() {
                        let wanted = Act::OpenTool(*tool);
                        let Some(c) = commands.iter().find(|c| c.act == wanted) else {
                            continue;
                        };
                        let dim = !m.has_part && needs_part(*tool);
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(36.0, 30.0), Sense::click());
                        if m.open == Some(*tool) || response.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(theme::radius::SMALL),
                                kit.p.chip,
                            );
                        }
                        let icon = Rect::from_center_size(rect.center(), vec2(24.0, 24.0));
                        kit.paint(ui, c.icon, icon, c.name, dim);
                        let key = if c.key.is_empty() {
                            String::new()
                        } else {
                            format!(" ({})", c.key)
                        };
                        let tip = if dim {
                            needs_part_tip(c.name, &key)
                        } else {
                            format!("{}{key}", c.name)
                        };
                        if response.on_hover_text(tip).clicked() {
                            act = Some(c.act);
                        }
                    }
                });
                if let Some(a) = group_menu(ui, kit, commands, m, group, tools) {
                    act = Some(a);
                }
            });
        }
    });
    act
}

/// A ribbon group's name, which opens the group's menu, as Fusion's do: each of its tools with
/// its icon, its name and its key, so a tool can be found by name and not only by its icon. The
/// Join group's lists the joints My workshop's tools make first, each saying with which, and
/// the rest after, each saying what it still needs (doc 21 §21.2, doc 06 §6.2).
fn group_menu(
    ui: &mut Ui,
    kit: &mut Kit<'_>,
    commands: &[Command],
    m: &RibbonModel<'_>,
    group: &str,
    tools: &[Tool],
) -> Option<Act> {
    let mut act = None;
    ui.spacing_mut().interact_size.y = 14.0;
    ui.spacing_mut().button_padding = vec2(0.0, 0.0);
    let title = RichText::new(format!("{}    ", group.to_uppercase()))
        .size(11.0)
        .color(kit.p.muted);
    let (response, _) = egui::containers::menu::MenuButton::from_button(
        egui::Button::new(title).frame(false),
    )
    .ui(ui, |ui| {
        let rows: Vec<(Tool, Option<String>)> = if group == JOIN_GROUP {
            (m.joints)()
        } else {
            tools.iter().map(|&t| (t, None)).collect()
        };
        let said = rows.iter().any(|(_, say)| say.is_some());
        if said {
            ui.label(
                RichText::new("The joints your tools make come first")
                    .size(11.0)
                    .color(kit.p.muted),
            );
        }
        let width = if said { 430.0 } else { 260.0 };
        for (tool, say) in rows {
            let Some(c) = commands.iter().find(|c| c.act == Act::OpenTool(tool)) else {
                continue;
            };
            let dim = !m.has_part && needs_part(tool);
            let height = if say.is_some() { 44.0 } else { 34.0 };
            let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::same(theme::radius::SMALL),
                    kit.p.chip,
                );
            }
            let line = rect.top() + 17.0;
            kit.paint(
                ui,
                c.icon,
                Rect::from_center_size(pos2(rect.left() + 18.0, line), vec2(22.0, 22.0)),
                c.name,
                dim,
            );
            ui.painter().text(
                pos2(rect.left() + 38.0, line),
                Align2::LEFT_CENTER,
                c.name,
                FontId::proportional(13.0),
                if dim { kit.p.muted } else { kit.p.ink },
            );
            if !c.key.is_empty() {
                ui.painter().text(
                    pos2(rect.right() - 8.0, line),
                    Align2::RIGHT_CENTER,
                    c.key,
                    FontId::proportional(11.0),
                    kit.p.muted,
                );
            }
            if let Some(say) = &say {
                ui.painter().text(
                    pos2(rect.left() + 38.0, line + 16.0),
                    Align2::LEFT_CENTER,
                    say,
                    FontId::proportional(11.0),
                    kit.p.muted,
                );
            }
            let tip = if dim {
                needs_part_tip(c.name, "")
            } else {
                c.name.to_string()
            };
            if response.on_hover_text(tip).clicked() {
                act = Some(c.act);
                ui.close();
            }
        }
    });
    if m.open_menu
        .as_deref()
        .is_some_and(|g| g.eq_ignore_ascii_case(group))
    {
        egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&response));
    }
    let r = response.rect;
    paint_caret(ui, pos2(r.right() - 6.0, r.center().y), kit.p.muted);
    act
}

/// The browser's width.
pub const BROWSER_W: f32 = 230.0;

/// What the browser shows (S2.1): the project's tree, in a maker's words.
pub struct BrowserModel<'a> {
    /// What it is called, and what it is for.
    pub name: &'a str,
    pub about: Option<&'a str>,
    /// Where it goes, in words, when a space was said.
    pub space: Option<String>,
    /// Its parts.
    pub bodies: &'a [crate::design::BodyRow],
    /// Its drawings, by name.
    pub drawings: &'a [String],
    /// Its named sizes: name, value as shown, note.
    pub sizes: &'a [(String, String, String)],
}

/// The browser on the left (S2.1): what it is for, where it goes, its parts (each shown or hidden
/// with a click, and what it is made of), its drawings and its named sizes (a click changes
/// them). It holds facts only; the work happens in the panels it opens.
pub fn browser(ui: &mut Ui, kit: &mut Kit<'_>, m: &BrowserModel<'_>) -> Option<Act> {
    let mut act = None;
    let p = kit.p;
    let text = |s: &str| RichText::new(s).size(13.0).color(p.ink);
    let quiet = |s: &str| RichText::new(s).size(11.0).color(p.muted);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(quiet("BROWSER"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button("Hide")
                        .on_hover_text("Hide the browser")
                        .clicked()
                    {
                        act = Some(Act::Browser);
                    }
                });
            });
            let header = |title: &str| {
                egui::CollapsingHeader::new(RichText::new(title).size(13.0).strong().color(p.ink))
                    .default_open(true)
            };
            header("What it is for").show(ui, |ui| {
                ui.label(text(m.name));
                if let Some(about) = m.about {
                    ui.label(quiet(about));
                }
            });
            header("Where it goes").show(ui, |ui| {
                let said = m.space.as_deref().unwrap_or("No fixed space said.");
                if ui
                    .add(egui::Label::new(text(said)).sense(Sense::click()))
                    .clicked()
                {
                    act = Some(Act::OpenTool(Tool::Space));
                }
            });
            header("Parts").show(ui, |ui| {
                if m.bodies.is_empty() {
                    ui.label(quiet("None yet: draw the outline and make it solid."));
                }
                for (i, b) in m.bodies.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let word = if b.shown { "Hide" } else { "Show" };
                        if ui.small_button(word).clicked() {
                            act = Some(Act::ShowBody(i, !b.shown));
                        }
                        let name = if b.shown {
                            text(&b.name)
                        } else {
                            quiet(&b.name)
                        };
                        ui.label(name);
                        if let Some(material) = &b.material {
                            ui.label(quiet(material));
                        }
                    });
                }
            });
            header("Drawings").show(ui, |ui| {
                if m.drawings.is_empty() {
                    ui.label(quiet("None yet."));
                }
                for name in m.drawings {
                    ui.label(text(name));
                }
            });
            header("Sizes").show(ui, |ui| {
                if m.sizes.is_empty() {
                    ui.label(quiet("None yet."));
                }
                for (name, value, note) in m.sizes {
                    let row = ui.horizontal(|ui| {
                        ui.label(text(name));
                        ui.label(quiet(value));
                    });
                    let hint = if note.is_empty() {
                        name.as_str()
                    } else {
                        note.as_str()
                    };
                    if row
                        .response
                        .interact(Sense::click())
                        .on_hover_text(format!("{hint}: click to change it"))
                        .clicked()
                    {
                        act = Some(Act::OpenTool(Tool::Sizes));
                    }
                }
            });
        });
    act
}
/// What the marking menu offers on a part (S6.3): what is done to a part, then the view.
pub const ON_PART: [Act; 7] = [
    Act::OpenTool(Tool::Hole),
    Act::OpenTool(Tool::Round),
    Act::OpenTool(Tool::Sizes),
    Act::OpenTool(Tool::Material),
    Act::OpenTool(Tool::Space),
    Act::OpenTool(Tool::Outline),
    Act::FitView,
];

/// What the marking menu offers on empty space: what is drawn, then the view and Undo.
pub const ON_SPACE: [Act; 7] = [
    Act::OpenTool(Tool::Outline),
    Act::OpenTool(Tool::Circle),
    Act::OpenTool(Tool::Shape),
    Act::OpenTool(Tool::Solid),
    Act::Undo,
    Act::FitView,
    Act::LookFrom(StandardView::Top),
];

/// What the marking menu offers on what is under the pointer (S6.3): on a part's face,
/// [`ON_PART`]; on empty space, [`ON_SPACE`]; on an edge of the part, that edge rounded over or
/// bevelled, then a size, what it is made of, its sizes drawn and the view; on a corner, the edges
/// that meet there rounded over or bevelled, then a size, its sizes drawn and the view.
pub fn marking_items(under: Under) -> Vec<Act> {
    match under {
        Under::Space => ON_SPACE.to_vec(),
        Under::Face => ON_PART.to_vec(),
        Under::Edge(edge) => vec![
            Act::OnEdge(Tool::Round, edge),
            Act::OnEdge(Tool::Bevel, edge),
            Act::OpenTool(Tool::Sizes),
            Act::OpenTool(Tool::Material),
            Act::ShowSizes,
            Act::FitView,
        ],
        Under::Corner { at, .. } => vec![
            Act::OnCorner(Tool::Round, at),
            Act::OnCorner(Tool::Bevel, at),
            Act::OpenTool(Tool::Sizes),
            Act::ShowSizes,
            Act::FitView,
        ],
    }
}

/// A marking menu item's name and key: the command search lists, or, for what is done to the edge
/// or corner under the pointer, its own words (with the tool's own key: F for Round over).
pub fn marking_words(item: Act, commands: &[Command]) -> Option<(&'static str, &'static str)> {
    match item {
        Act::OnEdge(Tool::Round, _) => Some(("Round this edge", "F")),
        Act::OnEdge(Tool::Bevel, _) => Some(("Bevel this edge", "")),
        Act::OnCorner(Tool::Round, _) => Some(("Round the edges that meet here", "F")),
        Act::OnCorner(Tool::Bevel, _) => Some(("Bevel the edges that meet here", "")),
        Act::OnEdge(..) | Act::OnCorner(..) => None,
        _ => commands
            .iter()
            .find(|c| c.act == item)
            .map(|c| (c.name, c.key)),
    }
}

/// What the marking menu says it was opened on, where the target is small enough to miss: "An
/// edge, 300 mm long", "A curved edge", "A corner where 3 edges meet". Nothing on a face or on
/// empty space.
pub fn marking_heading(under: Under, system: mk_units::system::System) -> Option<String> {
    match under {
        Under::Edge(edge) if edge.is_straight() => Some(format!(
            "An edge, {} long",
            mk_units::system::show(edge.length(), system)
        )),
        Under::Edge(_) => Some("A curved edge".into()),
        Under::Corner { edges, .. } => Some(format!("A corner where {edges} edges meet")),
        Under::Space | Under::Face => None,
    }
}

/// The marking menu (S6.3): a right-click on the canvas (a right-drag turns the view) offers at
/// most eight commands, chosen by what is under the pointer ([`marking_items`]), and command
/// search last. Each is the command search lists, with its key; on an edge or a corner, the menu
/// says first what it found.
pub fn marking_menu(
    ui: &mut Ui,
    commands: &[Command],
    under: Under,
    system: mk_units::system::System,
) -> Option<Act> {
    let mut act = None;
    if let Some(heading) = marking_heading(under, system) {
        ui.label(RichText::new(heading).size(11.0).weak());
        ui.separator();
    }
    for item in marking_items(under) {
        let Some((name, key)) = marking_words(item, commands) else {
            continue;
        };
        let button = egui::Button::new(RichText::new(name).size(13.0)).shortcut_text(key);
        if ui.add(button).clicked() {
            act = Some(item);
        }
    }
    ui.separator();
    let search =
        egui::Button::new(RichText::new("Search for a command").size(13.0)).shortcut_text("S");
    if ui.add(search).clicked() {
        act = Some(Act::Search);
    }
    act
}

/// Where a roll back to keep the first `keep` of `count` steps goes: `None` is the end.
fn roll_to(keep: usize, count: usize) -> Act {
    Act::RollTo((keep < count).then_some(keep))
}

/// The timeline's marker (Fusion's history marker): a bar after the steps that are built, with a
/// grip at its head, dragged along the steps to roll back or forward.
fn timeline_marker(ui: &mut Ui, kit: &Kit<'_>) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(10.0, 26.0), Sense::drag());
    let ink = if response.hovered() || response.dragged() {
        kit.p.ink
    } else {
        kit.p.muted
    };
    let x = rect.center().x;
    ui.painter().line_segment(
        [
            egui::pos2(x, rect.top() + 3.0),
            egui::pos2(x, rect.bottom()),
        ],
        Stroke::new(theme::line::EDGE, ink),
    );
    ui.painter().rect_filled(
        Rect::from_center_size(egui::pos2(x, rect.top() + 4.0), vec2(8.0, 6.0)),
        CornerRadius::same(theme::radius::SMALL),
        ink,
    );
    response
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        .on_hover_text(
            "The marker: the steps after it are rolled back. Drag it to roll back or forward.",
        )
}

/// The timeline along the canvas's foot (S2.1): the design's steps in order, each its icon, with
/// its name and what it is on hover; a step left out is dimmed. A click opens "Change a size",
/// where every answer stays editable (S10.4).
///
/// The marker stands after the steps that are built (Fusion's history marker): dragged back along
/// the steps, it rolls the design back to how it was then, and the steps after it are dimmed;
/// dragged on, it rolls forward. A step's right-click rolls back or forward to just after it.
/// While rolled back the strip says so, with "Play to the end".
pub fn timeline(
    ui: &mut Ui,
    kit: &mut Kit<'_>,
    steps: &[crate::design::TimelineStep],
) -> Option<Act> {
    let mut act = None;
    let count = steps.len();
    let marker = steps.iter().position(|s| s.later).unwrap_or(count);
    ui.horizontal_centered(|ui| {
        ui.label(RichText::new("TIMELINE").size(11.0).color(kit.p.muted));
        ui.add_space(6.0);
        if marker < count {
            ui.label(
                RichText::new(format!("Rolled back: {marker} of {count} steps"))
                    .size(11.0)
                    .color(kit.p.ink),
            );
            if ui
                .add(egui::Button::new(RichText::new("Play to the end").size(13.0)).small())
                .clicked()
            {
                act = Some(Act::RollTo(None));
            }
            ui.add_space(6.0);
        }
        egui::ScrollArea::horizontal()
            .auto_shrink([false, true])
            .stick_to_right(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut centres = Vec::with_capacity(count);
                    let mut handle = None;
                    for (i, step) in steps.iter().enumerate() {
                        if i == marker {
                            handle = Some(timeline_marker(ui, kit));
                        } else if i > 0 {
                            // The steps joined in order, a hairline between each.
                            let (gap, _) = ui.allocate_exact_size(vec2(8.0, 26.0), Sense::hover());
                            ui.painter().line_segment(
                                [gap.left_center(), gap.right_center()],
                                Stroke::new(theme::line::HAIR, kit.p.line),
                            );
                        }
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(28.0, 26.0), Sense::click());
                        if response.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(theme::radius::SMALL),
                                kit.p.chip,
                            );
                        }
                        centres.push(rect.center().x);
                        let icon = Rect::from_center_size(rect.center(), vec2(20.0, 20.0));
                        kit.paint(ui, step.icon, icon, &step.name, step.off);
                        let off = if step.later {
                            " (rolled back)"
                        } else if step.off {
                            " (left out)"
                        } else {
                            ""
                        };
                        let tip = format!(
                            "{}: {}{off}. Click to change its sizes; right-click to roll back to it.",
                            step.name, step.what
                        );
                        let response = response.on_hover_text(tip);
                        if response.clicked() {
                            act = Some(Act::OpenTool(Tool::Sizes));
                        }
                        // Rolled back or on to just after this step.
                        response.context_menu(|ui| {
                            let words = if i < marker {
                                "Roll back to here"
                            } else {
                                "Roll forward to here"
                            };
                            if i + 1 != marker && ui.button(words).clicked() {
                                act = Some(roll_to(i + 1, count));
                            }
                            if ui.button("Change its sizes").clicked() {
                                act = Some(Act::OpenTool(Tool::Sizes));
                            }
                        });
                    }
                    if marker == count && count > 0 {
                        handle = Some(timeline_marker(ui, kit));
                    }
                    // Dragged: where it would go is drawn under the pointer, and letting go there
                    // keeps the steps to the left of it.
                    if let Some(handle) = handle {
                        let at = handle
                            .interact_pointer_pos()
                            .or_else(|| ui.ctx().pointer_latest_pos());
                        if let (true, Some(at)) = (handle.dragged(), at) {
                            let strip = ui.min_rect();
                            ui.painter().line_segment(
                                [egui::pos2(at.x, strip.top()), egui::pos2(at.x, strip.bottom())],
                                Stroke::new(theme::line::EDGE, kit.p.ink),
                            );
                        }
                        if let (true, Some(at)) = (handle.drag_stopped(), at) {
                            let keep = marker_slot(&centres, at.x);
                            if keep != marker {
                                act = Some(roll_to(keep, count));
                            }
                        }
                    }
                });
            });
    });
    act
}

/// Where the marker let go at `x` stands: after every step whose middle is left of it.
pub fn marker_slot(centres: &[f32], x: f32) -> usize {
    centres.iter().filter(|&&c| c < x).count()
}

/// The environment tabs, and the "+ environment" menu of the others.
pub fn env_tabs(ui: &mut Ui, kit: &mut Kit<'_>, active: Env) -> Option<Act> {
    let mut act = None;
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        for env in Env::TABS {
            let on = env == active;
            let font = FontId::proportional(13.0);
            let colour = if on { kit.p.ink } else { kit.p.muted };
            let galley = ui
                .painter()
                .layout_no_wrap(env.name().to_string(), font.clone(), colour);
            let size = vec2(galley.size().x + 54.0, TABS_H - 6.0);
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            let rect = rect.translate(vec2(0.0, 3.0));
            if on {
                ui.painter().rect(
                    rect,
                    CornerRadius {
                        nw: 10,
                        ne: 10,
                        sw: 0,
                        se: 0,
                    },
                    kit.p.panel,
                    Stroke::new(1.0, kit.p.line),
                    StrokeKind::Inside,
                );
                // The tab you are on is underlined in ink at structure weight (S3.6); the accent
                // is kept for the one next action (S3.4).
                let bar = Rect::from_min_max(
                    pos2(rect.left() + 12.0, rect.bottom() - 3.0),
                    pos2(rect.right() - 12.0, rect.bottom()),
                );
                ui.painter().rect_filled(bar, CornerRadius::ZERO, kit.p.ink);
            } else if response.hovered() {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(10), kit.p.chip);
            }
            kit.paint(
                ui,
                env.icon(),
                Rect::from_center_size(pos2(rect.left() + 21.0, rect.center().y), vec2(22.0, 22.0)),
                env.name(),
                false,
            );
            ui.painter().galley(
                pos2(rect.left() + 38.0, rect.center().y - galley.size().y / 2.0),
                galley,
                colour,
            );
            let hint = match env.plan() {
                None => format!("{}: works now", env.name()),
                Some(p) => format!("{} (comes in {}): {}", env.name(), p.phase, p.does),
            };
            if response.on_hover_text(hint).clicked() {
                act = Some(Act::Tab(env));
            }
        }
        ui.add_space(8.0);
        // As tall as a tab, not a full-size button.
        ui.spacing_mut().interact_size.y = 30.0;
        ui.spacing_mut().button_padding = vec2(10.0, 4.0);
        ui.menu_button(
            RichText::new("+ environment").size(13.0).color(kit.p.muted),
            |ui| {
                ui.label(
                    RichText::new("More environments, each loaded when a project needs it")
                        .size(13.0)
                        .color(kit.p.muted),
                );
                for more in MORE {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(330.0, 34.0), Sense::click());
                    if response.hovered() {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(10), kit.p.chip);
                    }
                    kit.paint(
                        ui,
                        more.icon,
                        Rect::from_center_size(
                            pos2(rect.left() + 18.0, rect.center().y),
                            vec2(22.0, 22.0),
                        ),
                        more.name,
                        false,
                    );
                    ui.painter().text(
                        pos2(rect.left() + 38.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        more.name,
                        FontId::proportional(13.0),
                        kit.p.ink,
                    );
                    ui.painter().text(
                        pos2(rect.right() - 8.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("comes in {}", more.plan.phase),
                        FontId::proportional(11.0),
                        kit.p.muted,
                    );
                    if response.on_hover_text(more.plan.does).clicked() {
                        act = Some(Act::Later(Later {
                            what: more.name,
                            phase: more.plan.phase,
                            note: more.plan.does,
                        }));
                        ui.close();
                    }
                }
            },
        );
    });
    act
}

/// The view bar's commands (doc 19 section 3, Fusion's navigation bar and view cube): they work
/// on the view, so they live on the canvas, not in a column beside it.
const VIEW_TOOLS: [(&str, &str, &str, Act); 8] = [
    (
        "view.measure",
        "Sizes",
        "Show or hide how big it is: its width, depth and height, drawn as dimensions",
        Act::ShowSizes,
    ),
    (
        "app.parts",
        "Browser",
        "Show or hide the browser: the parts, the drawings and the sizes",
        Act::Browser,
    ),
    (
        "view.fit",
        "Fit",
        "Fit the view to the design (double-click the view)",
        Act::FitView,
    ),
    (
        "view.zoom",
        "All",
        "Show everything: the design, its bench or floor, and Sancho",
        Act::WholeView,
    ),
    (
        "view.iso",
        "Corner",
        "Look from the corner",
        Act::LookFrom(StandardView::Iso),
    ),
    (
        "view.front",
        "Front",
        "Look from the front",
        Act::LookFrom(StandardView::Front),
    ),
    (
        "view.top",
        "Top",
        "Look from the top",
        Act::LookFrom(StandardView::Top),
    ),
    (
        "view.right",
        "Right",
        "Look from the right",
        Act::LookFrom(StandardView::Right),
    ),
];

/// The view bar: a small strip of view commands at the bottom centre of the canvas, `bottom`
/// being the canvas's bottom edge (the step strip sits below the canvas, never over it).
pub fn view_bar(ui: &mut Ui, kit: &mut Kit<'_>, canvas: Rect) -> Option<Act> {
    let mut act = None;
    let size = 34.0;
    let w = VIEW_TOOLS.len() as f32 * size + 16.0;
    let bar = Rect::from_center_size(
        pos2(canvas.center().x, canvas.bottom() - 30.0),
        vec2(w, size + 8.0),
    );
    ui.painter().rect(
        bar,
        CornerRadius::same(10),
        kit.p.panel,
        Stroke::new(1.0, kit.p.line),
        StrokeKind::Inside,
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar.shrink2(vec2(8.0, 4.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 0.0;
    for (icon, label, hint, tool) in VIEW_TOOLS {
        if icon_button(&mut child, kit, icon, label, hint, true, false, size).clicked() {
            act = Some(tool);
        }
    }
    act
}

/// What the Project rail shows: the eight stages and where each stands, for a project called
/// `name`; `intent` is what the project is for, shown on the first stage's hover.
pub struct RailModel<'a> {
    /// Each stage and where it stands.
    pub states: [(Stage, State); 8],
    /// What the project is for, if it says.
    pub intent: Option<&'a str>,
}

/// The Project rail (doc 19 S2.2, register P2): the eight stages, always in the same order, in
/// the maker's words with the program's word on hover (S10.8). Done is a filled ink dot, the stage
/// of the next action a ring of ink and strong, the rest greyed but shown. A click goes to where
/// the stage's work happens.
pub fn project_rail(ui: &mut Ui, kit: &mut Kit<'_>, m: &RailModel<'_>) -> Option<Act> {
    let mut act = None;
    ui.add_space(14.0);
    ui.label(
        RichText::new("THE PROJECT")
            .size(11.0)
            .strong()
            .color(kit.p.muted),
    );
    ui.add_space(6.0);
    let n = m.states.len();
    for (i, (stage, state)) in m.states.iter().enumerate() {
        // A stage with no place of its own yet (what it is for) answers hover only.
        let sense = if stage.place().is_some() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), sense);
        if response.hovered() && stage.place().is_some() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), kit.p.chip);
        }
        let dot = pos2(rect.left() + 12.0, rect.center().y);
        // The thread between the stages: a hairline, so the eight read as one journey.
        if i + 1 < n {
            ui.painter().line_segment(
                [dot + vec2(0.0, 6.0), pos2(dot.x, rect.bottom() + 11.0)],
                Stroke::new(1.0, kit.p.line),
            );
        }
        let text_colour = match state {
            State::Done => {
                ui.painter().circle_filled(dot, 5.0, kit.p.ink);
                kit.p.ink
            }
            State::Now => {
                // Where you are: a ring at structure weight (S3.6), never the accent (S3.4).
                ui.painter().circle_filled(dot, 6.0, kit.p.panel);
                ui.painter()
                    .circle_stroke(dot, 6.0, Stroke::new(3.0, kit.p.ink));
                kit.p.ink
            }
            State::Skipped => {
                // Passed by on purpose (S5.4): a short dash, never the empty "not yet" ring.
                ui.painter().line_segment(
                    [dot - vec2(4.5, 0.0), dot + vec2(4.5, 0.0)],
                    Stroke::new(1.5, kit.p.muted),
                );
                kit.p.muted
            }
            State::Later => {
                ui.painter().circle_filled(dot, 4.5, kit.p.bg2);
                ui.painter()
                    .circle_stroke(dot, 4.5, Stroke::new(1.0, kit.p.muted));
                kit.p.muted
            }
        };
        let font = FontId::proportional(13.0);
        let galley = ui
            .painter()
            .layout_no_wrap(stage.shown().to_string(), font, text_colour);
        let at = pos2(rect.left() + 28.0, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, text_colour);
        let drawn = matches!(stage, Stage::Sketch | Stage::Model) && *state == State::Done;
        let where_ = match stage.place() {
            // A drawn stage is changed in place (S10.4), not by going somewhere.
            Some(_) if drawn => "Click to change its sizes.".to_string(),
            Some(env) => format!("Click to go to {}.", env.name()),
            None => "Said when the project was made; it heads the title block.".to_string(),
        };
        let state_words = match state {
            State::Done => "done",
            State::Now => "the next step is here",
            State::Skipped => "skipped; you can still do it",
            State::Later => "not yet",
        };
        let mut hint = format!(
            "{} ({}): {state_words}. {where_}",
            stage.shown(),
            stage.word()
        );
        if let (Stage::Intent, Some(intent)) = (stage, m.intent) {
            hint.push_str(&format!("\n\n{intent}"));
        }
        if response.on_hover_text(hint).clicked() {
            act = Some(Act::GoToStage(*stage));
        }
    }
    act
}

/// The step strip (doc 19 S5, register P1): the one next action, its why, and the one filled
/// accent button that does it (S10.7). When the command is not built yet the strip says when it
/// comes instead of offering a button that does nothing. `shown` false folds it to one line
/// (S10.10). While the step is being done where the person is (its task panel open, or its tab
/// in front) that place's button is the one accent, so the strip says what to do there instead
/// (`doing`). A step that can be skipped (S5.4) has a quiet "Skip this step" beside it; `note`
/// is what an earlier skip costs here (S10.11), shown in place of the why line. Returns what was
/// clicked.
pub fn step_strip(
    ui: &mut Ui,
    kit: &mut Kit<'_>,
    step: Option<&Step>,
    shown: bool,
    doing: Option<&str>,
    note: Option<&str>,
) -> Option<Act> {
    let mut act = None;
    if !shown {
        ui.horizontal_centered(|ui| {
            ui.label(
                RichText::new("Steps are hidden.")
                    .size(11.0)
                    .color(kit.p.muted),
            );
            if ui
                .add(
                    egui::Label::new(
                        RichText::new("Show them")
                            .size(11.0)
                            .underline()
                            .color(kit.p.ink),
                    )
                    .sense(Sense::click()),
                )
                .on_hover_text("Bring the next step back, at the same stage")
                .clicked()
            {
                act = Some(Act::ShowSteps(true));
            }
        });
        return act;
    }
    ui.horizontal_centered(|ui| {
        let Some(step) = step else {
            ui.label(
                RichText::new("Every stage is done. The project is finished.")
                    .size(13.0)
                    .color(kit.p.ink),
            );
            return;
        };
        ui.vertical(|ui| {
            // Three tight lines: no touch-height rows inside the strip.
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.spacing_mut().interact_size.y = 0.0;
            ui.label(
                RichText::new(format!("NEXT \u{b7} {}", step.stage.shown().to_uppercase()))
                    .size(11.0)
                    .strong()
                    .color(kit.p.muted),
            );
            ui.horizontal(|ui| {
                // One word space between the verb and its object, as in a sentence.
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(
                    RichText::new(step.verb)
                        .size(16.0)
                        .strong()
                        .color(kit.p.ink),
                );
                ui.label(RichText::new(&step.object).size(16.0).color(kit.p.ink));
            });
            // The why line (S4.4): one sentence, under the step; once, what a skip costs here.
            match note {
                Some(note) => ui.label(RichText::new(note).size(11.0).color(kit.p.ink)),
                None => ui.label(
                    RichText::new(format!("Why: {}", step.why))
                        .size(11.0)
                        .color(kit.p.muted),
                ),
            };
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(
                    egui::Label::new(RichText::new("Hide steps").size(11.0).color(kit.p.muted))
                        .sense(Sense::click()),
                )
                .on_hover_text(
                    "Fold the steps to one line. Nothing is lost; one click brings them back.",
                )
                .clicked()
            {
                act = Some(Act::ShowSteps(false));
            }
            ui.add_space(12.0);
            // Skipping is quiet and never counted against anyone (S5.4): plain words, not a
            // second button.
            if step.stage.skippable()
                && ui
                    .add(
                        egui::Label::new(
                            RichText::new("Skip this step")
                                .size(11.0)
                                .underline()
                                .color(kit.p.muted),
                        )
                        .sense(Sense::click()),
                    )
                    .on_hover_text("Go on without it. It stays in the rail if you want it later.")
                    .clicked()
            {
                act = Some(Act::Skip(step.stage));
            }
            ui.add_space(12.0);
            match (step.act, step.comes_in) {
                (Some(_), _) if doing.is_some() => {
                    ui.label(
                        RichText::new(doing.unwrap_or_default())
                            .size(11.0)
                            .color(kit.p.muted),
                    );
                }
                (Some(a), _) => {
                    let label = RichText::new(step.verb)
                        .size(13.0)
                        .strong()
                        .color(SANCHO_INK);
                    if ui
                        .add(
                            egui::Button::new(label)
                                .fill(ACCENT)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(10))
                                .min_size(vec2(160.0, 34.0)),
                        )
                        .clicked()
                    {
                        act = Some(a);
                    }
                }
                (None, Some(phase)) => {
                    let galley = ui.painter().layout_no_wrap(
                        format!("The tool for this comes in {phase}"),
                        FontId::proportional(11.0),
                        kit.p.ink,
                    );
                    let (chip, _) =
                        ui.allocate_exact_size(galley.size() + vec2(16.0, 8.0), Sense::hover());
                    ui.painter()
                        .rect_filled(chip, CornerRadius::same(4), kit.p.chip);
                    ui.painter()
                        .galley(chip.center() - galley.size() / 2.0, galley, kit.p.ink);
                }
                (None, None) => {}
            }
        });
    });
    act
}

/// What the title block shows (doc 19 S3.16).
pub struct TitleModel<'a> {
    /// The project's name.
    pub name: &'a str,
    /// What it is for: the description line (S10.9).
    pub about: Option<&'a str>,
    /// "mm" or "in".
    pub units: &'a str,
    /// Today, as YYYY-MM-DD.
    pub date: &'a str,
}

/// The sheet's title block, once, at the bottom right of the canvas (S3.16): the project's name,
/// what it is for, its units and the date, numbers in the mono face (S3.8).
pub fn title_block(ui: &Ui, kit: &Kit<'_>, canvas: Rect, m: &TitleModel<'_>) {
    let w = 260.0;
    let rows = if m.about.is_some() { 3.0 } else { 2.0 };
    let h = 12.0 + rows * 18.0;
    let block = Rect::from_min_size(
        pos2(canvas.right() - w - 12.0, canvas.bottom() - h - 12.0),
        vec2(w, h),
    );
    let painter = ui.painter_at(canvas);
    painter.rect(
        block,
        CornerRadius::ZERO,
        kit.p.panel,
        Stroke::new(1.5, kit.p.ink),
        StrokeKind::Inside,
    );
    let mut y = block.top() + 6.0;
    let left = block.left() + 8.0;
    let clip = block.shrink2(vec2(8.0, 0.0));
    let row_line = |y: f32| {
        painter.line_segment(
            [pos2(block.left(), y), pos2(block.right(), y)],
            Stroke::new(1.0, kit.p.line),
        );
    };
    painter.with_clip_rect(clip).text(
        pos2(left, y),
        Align2::LEFT_TOP,
        m.name,
        FontId::proportional(13.0),
        kit.p.ink,
    );
    y += 18.0;
    if let Some(about) = m.about {
        row_line(y);
        painter.with_clip_rect(clip).text(
            pos2(left, y + 3.0),
            Align2::LEFT_TOP,
            about,
            FontId::proportional(11.0),
            kit.p.muted,
        );
        y += 18.0;
    }
    row_line(y);
    painter.text(
        pos2(left, y + 3.0),
        Align2::LEFT_TOP,
        format!("UNITS {}", m.units),
        FontId::monospace(11.0),
        kit.p.ink,
    );
    painter.text(
        pos2(block.right() - 8.0, y + 3.0),
        Align2::RIGHT_TOP,
        m.date,
        FontId::monospace(11.0),
        kit.p.ink,
    );
}

#[cfg(test)]
mod tests {
    use super::{
        date_from_days, marker_slot, marking_heading, marking_items, marking_words, roll_to,
        DESIGN_RIBBON,
    };
    use crate::design::{PickedEdge, Under};
    use crate::tools::Tool;
    use mk_units::system::System;

    /// The marking menu holds at most eight (S6.3): seven commands at most, each named, and
    /// search; each of the four places gives its own set, and an edge's or a corner's starts with
    /// rounding it.
    #[test]
    fn the_marking_menu_is_eight_live_commands_at_most() {
        let all = commands::all(&[]);
        let edge = PickedEdge {
            start: (0.0, 0.0, 18.0),
            mid: (150.0, 0.0, 18.0),
            end: (300.0, 0.0, 18.0),
        };
        let corner = Under::Corner {
            at: (0.0, 0.0, 18.0),
            edges: 3,
        };
        let places = [Under::Space, Under::Face, Under::Edge(edge), corner];
        let sets: Vec<Vec<Act>> = places.iter().map(|&u| marking_items(u)).collect();
        for (place, items) in places.iter().zip(&sets) {
            assert!(items.len() < 8, "{place:?}");
            for item in items {
                assert!(marking_words(*item, &all).is_some(), "{item:?} has no name");
            }
        }
        for (i, a) in sets.iter().enumerate() {
            for b in &sets[i + 1..] {
                assert_ne!(a, b, "two places give the same set");
            }
        }
        assert_eq!(sets[2][0], Act::OnEdge(Tool::Round, edge));
        assert_eq!(sets[2][1], Act::OnEdge(Tool::Bevel, edge));
        assert_eq!(sets[3][0], Act::OnCorner(Tool::Round, (0.0, 0.0, 18.0)));
        assert_eq!(sets[3][1], Act::OnCorner(Tool::Bevel, (0.0, 0.0, 18.0)));
        assert_eq!(
            marking_heading(Under::Edge(edge), System::Metric).as_deref(),
            Some("An edge, 300 mm long")
        );
        assert_eq!(
            marking_heading(Under::Edge(edge), System::Imperial).as_deref(),
            Some("An edge, 11 13/16\" long")
        );
        assert_eq!(
            marking_heading(corner, System::Metric).as_deref(),
            Some("A corner where 3 edges meet")
        );
        assert_eq!(marking_heading(Under::Face, System::Metric), None);
    }
    use crate::commands::{self, Act};

    /// Every tool on the ribbon is a live command (the same as search and its key), drawn with
    /// an icon the app ships, and none is on it twice.
    #[test]
    fn the_ribbon_is_the_commands_that_work() {
        let all = commands::all(&[]);
        let mut seen = Vec::new();
        for (group, tools) in DESIGN_RIBBON {
            for tool in tools.iter() {
                let c = all
                    .iter()
                    .find(|c| c.act == Act::OpenTool(*tool))
                    .unwrap_or_else(|| panic!("{group}: {tool:?} has no command"));
                assert!(
                    crate::icon_data::SVGS.iter().any(|(id, _)| *id == c.icon),
                    "{}: no icon {}",
                    c.name,
                    c.icon
                );
                assert!(!seen.contains(tool), "{tool:?} twice");
                seen.push(*tool);
            }
        }
        assert_eq!(seen.len(), 15);
    }

    /// The marker let go between two steps keeps the steps left of it; past the last, every
    /// step (the end); before the first, none. A step's "roll back to here" keeps it.
    #[test]
    fn the_marker_keeps_the_steps_left_of_it() {
        let centres = [14.0, 50.0, 86.0];
        assert_eq!(marker_slot(&centres, 60.0), 2);
        assert_eq!(marker_slot(&centres, 5.0), 0);
        assert_eq!(marker_slot(&centres, 200.0), 3);
        assert_eq!(roll_to(2, 3), Act::RollTo(Some(2)));
        assert_eq!(
            roll_to(3, 3),
            Act::RollTo(None),
            "after the last is the end"
        );
    }

    #[test]
    fn days_become_calendar_dates() {
        assert_eq!(date_from_days(0), "1970-01-01");
        assert_eq!(date_from_days(10_957), "2000-01-01");
        assert_eq!(date_from_days(11_016), "2000-02-29");
        assert_eq!(date_from_days(20_785), "2026-11-28");
        assert_eq!(date_from_days(20_819), "2027-01-01");
    }
}

/// Today's local date as `YYYY-MM-DD`, for the title block. Windows is asked for its local time
/// (a UTC date is a day out every evening west of Greenwich); elsewhere the UTC date is used.
pub fn today() -> String {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            milliseconds: u16,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(time: *mut SystemTime);
        }
        let mut t = SystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        // SAFETY: the buffer is a properly sized SYSTEMTIME, which GetLocalTime only fills.
        unsafe { GetLocalTime(&mut t) };
        if t.year > 0 {
            return format!("{:04}-{:02}-{:02}", t.year, t.month, t.day);
        }
    }
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400);
    date_from_days(i64::try_from(days).unwrap_or(0))
}

/// The date `days` after 1970-01-01, as `YYYY-MM-DD` (the civil-from-days algorithm).
pub fn date_from_days(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// What the status bar shows.
pub struct StatusModel<'a> {
    /// Lengths in mm or inches: the open project's own system, else the default for new ones.
    pub units: Units,
    /// Whether the units belong to an open project (so the toggle changes that project).
    pub document: bool,
    /// Sancho's height in mm, when a design with him is open.
    pub sancho_mm: Option<f64>,
    /// The graphics backend in short ("dx12").
    pub backend: &'a str,
    /// The details for the backend's hover: version, timings, adapter.
    pub details: &'a str,
    /// Whether a design is open (the material meter belongs to a design).
    pub design: bool,
    /// The material meter's words, once the parts have stock (doc 08 §8.2).
    pub meter: Option<&'a str>,
    /// Whether it fits the space it goes in ("fits the space"), when one was said.
    pub fit: Option<&'a str>,
}

/// The status bar: the material meter (P3), then units, Sancho's height and the graphics backend.
pub fn status_bar(ui: &mut Ui, kit: &mut Kit<'_>, m: &StatusModel<'_>) -> Option<Act> {
    let mut act = None;
    // A slim bar: small buttons, not the 44 px ones the rest of the shell uses.
    ui.spacing_mut().interact_size.y = 20.0;
    ui.spacing_mut().button_padding = vec2(8.0, 1.0);
    ui.horizontal_centered(|ui| {
        if m.design {
            let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            kit.paint(ui, "stock.meter", rect, "Material", false);
            ui.label(
                RichText::new("Material")
                    .size(11.0)
                    .strong()
                    .color(kit.p.ink),
            );
            match m.meter {
                Some(words) => {
                    if ui
                        .add(
                            egui::Label::new(RichText::new(words).size(11.0).color(kit.p.ink))
                                .sense(Sense::click()),
                        )
                        .on_hover_text("Open Stock & Cut: why these numbers")
                        .clicked()
                    {
                        act = Some(Act::Tab(Env::Stock));
                    }
                }
                None => {
                    ui.label(
                        RichText::new(
                            "not laid out yet: the meter fills when parts have boards to come \
                             from (Stock & Cut)",
                        )
                        .size(11.0)
                        .color(kit.p.muted),
                    );
                }
            }
            // Where it goes: a fact on the bar, said in words (D32: never through Sancho).
            if let Some(fit) = m.fit {
                ui.separator();
                if ui
                    .add(
                        egui::Label::new(RichText::new(fit).size(11.0).color(kit.p.ink))
                            .sense(Sense::click()),
                    )
                    .on_hover_text("Where it goes: change the space")
                    .clicked()
                {
                    act = Some(Act::OpenTool(crate::tools::Tool::Space));
                }
            }
        } else {
            ui.label(
                RichText::new(format!(
                    "MakerCAD {}  \u{b7}  foundation build",
                    env!("CARGO_PKG_VERSION")
                ))
                .size(11.0)
                .color(kit.p.muted),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(m.backend).size(11.0).color(kit.p.muted))
                .on_hover_text(m.details);
            ui.label(RichText::new("|").size(11.0).color(kit.p.line));
            if let Some(mm) = m.sancho_mm {
                ui.label(
                    RichText::new(format!("Sancho {}", m.units.height(mm)))
                        .size(11.0)
                        .color(kit.p.ink),
                );
                ui.label(RichText::new("|").size(11.0).color(kit.p.line));
            }
            for units in [Units::In, Units::Mm] {
                let on = m.units == units;
                let text = RichText::new(units.key()).size(11.0).strong().color(if on {
                    kit.p.ink
                } else {
                    kit.p.muted
                });
                let hint = match (units, m.document) {
                    (Units::Mm, false) => "New projects measure in millimetres",
                    (Units::In, false) => "New projects measure in inches",
                    (Units::Mm, true) => "This project measures in millimetres",
                    (Units::In, true) => "This project measures in inches",
                };
                if ui
                    .add(
                        egui::Button::new(text)
                            .selected(on)
                            .corner_radius(CornerRadius::same(10))
                            .min_size(vec2(30.0, 20.0)),
                    )
                    .on_hover_text(hint)
                    .clicked()
                {
                    act = Some(Act::SetUnits(units));
                }
            }
        });
    });
    act
}

/// A tab whose environment comes later: what it will do, and when.
pub fn env_page(ui: &mut Ui, kit: &mut Kit<'_>, env: Env) -> Option<Act> {
    let mut act = None;
    let plan = env.plan()?;
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() * 0.18).max(24.0));
        let (rect, _) = ui.allocate_exact_size(vec2(88.0, 88.0), Sense::hover());
        kit.paint(ui, env.icon(), rect, env.name(), false);
        ui.add_space(8.0);
        ui.label(RichText::new(env.name()).size(22.0).strong().color(kit.p.ink));
        ui.add_space(4.0);
        // The chip is painted: a Frame in a centred layout stretches across the window.
        let galley = ui.painter().layout_no_wrap(
            format!("comes in {}", plan.phase),
            FontId::proportional(11.0),
            kit.p.ink,
        );
        let (chip, _) = ui.allocate_exact_size(galley.size() + vec2(16.0, 8.0), Sense::hover());
        ui.painter()
            .rect_filled(chip, CornerRadius::same(4), kit.p.chip);
        ui.painter()
            .galley(chip.center() - galley.size() / 2.0, galley, kit.p.ink);
        ui.add_space(12.0);
        ui.allocate_ui(vec2(520.0, 120.0), |ui| {
            ui.label(RichText::new(plan.does).size(16.0).color(kit.p.ink));
        });
        ui.add_space(16.0);
        ui.label(
            RichText::new(
                "The tab is here so you can see where it fits. Your design is still open in Design.",
            )
            .size(13.0)
            .color(kit.p.muted),
        );
        ui.add_space(12.0);
        if ui.button("Back to Design").clicked() {
            act = Some(Act::Tab(Env::Design));
        }
    });
    act
}

/// Command search's state: open or not, what is typed, which result is chosen.
#[derive(Default)]
pub struct Search {
    /// Shown now.
    pub open: bool,
    query: String,
    chosen: usize,
    just_opened: bool,
}

impl Search {
    /// Opens it, empty.
    pub fn open(&mut self) {
        self.open = true;
        self.query.clear();
        self.chosen = 0;
        self.just_opened = true;
    }

    /// Opens it with `text` already typed (`--search`).
    pub fn open_with(&mut self, text: &str) {
        self.open();
        self.query = text.to_string();
    }
}

/// How many results command search shows.
const RESULTS: usize = 7;

/// Command search (Ctrl+K): type in plain words, choose with the arrows or the mouse, Enter runs.
/// `design_open` says whether commands that work on a design can run. The last row asks Sancho.
pub fn search_window(
    ctx: &Context,
    kit: &mut Kit<'_>,
    search: &mut Search,
    all: &[Command],
    design_open: bool,
) -> Option<Act> {
    if !search.open {
        return None;
    }
    let hits = commands::search(&search.query, all, RESULTS);
    let asks_sancho = !commands::query_words(&search.query).is_empty();
    let rows = hits.len() + usize::from(asks_sancho);
    // The arrows and Enter belong to the list, not the text field.
    let (down, up, enter) = ctx.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            i.consume_key(Modifiers::NONE, Key::Enter),
        )
    });
    if rows > 0 {
        if down {
            search.chosen = (search.chosen + 1) % rows;
        }
        if up {
            search.chosen = (search.chosen + rows - 1) % rows;
        }
        search.chosen = search.chosen.min(rows - 1);
    }
    let mut run: Option<usize> = enter.then_some(search.chosen);

    let area = egui::Modal::default_area(Id::unique("command-search"))
        .anchor(Align2::CENTER_TOP, vec2(0.0, 84.0));
    let frame = Frame::new()
        .fill(kit.p.panel)
        .stroke(Stroke::new(1.5, kit.p.line))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(14));
    let modal = egui::Modal::new(Id::unique("command-search"))
        .area(area)
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(60))
        .show(ctx, |ui| {
            ui.set_width(640.0);
            Frame::new()
                .fill(kit.p.bg2)
                .stroke(Stroke::new(1.5, kit.p.ink))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                        kit.paint(ui, "app.search", rect, "Search", false);
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut search.query)
                                .hint_text("Search or say what to do, like \"put a hole for a screw\"")
                                .font(FontId::proportional(16.0))
                                .align(Align2::LEFT_CENTER)
                                .frame(Frame::NONE)
                                .desired_width(ui.available_width() - 40.0),
                        );
                        if search.just_opened {
                            edit.request_focus();
                            search.just_opened = false;
                        }
                        if edit.changed() {
                            search.chosen = 0;
                        }
                        ui.label(RichText::new("Esc").size(11.0).color(kit.p.muted));
                    });
                });
            ui.add_space(6.0);
            let title = if commands::query_words(&search.query).is_empty() {
                "Things you can do"
            } else if hits.is_empty() {
                "No command matches; Sancho may know"
            } else {
                "Best matches"
            };
            ui.label(RichText::new(title).size(11.0).strong().color(kit.p.muted));
            for (row, &i) in hits.iter().enumerate() {
                let c = &all[i];
                let blocked = c.needs_design && !design_open;
                let second = if let Act::Later(l) = c.act {
                    format!("{} \u{b7} comes in {}", c.place, l.phase)
                } else if blocked {
                    format!("{} \u{b7} open a design first", c.place)
                } else if c.cad.is_empty() || c.cad == c.name {
                    c.place.to_string()
                } else {
                    format!("{} \u{b7} {}", c.place, c.cad)
                };
                let dim = !c.ready() || blocked;
                if result_row(ui, kit, c.icon, c.name, &second, c.key, row == search.chosen, dim)
                    .clicked()
                {
                    run = Some(row);
                }
            }
            if asks_sancho {
                let row = hits.len();
                let line = format!("Ask Sancho: \"{}\"", search.query.trim());
                if result_row(
                    ui,
                    kit,
                    "app.sancho",
                    &line,
                    "Sancho explains, using your part \u{b7} comes in P2",
                    "",
                    row == search.chosen,
                    true,
                )
                .clicked()
                {
                    run = Some(row);
                }
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new("Up and Down choose \u{b7} Enter runs \u{b7} Esc closes \u{b7} CAD words work too (fillet, extrude, chamfer)")
                    .size(11.0)
                    .color(kit.p.muted),
            );
        });
    let mut act = None;
    if let Some(row) = run {
        if let Some(&i) = hits.get(row) {
            let c = &all[i];
            act = Some(if c.needs_design && !design_open && c.ready() {
                Act::Later(Later {
                    what: c.name,
                    phase: "now",
                    note: "It works on a design: open one first (Examples on the opening screen, or the project name's menu).",
                })
            } else {
                c.act
            });
        } else if asks_sancho {
            act = Some(Act::Later(Later {
                what: "Asking Sancho",
                phase: "P2",
                note: "Sancho's answers about your own part come with his rules (P2).",
            }));
        }
        search.open = false;
    }
    if modal.should_close() {
        search.open = false;
    }
    act
}

/// One result row: icon, name, a second line, a shortcut chip.
#[allow(clippy::too_many_arguments)]
fn result_row(
    ui: &mut Ui,
    kit: &mut Kit<'_>,
    icon: &str,
    name: &str,
    second: &str,
    key: &str,
    chosen: bool,
    dim: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    if chosen {
        // The chosen row is the selection: paper a step darker and an accent edge (S3.4).
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), kit.p.chip);
        let edge = Rect::from_min_max(rect.left_top(), pos2(rect.left() + 3.0, rect.bottom()));
        ui.painter().rect_filled(edge, CornerRadius::ZERO, ACCENT);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), kit.p.chip);
    }
    let (ink, muted) = if chosen {
        (kit.p.ink, kit.p.ink)
    } else if dim {
        (kit.p.muted, kit.p.muted)
    } else {
        (kit.p.ink, kit.p.muted)
    };
    kit.paint(
        ui,
        icon,
        Rect::from_center_size(pos2(rect.left() + 28.0, rect.center().y), vec2(30.0, 30.0)),
        name,
        dim && !chosen,
    );
    ui.painter().text(
        pos2(rect.left() + 58.0, rect.top() + 17.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(16.0),
        ink,
    );
    ui.painter().text(
        pos2(rect.left() + 58.0, rect.top() + 36.0),
        Align2::LEFT_CENTER,
        second,
        FontId::proportional(11.0),
        muted,
    );
    if !key.is_empty() {
        let chip =
            Rect::from_center_size(pos2(rect.right() - 40.0, rect.center().y), vec2(58.0, 24.0));
        ui.painter()
            .rect_filled(chip, CornerRadius::same(4), kit.p.panel);
        ui.painter().text(
            chip.center(),
            Align2::CENTER_CENTER,
            key,
            FontId::monospace(11.0),
            kit.p.ink,
        );
    }
    response
}
