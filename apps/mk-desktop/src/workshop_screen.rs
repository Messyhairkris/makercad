//! "My workshop" (doc 04 section 4.3, decision D30): the walkthrough that keeps the **global**
//! tools and materials up to date (tools, then materials, then what changed), and the
//! end-of-project offer that hands a finished project's leftover **local** materials to it.
//!
//! Global items live in the workshop library (`mk_inventory::library`, the SQLite file); local
//! ones belong to one project and live only in its `project/inventory.json`, where each entry says
//! `"scope": "global"` or `"scope": "local"`. Nothing a person types into a project reaches the
//! workshop on its own: the only ways in are this walkthrough and the offer at the end, which
//! covers both materials and tools.
//!
//! A tool can also be there only some days (D31: "a multimeter on weekends"): each tool has a
//! "when" that this walkthrough, the Quest and the end-of-project offer all show and change
//! through the same small form ([`WhenEditor`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::{vec2, Align, Align2, Frame, Layout, Margin, RichText, ScrollArea, Stroke, Ui};
use mk_inventory::availability::{Availability, Day};
use mk_inventory::library::{Library, LibraryError, Material, Tool};
use mk_inventory::quickadd::{quick_add, Item, Kind as Form};
use mk_inventory::taxonomy;
use mk_inventory::taxonomy_data::Access;
use serde_json::{json, Value};

use crate::materials;
use crate::quest_screen::{
    accent_button, add_box, card, column, describe_item, muted, plain_button, scope_word,
};
use crate::theme::{Palette, ACCENT, SANCHO_INK};

/// The walkthrough's steps.
pub const STEPS: [&str; 3] = ["Your tools", "Your materials", "All set"];

/// What the person did on the walkthrough's screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkshopAction {
    /// "Done": leave the walkthrough.
    Close,
}

/// The access words, as a person says them.
pub fn access_words(access: Access) -> &'static str {
    match access {
        Access::Owned => "I own it",
        Access::Shared => "Shared with me",
        Access::Makerspace => "At a makerspace",
        Access::Rentable => "I can rent it",
        Access::Wishlist => "Wishlist",
    }
}

const ACCESS_ALL: [Access; 5] = [
    Access::Owned,
    Access::Shared,
    Access::Makerspace,
    Access::Rentable,
    Access::Wishlist,
];

// ---- when a tool can be used (D31) ----

/// The "when can you use it?" form while it is open: the days, and the note as it is being
/// typed (kept as typed, so a space between words is not lost on the way).
#[derive(Clone, Debug, PartialEq)]
pub struct WhenEditor {
    days: Availability,
    pub note: String,
    /// What to tell the person about the last click.
    pub hint: Option<String>,
}

impl WhenEditor {
    /// The form, opened on how things are now.
    pub fn new(now: &Availability) -> Self {
        Self {
            days: now.clone(),
            note: now.note().to_string(),
            hint: None,
        }
    }

    /// What the form says: the days, with the note as typed.
    pub fn result(&self) -> Availability {
        self.days.clone().with_note(&self.note)
    }

    /// Whether a day is ticked.
    pub fn covers(&self, day: Day) -> bool {
        self.days.covers(day)
    }

    /// Ticks or unticks a day. The last day cannot be unticked: a tool with no day is one the
    /// person does not have, which is what the wishlist is for.
    pub fn toggle(&mut self, day: Day) {
        self.hint = if self.days.toggle(day) {
            None
        } else {
            Some(
                "A tool needs at least one day. If you don't have it, put it on the wishlist \
                 instead."
                    .into(),
            )
        };
    }

    /// Replaces the days with a ready-made set ("Weekends"); the note stays.
    pub fn preset(&mut self, days: Availability) {
        self.days = days;
        self.hint = None;
    }
}

/// What the person did in the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhenAction {
    Save,
    Cancel,
    /// "Take it out of this project" (only when the form offers it).
    Remove,
}

/// The "when can you use it?" window: ready-made sets, a button for each day, a note, and what
/// it adds up to. `can_remove` adds a button that takes the tool out of the project the form
/// was opened from.
pub fn when_window(
    ctx: &egui::Context,
    title: &str,
    editor: &mut WhenEditor,
    can_remove: bool,
    p: &Palette,
) -> Option<WhenAction> {
    let mut action = None;
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(440.0);
            muted(
                ui,
                p,
                "Some tools you only have on certain days: a friend's, a makerspace's open days. \
                 Pick the days, and add anything else that matters.",
            );
            ui.horizontal_wrapped(|ui| {
                for (label, set) in [
                    ("Any day", Availability::always()),
                    ("Weekends", Availability::weekends()),
                    ("Weekdays", Availability::weekdays()),
                ] {
                    if ui.add(plain_button(p, label)).clicked() {
                        editor.preset(set);
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for day in Day::ALL {
                    let on = editor.covers(day);
                    let button =
                        egui::Button::new(RichText::new(day.short()).size(13.0).color(if on {
                            SANCHO_INK
                        } else {
                            p.ink
                        }))
                        .fill(if on { ACCENT } else { p.panel })
                        .stroke(Stroke::new(1.0, p.line))
                        .min_size(vec2(52.0, 34.0));
                    if ui.add(button).on_hover_text(day.name()).clicked() {
                        editor.toggle(day);
                    }
                }
            });
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::singleline(&mut editor.note)
                    .hint_text("anything else, like: when my brother visits")
                    .desired_width(f32::INFINITY),
            );
            if let Some(hint) = &editor.hint {
                muted(ui, p, hint);
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("Available: {}", editor.result().words()))
                    .size(13.0)
                    .strong()
                    .color(p.ink),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(accent_button("Save")).clicked() {
                    action = Some(WhenAction::Save);
                }
                if ui.add(plain_button(p, "Cancel")).clicked() {
                    action = Some(WhenAction::Cancel);
                }
                if can_remove
                    && ui
                        .add(plain_button(p, "Take it out of this project"))
                        .clicked()
                {
                    action = Some(WhenAction::Remove);
                }
            });
        });
    action
}

/// The small radius (S3.7), for a stock line's picture.
fn theme_small() -> egui::CornerRadius {
    egui::CornerRadius::same(crate::theme::radius::SMALL)
}

/// How a tool is named on screen: the taxonomy's name for its kind, else what it was called.
fn tool_name(tool: &Tool) -> &str {
    taxonomy::tool(&tool.kind).map_or(tool.label.as_str(), |t| t.name)
}

/// The walkthrough in progress: the open library, and what has been typed.
pub struct WorkshopEdit {
    library: Library,
    /// The step in front (an index into [`STEPS`]).
    pub step: usize,
    tools: Vec<Tool>,
    materials: Vec<Material>,
    pub tool_text: String,
    pub material_text: String,
    /// The last thing said about an entry.
    pub hint: Option<String>,
    /// The tool (its id) whose days are being changed, and the form.
    pub when_editing: Option<(i64, WhenEditor)>,
    started_with: (usize, usize),
    /// The workshop's photo folder (None: photos cannot be kept, as in a library in memory).
    media: Option<PathBuf>,
    /// The stock line (its id) waiting for a photo to be dropped or pasted.
    pub photo_for: Option<i64>,
    /// A path being pasted for that photo.
    pub photo_path: String,
    /// A photo dropped before its line was typed: it goes with the next line added.
    pub pending_photo: Option<String>,
    /// "Kept at" as it is being typed, per line.
    pub places: HashMap<i64, String>,
    /// "Price each" as it is being typed, per line.
    pub prices: HashMap<i64, String>,
    /// Thumbnails shown so far, by file name (None: it could not be read).
    thumbs: HashMap<String, Option<egui::TextureHandle>>,
}

impl WorkshopEdit {
    /// Opens the library file at `path` (made, empty, when there is none).
    pub fn open(path: &std::path::Path) -> Result<Self, LibraryError> {
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        Ok(Self::with_library(Library::open(path)?)?.with_media(crate::photos::media_dir(path)))
    }

    /// Keeps photos in `folder`.
    pub fn with_media(mut self, folder: PathBuf) -> Self {
        self.media = Some(folder);
        self
    }

    /// The walkthrough over an open library.
    pub fn with_library(library: Library) -> Result<Self, LibraryError> {
        let mut edit = Self {
            library,
            step: 0,
            tools: Vec::new(),
            materials: Vec::new(),
            tool_text: String::new(),
            material_text: String::new(),
            hint: None,
            when_editing: None,
            started_with: (0, 0),
            media: None,
            photo_for: None,
            photo_path: String::new(),
            pending_photo: None,
            places: HashMap::new(),
            prices: HashMap::new(),
            thumbs: HashMap::new(),
        };
        edit.reload()?;
        edit.started_with = (edit.tools.len(), edit.materials.len());
        Ok(edit)
    }

    fn reload(&mut self) -> Result<(), LibraryError> {
        self.tools = self.library.tools()?;
        self.materials = self.library.materials()?;
        self.places = self
            .materials
            .iter()
            .map(|m| (m.id, m.place.clone()))
            .collect();
        self.prices = self
            .materials
            .iter()
            .map(|m| (m.id, price_words(m)))
            .collect();
        if self
            .photo_for
            .is_some_and(|id| !self.materials.iter().any(|m| m.id == id))
        {
            self.photo_for = None;
        }
        Ok(())
    }

    fn said(&mut self, text: String) {
        self.hint = Some(text);
    }

    fn failed(&mut self, e: LibraryError) {
        self.hint = Some(format!("Not saved: {e}"));
    }

    /// The tools, oldest first.
    pub fn tools(&self) -> &[Tool] {
        &self.tools
    }

    /// The material lines, oldest first.
    pub fn materials(&self) -> &[Material] {
        &self.materials
    }

    /// Adds the tool the typed words name (unless the workshop has that kind already).
    pub fn add_tool_words(&mut self) {
        let text = self.tool_text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let Some(tool) = taxonomy::tool_by_words(&text) else {
            self.said(format!(
                "I don't know \u{201c}{text}\u{201d} yet. Try another word for it, or a kit."
            ));
            return;
        };
        if self.tools.iter().any(|t| t.kind == tool.id) {
            self.said(format!("You already have {}.", tool.name));
            self.tool_text.clear();
            return;
        }
        match self.library.add_tool(tool.id, "", Access::Owned, None) {
            Ok(_) => {
                self.said(format!("Added {}.", tool.name));
                self.tool_text.clear();
                if let Err(e) = self.reload() {
                    self.failed(e);
                }
            }
            Err(e) => self.failed(e),
        }
    }

    /// Adds every tool of a kit the workshop doesn't have yet.
    pub fn add_kit(&mut self, kit_id: &str) {
        let name = taxonomy::kit(kit_id).map_or(kit_id, |k| k.name);
        match self.library.add_kit(kit_id) {
            Ok(0) => self.said(format!("{name}: you already have all of these.")),
            Ok(n) => self.said(format!(
                "{name}: {n} tool{} added. Change any you don't really have.",
                if n == 1 { "" } else { "s" }
            )),
            Err(e) => self.failed(e),
        }
        if let Err(e) = self.reload() {
            self.failed(e);
        }
    }

    /// Changes how the person has a tool.
    pub fn set_access(&mut self, id: i64, access: Access) {
        if let Err(e) = self
            .library
            .set_tool_access(id, access)
            .and_then(|_| self.reload())
        {
            self.failed(e);
        }
    }

    /// Takes a tool out of the workshop.
    pub fn remove_tool(&mut self, id: i64) {
        if self
            .when_editing
            .as_ref()
            .is_some_and(|(open, _)| *open == id)
        {
            self.when_editing = None;
        }
        if let Err(e) = self.library.remove_tool(id).and_then(|_| self.reload()) {
            self.failed(e);
        }
    }

    /// Opens the days form on a tool.
    pub fn edit_when(&mut self, id: i64) {
        if let Some(tool) = self.tools.iter().find(|t| t.id == id) {
            self.when_editing = Some((id, WhenEditor::new(&tool.when)));
        }
    }

    /// Keeps what the days form says, and closes it.
    pub fn save_when(&mut self) {
        let Some((id, editor)) = self.when_editing.take() else {
            return;
        };
        self.set_when(id, &editor.result());
    }

    /// Changes when a tool can be used, and says what it now is.
    pub fn set_when(&mut self, id: i64, when: &Availability) {
        let name = self
            .tools
            .iter()
            .find(|t| t.id == id)
            .map(|t| tool_name(t).to_string());
        match self
            .library
            .set_tool_when(id, when)
            .and_then(|_| self.reload())
        {
            Ok(()) => {
                if let Some(name) = name {
                    self.said(format!("{name}: {}.", when.words()));
                }
            }
            Err(e) => self.failed(e),
        }
    }

    /// Reads the typed line with quick-add and keeps it.
    pub fn add_material(&mut self) {
        let text = self.material_text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let added = self.library.add_material(&text).and_then(|m| {
            // The kind is a guess from the material word, said so, and changeable.
            let kind = materials::guess(&m.item.material);
            if let Some(kind) = kind {
                self.library.set_kind(m.id, kind.name)?;
            }
            let photo = match self.pending_photo.take() {
                Some(file) => self.library.add_photo(m.id, &file, "")?.is_some(),
                None => false,
            };
            Ok((m, kind, photo))
        });
        match added {
            Ok((m, kind, photo)) => {
                let mut words = format!("\u{201c}{text}\u{201d}: {}", describe_item(&m.item));
                if let Some(kind) = kind {
                    words.push_str(&format!(", taken as {}", kind.name.to_lowercase()));
                }
                if photo {
                    words.push_str(", with its photo");
                }
                words.push('.');
                self.said(words);
                self.material_text.clear();
                if let Err(e) = self.reload() {
                    self.failed(e);
                }
            }
            Err(e) => self.failed(e),
        }
    }

    /// Says what kind a stock line is ("" for not said).
    pub fn set_kind(&mut self, id: i64, kind_name: &str) {
        if let Err(e) = self
            .library
            .set_kind(id, kind_name)
            .and_then(|_| self.reload())
        {
            self.failed(e);
        }
    }

    /// Keeps where a stock line is, as typed in its box.
    pub fn keep_place(&mut self, id: i64) {
        let Some(typed) = self.places.get(&id).map(|p| p.trim().to_string()) else {
            return;
        };
        let now = self.materials.iter().find(|m| m.id == id).map(|m| &m.place);
        if now == Some(&typed) {
            return;
        }
        if let Err(e) = self
            .library
            .set_place(id, &typed)
            .and_then(|_| self.reload())
        {
            self.failed(e);
        }
    }

    /// Keeps what one of a stock line cost, as typed in its box ("$3.40"), dated today. The same
    /// price again is not a new one; words that are not a price are said so and not kept.
    pub fn keep_price(&mut self, id: i64) {
        let Some(typed) = self.prices.get(&id).map(|p| p.trim().to_string()) else {
            return;
        };
        let Some(now) = self.materials.iter().find(|m| m.id == id).map(price_words) else {
            return;
        };
        if typed == now || typed.is_empty() {
            self.prices.insert(id, now);
            return;
        }
        let Some(price) = crate::money::read(&typed) else {
            self.said(format!(
                "\u{201c}{typed}\u{201d} is not a price: write it like $3.40 or 3,40 \u{20ac}."
            ));
            self.prices.insert(id, now);
            return;
        };
        let today = crate::shell::today();
        match self
            .library
            .add_price(id, price.amount, &price.currency, "", &today)
            .and_then(|_| self.reload())
        {
            Ok(()) => self.said(format!("Price kept: {} each.", price.words())),
            Err(e) => self.failed(e),
        }
    }

    /// Watches a stock line: running low at `low_at` or fewer (0 stops watching it).
    pub fn set_low_at(&mut self, id: i64, low_at: u32) {
        let low = (low_at > 0).then_some(low_at);
        if let Err(e) = self.library.set_low_at(id, low).and_then(|_| self.reload()) {
            self.failed(e);
        }
    }

    /// The stock lines that are running low (doc 20 §20.9: shown on this page, never as a
    /// pop-up and never by Sancho).
    pub fn running_low(&self) -> Vec<&Material> {
        self.materials.iter().filter(|m| m.running_low()).collect()
    }

    /// Makes a stock line wait for a photo (again: stops waiting).
    pub fn want_photo(&mut self, id: i64) {
        self.photo_for = if self.photo_for == Some(id) {
            None
        } else {
            Some(id)
        };
        self.photo_path.clear();
        self.hint = self.photo_for.map(|_| {
            "Drop the photo on this window, or paste where it is and press Enter.".to_string()
        });
    }

    /// Adds the picture at `path`: to the line waiting for one, or else to the next line typed.
    pub fn take_photo(&mut self, path: &Path) {
        let Some(media) = self.media.clone() else {
            self.said("Photos can only be kept in a workshop saved on this computer.".into());
            return;
        };
        let file = match crate::photos::import(path, &media) {
            Ok(file) => file,
            Err(e) => {
                self.said(format!("That photo was not added: {e}."));
                return;
            }
        };
        let Some(id) = self.photo_for.take() else {
            self.pending_photo = Some(file);
            self.said("Photo ready. Type what it is and press Enter, and it goes with it.".into());
            return;
        };
        self.photo_path.clear();
        let what = self
            .materials
            .iter()
            .find(|m| m.id == id)
            .map(|m| describe_item(&m.item));
        match self
            .library
            .add_photo(id, &file, "")
            .and_then(|added| self.reload().map(|_| added))
        {
            Ok(Some(_)) => self.said(format!(
                "Photo added to {}.",
                what.unwrap_or_else(|| "the line".into())
            )),
            Ok(None) => self.said("That line is no longer in the workshop.".into()),
            Err(e) => self.failed(e),
        }
    }

    /// Takes a photo off its line.
    pub fn remove_photo(&mut self, photo_id: i64) {
        if let Err(e) = self
            .library
            .remove_photo(photo_id)
            .and_then(|_| self.reload())
        {
            self.failed(e);
        }
    }

    /// A photo's thumbnail, made into a texture the first time it is shown.
    fn thumb(&mut self, ctx: &egui::Context, file: &str) -> Option<egui::TextureHandle> {
        if let Some(have) = self.thumbs.get(file) {
            return have.clone();
        }
        let made = self
            .media
            .as_deref()
            .and_then(|media| crate::photos::thumbnail(media, file))
            .map(|pixels| {
                ctx.load_texture(
                    format!("stock-photo-{file}"),
                    pixels,
                    egui::TextureOptions::LINEAR,
                )
            });
        self.thumbs.insert(file.to_string(), made.clone());
        made
    }

    /// Changes how many of a material line there are (never below zero).
    pub fn change_qty(&mut self, id: i64, delta: i64) {
        let Some(now) = self
            .materials
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.item.qty)
        else {
            return;
        };
        let next = (i64::from(now) + delta).clamp(0, i64::from(u32::MAX)) as u32;
        if let Err(e) = self.library.set_qty(id, next).and_then(|_| self.reload()) {
            self.failed(e);
        }
    }

    /// Marks a material line as on hand or used up.
    pub fn set_on_hand(&mut self, id: i64, on_hand: bool) {
        if let Err(e) = self
            .library
            .set_on_hand(id, on_hand)
            .and_then(|_| self.reload())
        {
            self.failed(e);
        }
    }

    /// Takes a material line out of the workshop.
    pub fn remove_material(&mut self, id: i64) {
        if let Err(e) = self.library.remove_material(id).and_then(|_| self.reload()) {
            self.failed(e);
        }
    }

    /// The last step's words: what the workshop holds, and what changed on this visit.
    pub fn summary(&self) -> String {
        let (tools, materials) = (self.tools.len(), self.materials.len());
        let on_hand = self
            .materials
            .iter()
            .filter(|m| m.item.qty > 0 && m.on_hand)
            .count();
        let owned = self
            .tools
            .iter()
            .filter(|t| matches!(t.access, Access::Owned | Access::Shared))
            .count();
        let change = |now: usize, then: usize, what: &str| {
            let words = |n: usize| {
                if n == 1 {
                    what.to_string()
                } else {
                    format!("{what}s")
                }
            };
            match now.cmp(&then) {
                std::cmp::Ordering::Greater => format!(
                    ", {} more {} than when you opened this",
                    now - then,
                    words(now - then)
                ),
                std::cmp::Ordering::Less => format!(
                    ", {} fewer {} than when you opened this",
                    then - now,
                    words(then - now)
                ),
                std::cmp::Ordering::Equal => String::new(),
            }
        };
        let some_days = match self.tools.iter().filter(|t| !t.when.is_every_day()).count() {
            0 => String::new(),
            1 => " One tool is only there on some days.".to_string(),
            n => format!(" {n} tools are only there on some days."),
        };
        let low = match self.running_low().len() {
            0 => String::new(),
            1 => " One material is running low.".to_string(),
            n => format!(" {n} materials are running low."),
        };
        format!(
            "Your workshop has {tools} tools ({owned} you have at hand){} and {materials} material \
             lines ({on_hand} on hand){}.{some_days}{low}",
            change(tools, self.started_with.0, "tool"),
            change(materials, self.started_with.1, "material line"),
        )
    }

    /// Goes to a step (an out-of-range one is the last).
    pub fn go_to(&mut self, step: usize) {
        self.step = step.min(STEPS.len() - 1);
    }
}

/// How many tools and material lines the library file at `path` holds (None when it cannot be
/// read).
pub fn counts(path: &std::path::Path) -> Option<(usize, usize)> {
    let library = Library::open(path).ok()?;
    Some((library.tools().ok()?.len(), library.materials().ok()?.len()))
}

/// The last price of a stock line as it would be typed ("$3.40"), or "" when it has none.
pub fn price_words(m: &Material) -> String {
    m.last_price()
        .map(|p| crate::money::say(p.each, &p.currency))
        .unwrap_or_default()
}

/// The volume of one piece of a stock line (mm³), when its size is known: a board's section times
/// its length, a sheet's thickness times its sides.
pub fn piece_volume_mm3(item: &Item) -> Option<f64> {
    match item.kind {
        Form::Board => item
            .section_mm
            .zip(item.length_mm)
            .map(|((a, b), l)| a * b * l),
        Form::Sheet => item
            .thickness_mm
            .zip(item.sheet_mm)
            .map(|(t, (a, b))| t * a * b),
        Form::Other => None,
    }
}

/// What a stock line weighs, from its size and its kind's density (doc 20 §20.8): "about 1.5 kg
/// each, 23.2 kg in all". None when the kind or the size is not known.
pub fn weight_words(m: &Material) -> Option<String> {
    let kind = materials::kind(&m.kind_name)?;
    let each = materials::weight_kg(piece_volume_mm3(&m.item)?, kind.density);
    let mut words = format!("about {} each", materials::say_weight(each));
    if m.item.qty > 1 {
        words.push_str(&format!(
            ", {} in all",
            materials::say_weight(each * f64::from(m.item.qty))
        ));
    }
    Some(words)
}

// ---- the end-of-project offer ----

/// One local material a finished project can hand to the workshop.
#[derive(Clone, Debug, PartialEq)]
pub struct LeftOver {
    /// The words it was typed in ("half sheet 3/4 ply").
    pub said: String,
    /// How many the project listed.
    pub qty: u32,
    /// How many are left (the person says).
    pub left: u32,
    /// Whether to add it to the workshop.
    pub keep: bool,
}

/// The local materials in a project's `inventory.json`. An entry with no scope (a project made
/// before D30) counts as local: it is only offered, never added without a yes.
pub fn local_materials(inventory: &[u8]) -> Vec<LeftOver> {
    let Ok(value) = serde_json::from_slice::<Value>(inventory) else {
        return Vec::new();
    };
    value["materials"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter(|m| m["scope"].as_str().unwrap_or("local") == "local")
                .filter_map(|m| {
                    let said = m["said"].as_str()?.trim().to_string();
                    if said.is_empty() {
                        return None;
                    }
                    let qty = m["qty"].as_u64().unwrap_or(1).min(u64::from(u32::MAX)) as u32;
                    Some(LeftOver {
                        said,
                        qty,
                        left: qty,
                        keep: false,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// One local tool a finished project can hand to the workshop (D31: a tool bought, or got, for
/// the project).
#[derive(Clone, Debug, PartialEq)]
pub struct LeftTool {
    /// The taxonomy's kind id.
    pub kind: String,
    /// How it is named on screen.
    pub name: String,
    /// When it can be used, as the project had it; it goes to the workshop the same way.
    pub when: Availability,
    /// How the person has it now (they say; "I own it" to begin with).
    pub access: Access,
    /// Whether to add it to the workshop.
    pub keep: bool,
}

/// The "when" an inventory entry carries: `{"days": ["sat", "sun"], "note": "at Sam's"}`. An
/// entry with none (every project made before D31), or one that cannot be read, is every day;
/// a note with no days is kept.
pub fn when_from_json(value: &Value) -> Availability {
    let note = value["note"].as_str().unwrap_or("");
    match value["days"].as_array() {
        Some(days) if !days.is_empty() => {
            Availability::from_keys(days.iter().filter_map(Value::as_str), note)
                .unwrap_or_else(|| Availability::always().with_note(note))
        }
        _ => Availability::always().with_note(note),
    }
}

/// How an inventory entry says when: `None` for every day with nothing to say (the entry then
/// has no "when" at all).
pub fn when_to_json(when: &Availability) -> Option<Value> {
    (!when.is_plain()).then(|| json!({ "days": when.keys(), "note": when.note() }))
}

/// The local tools in a project's `inventory.json`. As with materials, an entry with no scope
/// counts as local: it is only offered, never added without a yes.
pub fn local_tools(inventory: &[u8]) -> Vec<LeftTool> {
    let Ok(value) = serde_json::from_slice::<Value>(inventory) else {
        return Vec::new();
    };
    value["tools"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter(|t| t["scope"].as_str().unwrap_or("local") == "local")
                .filter_map(|t| {
                    let kind = t["kind"].as_str()?.trim().to_string();
                    if kind.is_empty() {
                        return None;
                    }
                    let name = t["name"]
                        .as_str()
                        .map(str::trim)
                        .filter(|n| !n.is_empty())
                        .map(String::from)
                        .or_else(|| taxonomy::tool(&kind).map(|k| k.name.to_string()))
                        .unwrap_or_else(|| kind.clone());
                    Some(LeftTool {
                        kind,
                        name,
                        when: when_from_json(&t["when"]),
                        access: Access::Owned,
                        keep: false,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Everything a finished project can offer the workshop: its own materials and its own tools.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leftovers {
    pub materials: Vec<LeftOver>,
    pub tools: Vec<LeftTool>,
}

impl Leftovers {
    /// What `inventory.json` has that is only for this project.
    pub fn from_inventory(inventory: &[u8]) -> Self {
        Self {
            materials: local_materials(inventory),
            tools: local_tools(inventory),
        }
    }

    /// Nothing of the project's own to offer.
    pub fn is_empty(&self) -> bool {
        self.materials.is_empty() && self.tools.is_empty()
    }

    /// How many the person has ticked (a material with none left does not count).
    pub fn chosen(&self) -> usize {
        self.materials
            .iter()
            .filter(|m| m.keep && m.left > 0)
            .count()
            + self.tools.iter().filter(|t| t.keep).count()
    }
}

/// What reached the workshop.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Added {
    /// The words of the material lines added.
    pub materials: Vec<String>,
    /// The kinds of the tools that are now the workshop's: the ones added, and ones it already had.
    pub tools: Vec<String>,
    /// How many of those tools were new to the workshop.
    pub tools_new: usize,
}

impl Added {
    /// What to tell the person, e.g. "2 material lines and 1 tool added to your workshop".
    pub fn words(&self) -> String {
        let materials = self.materials.len();
        let mut parts = Vec::new();
        if materials > 0 {
            parts.push(format!(
                "{materials} material line{}",
                if materials == 1 { "" } else { "s" }
            ));
        }
        if self.tools_new > 0 {
            parts.push(format!(
                "{} tool{}",
                self.tools_new,
                if self.tools_new == 1 { "" } else { "s" }
            ));
        }
        let had = self.tools.len() - self.tools_new;
        let mut text = match parts.len() {
            0 => "Nothing new was added to your workshop".to_string(),
            1 => format!("{} added to your workshop", parts[0]),
            _ => format!("{} and {} added to your workshop", parts[0], parts[1]),
        };
        if had > 0 {
            text.push_str(&format!(
                " ({had} tool{} already there)",
                if had == 1 { " was" } else { "s were" }
            ));
        }
        text
    }
}

/// Adds the chosen leftovers to the workshop: each material with the number left, each tool with
/// the access and days the person gave it (a tool of a kind the workshop already has is not
/// added a second time).
pub fn add_leftovers(library: &Library, left: &Leftovers) -> Result<Added, LibraryError> {
    let mut added = Added::default();
    for item in left.materials.iter().filter(|i| i.keep && i.left > 0) {
        let material = library.add_material(&item.said)?;
        library.set_qty(material.id, item.left)?;
        added.materials.push(item.said.clone());
    }
    let have = library.tools()?;
    for tool in left.tools.iter().filter(|t| t.keep) {
        if !have.iter().any(|h| h.kind == tool.kind) {
            let id = library.add_tool(&tool.kind, "", tool.access, None)?;
            if !tool.when.is_plain() {
                library.set_tool_when(id, &tool.when)?;
            }
            added.tools_new += 1;
        }
        added.tools.push(tool.kind.clone());
    }
    Ok(added)
}

/// `inventory.json` with the material lines and tools that went to the workshop now global.
/// Bytes that are not an inventory come back unchanged.
pub fn mark_global(inventory: &[u8], added: &Added) -> Vec<u8> {
    let Ok(mut value) = serde_json::from_slice::<Value>(inventory) else {
        return inventory.to_vec();
    };
    let global = || Value::String(scope_word(true).to_string());
    if let Some(list) = value["materials"].as_array_mut() {
        for m in list.iter_mut() {
            let words = m["said"].as_str().unwrap_or("").trim().to_string();
            if added.materials.contains(&words) {
                m["scope"] = global();
            }
        }
    }
    if let Some(list) = value["tools"].as_array_mut() {
        for t in list.iter_mut() {
            let kind = t["kind"].as_str().unwrap_or("").trim().to_string();
            if added.tools.contains(&kind) {
                t["scope"] = global();
            }
        }
    }
    serde_json::to_vec_pretty(&value).unwrap_or_else(|_| inventory.to_vec())
}

/// What the person chose in the end-of-project window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinishAction {
    /// Add the ticked ones to the workshop.
    Add,
    /// Not now: leave the workshop as it is.
    NotNow,
}

/// The end-of-project window's contents.
pub fn finish_ui(ui: &mut Ui, left: &mut Leftovers, p: &Palette) -> Option<FinishAction> {
    let mut action = None;
    ui.label(
        RichText::new("The project is finished. Anything left over?")
            .size(16.0)
            .strong()
            .color(p.ink),
    );
    muted(
        ui,
        p,
        "These were only for this project. Tick the ones to keep and they join your workshop for \
         every project.",
    );
    ui.add_space(8.0);
    ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
        if !left.tools.is_empty() {
            ui.label(
                RichText::new("Tools you got for this project")
                    .size(13.0)
                    .strong()
                    .color(p.ink),
            );
            for tool in left.tools.iter_mut() {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut tool.keep, "");
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        ui.label(RichText::new(&tool.name).size(13.0).strong().color(p.ink));
                        if !tool.when.is_plain() {
                            ui.label(
                                RichText::new(format!("available: {}", tool.when.words()))
                                    .size(13.0)
                                    .color(p.muted),
                            )
                            .on_hover_text("You can change this later in My workshop.");
                        }
                    });
                    ui.add_enabled_ui(tool.keep, |ui| {
                        egui::ComboBox::from_id_salt(("finish-access", &tool.kind))
                            .selected_text(access_words(tool.access))
                            .show_ui(ui, |ui| {
                                for a in &ACCESS_ALL[..4] {
                                    ui.selectable_value(&mut tool.access, *a, access_words(*a));
                                }
                            });
                    });
                });
            }
            ui.add_space(8.0);
        }
        if !left.materials.is_empty() {
            ui.label(
                RichText::new("Materials with some left")
                    .size(13.0)
                    .strong()
                    .color(p.ink),
            );
            muted(ui, p, "Tick the ones with some left, and say how many.");
        }
        for item in left.materials.iter_mut() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut item.keep, "");
                ui.vertical(|ui| {
                    ui.set_width(420.0);
                    ui.label(
                        RichText::new(describe_item(&quick_add(&item.said)))
                            .size(13.0)
                            .strong()
                            .color(p.ink),
                    );
                    ui.label(
                        RichText::new(format!("from \u{201c}{}\u{201d}", item.said))
                            .size(13.0)
                            .color(p.muted),
                    );
                });
                ui.label(RichText::new("left:").size(13.0).color(p.muted));
                ui.add_enabled(
                    item.keep,
                    egui::DragValue::new(&mut item.left).range(0..=9999),
                );
            });
        }
    });
    ui.add_space(10.0);
    let chosen = left.chosen();
    ui.horizontal(|ui| {
        let label = match chosen {
            0 => "Add to my workshop".to_string(),
            n => format!("Add {n} to my workshop"),
        };
        if ui.add_enabled(chosen > 0, accent_button(&label)).clicked() {
            action = Some(FinishAction::Add);
        }
        if ui.add(plain_button(p, "Not now")).clicked() {
            action = Some(FinishAction::NotNow);
        }
    });
    action
}

// ---- the walkthrough's screen ----

/// Draws the walkthrough into `ui`.
pub fn show(ui: &mut Ui, edit: &mut WorkshopEdit, p: &Palette) -> Option<WorkshopAction> {
    crate::home::paint_background(ui, p);
    // A picture dropped on the window is a photo of stock: for the line waiting for one, else
    // for the next line typed. It takes the person to the materials step.
    let dropped: Vec<PathBuf> = ui.ctx().input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .filter(|path| !path.as_os_str().is_empty())
            .collect()
    });
    for path in dropped {
        edit.go_to(1);
        edit.take_photo(&path);
    }
    let mut action = None;
    Frame::new()
        .inner_margin(Margin::symmetric(32, 18))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("My workshop")
                        .size(22.0)
                        .strong()
                        .color(p.ink),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // Plain: the step's own button is the one accented next action (doc 19 S3.4).
                    if ui.add(plain_button(p, "Done")).clicked() {
                        action = Some(WorkshopAction::Close);
                    }
                });
            });
        });
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin {
                    left: 32,
                    right: 32,
                    top: 4,
                    bottom: 32,
                })
                .show(ui, |ui| {
                    let width = ui.available_width().min(1100.0);
                    ui.horizontal_top(|ui| {
                        column(ui, 200.0, |ui| rail(ui, edit, p));
                        ui.add_space(24.0);
                        column(ui, width - 224.0, |ui| {
                            card(ui, p, |ui| match edit.step {
                                0 => tools_step(ui, edit, p),
                                1 => materials_step(ui, edit, p),
                                _ => {
                                    ui.label(
                                        RichText::new("All set").size(22.0).strong().color(p.ink),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(RichText::new(edit.summary()).size(16.0).color(p.ink));
                                    muted(
                                        ui,
                                        p,
                                        "Every project can use these. A project's own materials \
                                         stay with it; when it is finished you can add what is \
                                         left to this workshop.",
                                    );
                                    ui.add_space(10.0);
                                    if ui.add(accent_button("Done")).clicked() {
                                        action = Some(WorkshopAction::Close);
                                    }
                                }
                            });
                            nav(ui, edit, p);
                        });
                    });
                });
        });
    // The days form, over everything, while a tool's days are being changed.
    let title = edit.when_editing.as_ref().and_then(|(id, _)| {
        edit.tools()
            .iter()
            .find(|t| t.id == *id)
            .map(|t| format!("When can you use {}?", tool_name(t)))
    });
    let asked = match (title, edit.when_editing.as_mut()) {
        (Some(title), Some((_, editor))) => when_window(ui.ctx(), &title, editor, false, p),
        _ => None,
    };
    match asked {
        Some(WhenAction::Save) => edit.save_when(),
        Some(WhenAction::Cancel | WhenAction::Remove) => edit.when_editing = None,
        None => {}
    }
    action
}

fn rail(ui: &mut Ui, edit: &mut WorkshopEdit, p: &Palette) {
    let mut go = None;
    for (i, name) in STEPS.iter().enumerate() {
        let here = i == edit.step;
        // Where you are is a ring of ink; the accent is the step's one next action (S3.4).
        let fill = if here || i < edit.step {
            p.chip
        } else {
            p.panel
        };
        let row = ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::hover());
            ui.painter().circle(
                dot.center(),
                13.0,
                fill,
                if here {
                    Stroke::new(3.0, p.ink)
                } else {
                    Stroke::new(1.0, p.line)
                },
            );
            ui.painter().text(
                dot.center(),
                egui::Align2::CENTER_CENTER,
                (i + 1).to_string(),
                egui::FontId::proportional(13.0),
                if here || i < edit.step {
                    p.ink
                } else {
                    p.muted
                },
            );
            let text = RichText::new(*name)
                .size(13.0)
                .color(if here { p.ink } else { p.muted });
            ui.add(egui::Label::new(if here { text.strong() } else { text }).selectable(false));
        });
        if ui
            .interact(
                row.response.rect,
                ui.scope_id().with(("workshop-step", i)),
                egui::Sense::click(),
            )
            .clicked()
        {
            go = Some(i);
        }
        ui.add_space(6.0);
    }
    if let Some(i) = go {
        edit.go_to(i);
    }
}

fn nav(ui: &mut Ui, edit: &mut WorkshopEdit, p: &Palette) {
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if edit.step > 0 && ui.add(plain_button(p, "Back")).clicked() {
            edit.go_to(edit.step - 1);
        }
        if edit.step + 1 < STEPS.len() {
            let label = format!("Next: {}", STEPS[edit.step + 1].to_lowercase());
            if ui.add(accent_button(&label)).clicked() {
                edit.go_to(edit.step + 1);
            }
        }
    });
}

fn tools_step(ui: &mut Ui, edit: &mut WorkshopEdit, p: &Palette) {
    ui.label(
        RichText::new("What tools do you have?")
            .size(22.0)
            .strong()
            .color(p.ink),
    );
    muted(
        ui,
        p,
        "These are the tools every project can use. Start from a kit, or type a tool's name; \
         change how you have each one, say which days you can use it (a friend's tool, a \
         makerspace's open days), or take it out.",
    );
    ui.horizontal_wrapped(|ui| {
        for kit in taxonomy::kits() {
            if ui.add(plain_button(p, kit.name)).clicked() {
                edit.add_kit(kit.id);
            }
        }
    });
    ui.add_space(6.0);
    if add_box(
        ui,
        p,
        &mut edit.tool_text,
        "jigsaw, cordless drill, sewing machine",
    ) {
        edit.add_tool_words();
    }
    if let Some(hint) = edit.hint.clone() {
        muted(ui, p, &hint);
    }
    ui.add_space(6.0);
    let mut change = None;
    let mut remove = None;
    let mut when = None;
    // The page itself scrolls: an inner scroll area here would be given almost no height.
    for tool in edit.tools() {
        ui.horizontal(|ui| {
            ui.add_sized(
                vec2(210.0, 24.0),
                egui::Label::new(RichText::new(tool_name(tool)).size(13.0).color(p.ink)),
            );
            let mut access = tool.access;
            egui::ComboBox::from_id_salt(("access", tool.id))
                .selected_text(access_words(access))
                .show_ui(ui, |ui| {
                    for a in ACCESS_ALL {
                        ui.selectable_value(&mut access, a, access_words(a));
                    }
                });
            if access != tool.access {
                change = Some((tool.id, access));
            }
            // When it can be used: a quiet "any day" when there is nothing to say, the days
            // when there is.
            let words = tool.when.words();
            let plain = tool.when.is_plain();
            let button = egui::Button::new(RichText::new(&words).size(13.0).color(if plain {
                p.muted
            } else {
                p.ink
            }))
            .fill(if plain { p.panel } else { p.chip })
            .stroke(Stroke::new(1.0, p.line))
            .corner_radius(egui::CornerRadius::same(10));
            if ui
                .add(button)
                .on_hover_text("When can you use it? Click to change the days.")
                .clicked()
            {
                when = Some(tool.id);
            }
            if ui
                .small_button("\u{d7}")
                .on_hover_text("Take it out")
                .clicked()
            {
                remove = Some(tool.id);
            }
        });
    }
    if let Some((id, access)) = change {
        edit.set_access(id, access);
    }
    if let Some(id) = when {
        edit.edit_when(id);
    }
    if let Some(id) = remove {
        edit.remove_tool(id);
    }
    if edit.tools().is_empty() {
        muted(ui, p, "No tools yet.");
    } else {
        muted(ui, p, &format!("{} tools.", edit.tools().len()));
    }
}

fn materials_step(ui: &mut Ui, edit: &mut WorkshopEdit, p: &Palette) {
    ui.label(
        RichText::new("What materials do you have?")
            .size(22.0)
            .strong()
            .color(p.ink),
    );
    muted(
        ui,
        p,
        "Type them the way you'd say them, or drop a photo of one on this window first. Say what \
         each is and where it is kept, add photos, and say when it is running low. A material \
         bought for one project goes in that project, not here.",
    );
    ui.add_space(4.0);
    if add_box(ui, p, &mut edit.material_text, "15 pine 2x4s, 3 foot") {
        edit.add_material();
    }
    if let Some(hint) = edit.hint.clone() {
        muted(ui, p, &hint);
    }
    if edit.photo_for.is_some() {
        ui.horizontal(|ui| {
            let typed = ui.add(
                egui::TextEdit::singleline(&mut edit.photo_path)
                    .hint_text("or paste the photo's path here")
                    .desired_width(420.0),
            );
            let enter = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.add(plain_button(p, "Add this photo")).clicked() || enter)
                && !edit.photo_path.trim().is_empty()
            {
                if let Some(path) = crate::photos::path_from_words(&edit.photo_path) {
                    edit.take_photo(&path);
                }
            }
        });
    }
    // Running low is said here, on the page, and nowhere else (doc 20 §20.9, D32).
    let low: Vec<String> = edit
        .running_low()
        .iter()
        .map(|m| format!("{} ({} left)", describe_item(&m.item), m.item.qty))
        .collect();
    if !low.is_empty() {
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!("Running low: {}", low.join("; ")))
                .size(13.0)
                .strong()
                .color(p.ink),
        );
    }
    ui.add_space(6.0);
    let lines: Vec<Material> = edit.materials().to_vec();
    let mut act = None;
    for m in &lines {
        stock_line(ui, edit, m, p, &mut act);
        ui.add_space(6.0);
    }
    match act {
        Some(Line::Qty(id, delta)) => edit.change_qty(id, delta),
        Some(Line::OnHand(id, on_hand)) => edit.set_on_hand(id, on_hand),
        Some(Line::Remove(id)) => edit.remove_material(id),
        Some(Line::Kind(id, name)) => edit.set_kind(id, name),
        Some(Line::Place(id)) => edit.keep_place(id),
        Some(Line::Price(id)) => edit.keep_price(id),
        Some(Line::LowAt(id, n)) => edit.set_low_at(id, n),
        Some(Line::WantPhoto(id)) => edit.want_photo(id),
        Some(Line::RemovePhoto(photo)) => edit.remove_photo(photo),
        None => {}
    }
    if edit.materials().is_empty() {
        muted(ui, p, "No materials yet.");
    }
}

/// What the person did to one stock line.
enum Line {
    Qty(i64, i64),
    OnHand(i64, bool),
    Remove(i64),
    Kind(i64, &'static str),
    Place(i64),
    Price(i64),
    LowAt(i64, u32),
    WantPhoto(i64),
    RemovePhoto(i64),
}

/// The picture's side on a stock line's card, in points.
const PICTURE: f32 = 64.0;

/// One stock line: its picture (the first photo, else its kind's colour), what it is, its kind
/// and weight, and, under it, where it is kept, when it is running low and its photos.
fn stock_line(
    ui: &mut Ui,
    edit: &mut WorkshopEdit,
    m: &Material,
    p: &Palette,
    act: &mut Option<Line>,
) {
    let kind = materials::kind(&m.kind_name);
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(PICTURE, PICTURE), egui::Sense::hover());
        let first = m
            .photos
            .first()
            .and_then(|ph| edit.thumb(ui.ctx(), &ph.file));
        match (first, kind) {
            (Some(texture), _) => {
                // Cropped to a square from the middle, as a card's picture is.
                let [w, h] = texture.size().map(|s| s as f32);
                let side = w.min(h);
                let uv =
                    egui::Rect::from_center_size(egui::pos2(0.5, 0.5), vec2(side / w, side / h));
                ui.painter()
                    .image(texture.id(), rect, uv, egui::Color32::WHITE);
            }
            (None, Some(k)) => {
                // No photo: the kind's colour and its hatch (S3.13).
                crate::hatch::paint(
                    ui.painter(),
                    rect,
                    theme_small(),
                    crate::theme::material_swatch(k.color),
                    crate::hatch::of(Some(k)),
                    crate::theme::INK,
                );
            }
            (None, None) => {
                ui.painter().rect_filled(rect, theme_small(), p.chip);
            }
        }
        ui.painter().rect_stroke(
            rect,
            theme_small(),
            Stroke::new(1.0, p.line),
            egui::StrokeKind::Inside,
        );
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(describe_item(&m.item))
                        .size(13.0)
                        .strong()
                        .color(p.ink),
                );
                if m.running_low() {
                    chip(ui, p, "running low");
                }
                if !m.on_hand {
                    chip(ui, p, "used up");
                }
            });
            ui.label(
                RichText::new(format!("from \u{201c}{}\u{201d}", m.item.text))
                    .size(13.0)
                    .color(p.muted),
            );
            ui.horizontal(|ui| {
                let mut chosen: &'static str = kind.map_or("", |k| k.name);
                egui::ComboBox::from_id_salt(("stock-kind", m.id))
                    .selected_text(if chosen.is_empty() {
                        "What is it?"
                    } else {
                        chosen
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut chosen, "", "Not said");
                        for k in materials::KINDS {
                            ui.selectable_value(&mut chosen, k.name, k.name);
                        }
                    })
                    .response
                    .on_hover_text("What material it is: its weight and look come from this.");
                if chosen != kind.map_or("", |k| k.name) {
                    *act = Some(Line::Kind(m.id, chosen));
                }
                if let Some(words) = weight_words(m) {
                    ui.label(RichText::new(words).size(13.0).color(p.muted))
                        .on_hover_text(kind.map_or("", |k| k.note));
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("kept at").size(13.0).color(p.muted));
                let place = edit.places.entry(m.id).or_insert_with(|| m.place.clone());
                let typed = ui.add(
                    egui::TextEdit::singleline(place)
                        .hint_text("garage / sheet rack")
                        .desired_width(170.0),
                );
                if typed.lost_focus() {
                    *act = Some(Line::Place(m.id));
                }
                ui.label(RichText::new("low at").size(13.0).color(p.muted));
                let mut low = m.low_at.unwrap_or(0);
                let dragged = ui
                    .add(
                        egui::DragValue::new(&mut low)
                            .range(0..=9999)
                            .custom_formatter(|n, _| {
                                if n < 0.5 {
                                    "off".into()
                                } else {
                                    format!("{n:.0}")
                                }
                            }),
                    )
                    .on_hover_text("Say it is running low at this many or fewer. 0 is off.");
                if dragged.changed() && Some(low) != m.low_at.or(Some(0)) {
                    *act = Some(Line::LowAt(m.id, low));
                }
                ui.label(RichText::new("each").size(13.0).color(p.muted));
                let price = edit.prices.entry(m.id).or_insert_with(|| price_words(m));
                let history: Vec<String> = m
                    .prices
                    .iter()
                    .rev()
                    .map(|p| {
                        let mut line = crate::money::say(p.each, &p.currency);
                        if !p.place.is_empty() {
                            line.push_str(&format!(" at {}", p.place));
                        }
                        if !p.on_day.is_empty() {
                            line.push_str(&format!(" on {}", p.on_day));
                        }
                        line
                    })
                    .collect();
                let typed = ui
                    .add(
                        egui::TextEdit::singleline(price)
                            .hint_text("$0.00")
                            .desired_width(64.0),
                    )
                    .on_hover_text(if history.is_empty() {
                        "What one of it cost. The shopping list prices more of it from this."
                            .to_string()
                    } else {
                        format!("Paid: {}", history.join("; "))
                    });
                if typed.lost_focus() {
                    *act = Some(Line::Price(m.id));
                }
                let waiting = edit.photo_for == Some(m.id);
                let label = if waiting {
                    "Waiting for a photo\u{2026}"
                } else {
                    "Add a photo"
                };
                let button = egui::Button::new(RichText::new(label).size(13.0).color(p.ink))
                    .fill(if waiting { p.chip } else { p.panel })
                    .stroke(Stroke::new(1.0, p.line));
                if ui
                    .add(button)
                    .on_hover_text("Then drop the photo on this window, or paste where it is.")
                    .clicked()
                {
                    *act = Some(Line::WantPhoto(m.id));
                }
                for photo in &m.photos {
                    let Some(texture) = edit.thumb(ui.ctx(), &photo.file) else {
                        continue;
                    };
                    let small = egui::Image::new((texture.id(), vec2(28.0, 28.0)))
                        .sense(egui::Sense::click());
                    if ui
                        .add(small)
                        .on_hover_text("Click to take this photo off")
                        .clicked()
                    {
                        *act = Some(Line::RemovePhoto(photo.id));
                    }
                }
            });
        });
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if ui
                .small_button("\u{d7}")
                .on_hover_text("Take it out")
                .clicked()
            {
                *act = Some(Line::Remove(m.id));
            }
            let mut on_hand = m.on_hand;
            if ui.checkbox(&mut on_hand, "on hand").changed() {
                *act = Some(Line::OnHand(m.id, on_hand));
            }
            if ui.small_button("+").on_hover_text("One more").clicked() {
                *act = Some(Line::Qty(m.id, 1));
            }
            ui.label(
                RichText::new(m.item.qty.to_string())
                    .size(13.0)
                    .color(p.ink),
            );
            if ui
                .small_button("\u{2212}")
                .on_hover_text("One fewer")
                .clicked()
            {
                *act = Some(Line::Qty(m.id, -1));
            }
        });
    });
}

/// A small word in a chip beside a line's name: a state, not an action.
fn chip(ui: &mut Ui, p: &Palette, words: &str) {
    Frame::new()
        .fill(p.chip)
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(words).size(13.0).color(p.ink));
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use mk_inventory::library::Library;

    fn edit() -> WorkshopEdit {
        WorkshopEdit::with_library(Library::in_memory().unwrap()).unwrap()
    }

    #[test]
    fn tools_come_from_words_and_kits_once_each() {
        let mut e = edit();
        e.tool_text = "a jigsaw".into();
        e.add_tool_words();
        assert_eq!(e.tools().len(), 1, "{:?}", e.hint);
        e.tool_text = "jigsaws".into();
        e.add_tool_words();
        assert_eq!(e.tools().len(), 1, "the same kind is not added twice");
        assert!(e.hint.as_deref().is_some_and(|h| h.contains("already")));
        e.tool_text = "a flux capacitor".into();
        e.add_tool_words();
        assert_eq!(e.tools().len(), 1);
        assert!(e.hint.as_deref().is_some_and(|h| h.contains("don't know")));
        e.add_kit("basic_household");
        let n = e.tools().len();
        assert!(n > 1);
        e.add_kit("basic_household");
        assert_eq!(e.tools().len(), n);
        assert!(e
            .hint
            .as_deref()
            .is_some_and(|h| h.contains("already have all")));
    }

    #[test]
    fn a_tool_can_be_changed_to_a_wishlist_item_and_taken_out() {
        let mut e = edit();
        e.tool_text = "jigsaw".into();
        e.add_tool_words();
        let id = e.tools()[0].id;
        assert_eq!(e.tools()[0].access, Access::Owned);
        e.set_access(id, Access::Wishlist);
        assert_eq!(e.tools()[0].access, Access::Wishlist);
        e.remove_tool(id);
        assert!(e.tools().is_empty());
    }

    #[test]
    fn materials_are_read_counted_marked_used_up_and_taken_out() {
        let mut e = edit();
        e.material_text = "15 pine 2x4s, 3 foot".into();
        e.add_material();
        assert_eq!(e.materials().len(), 1);
        let id = e.materials()[0].id;
        assert_eq!(e.materials()[0].item.qty, 15);
        e.change_qty(id, -1);
        assert_eq!(e.materials()[0].item.qty, 14);
        e.change_qty(id, -100);
        assert_eq!(e.materials()[0].item.qty, 0, "never below zero");
        e.change_qty(id, 3);
        assert_eq!(e.materials()[0].item.qty, 3);
        e.set_on_hand(id, false);
        assert!(!e.materials()[0].on_hand);
        e.remove_material(id);
        assert!(e.materials().is_empty());
        e.material_text = "   ".into();
        e.add_material();
        assert!(e.materials().is_empty(), "a blank line adds nothing");
    }

    #[test]
    fn the_last_step_says_what_changed_on_this_visit() {
        let mut e = edit();
        assert!(e.summary().contains("0 tools"));
        e.add_kit("basic_household");
        e.material_text = "half sheet 3/4 ply".into();
        e.add_material();
        let said = e.summary();
        assert!(
            said.contains("more tools than when you opened this"),
            "{said}"
        );
        assert!(
            said.contains("1 more material line than when you opened this"),
            "{said}"
        );
    }

    fn inventory(materials: &[(&str, u32, Option<&str>)]) -> Vec<u8> {
        let list: Vec<Value> = materials
            .iter()
            .map(|(said, qty, scope)| {
                let mut m = serde_json::json!({ "said": said, "qty": qty });
                if let Some(scope) = scope {
                    m["scope"] = Value::String(scope.to_string());
                }
                m
            })
            .collect();
        serde_json::to_vec(&serde_json::json!({ "version": 2, "tools": [], "materials": list }))
            .unwrap()
    }

    #[test]
    fn only_the_projects_own_materials_are_offered_when_it_is_finished() {
        let bytes = inventory(&[
            ("15 pine 2x4s, 3 foot", 15, Some("global")),
            ("2 yards 500D Cordura", 2, Some("local")),
            ("an old bookshelf", 1, None),
        ]);
        let offered = local_materials(&bytes);
        let said: Vec<&str> = offered.iter().map(|o| o.said.as_str()).collect();
        assert_eq!(said, vec!["2 yards 500D Cordura", "an old bookshelf"]);
        assert!(offered.iter().all(|o| !o.keep && o.left == o.qty));
        assert!(local_materials(b"not json").is_empty());
        assert!(local_materials(b"{}").is_empty());
    }

    #[test]
    fn the_leftovers_that_are_ticked_join_the_workshop_with_the_number_left() {
        let library = Library::in_memory().unwrap();
        let items = vec![
            LeftOver {
                said: "2 yards 500D Cordura".into(),
                qty: 2,
                left: 1,
                keep: true,
            },
            LeftOver {
                said: "half sheet 3/4 ply".into(),
                qty: 1,
                left: 1,
                keep: false,
            },
            LeftOver {
                said: "6 pine 1x4s, 4 foot".into(),
                qty: 6,
                left: 0,
                keep: true,
            },
        ];
        let left = Leftovers {
            materials: items,
            tools: Vec::new(),
        };
        assert_eq!(
            left.chosen(),
            1,
            "ticked, and some left: the third has none"
        );
        let added = add_leftovers(&library, &left).unwrap();
        assert_eq!(added.materials, vec!["2 yards 500D Cordura".to_string()]);
        assert!(added.tools.is_empty() && added.tools_new == 0);
        let kept = library.materials().unwrap();
        assert_eq!(kept.len(), 1, "unticked and none-left ones are not added");
        assert_eq!(
            kept[0].item.qty, 1,
            "the number left, not the number bought"
        );
    }

    #[test]
    fn what_went_to_the_workshop_is_marked_global_in_the_snapshot_and_not_offered_again() {
        let bytes = inventory(&[
            ("2 yards 500D Cordura", 2, Some("local")),
            ("an old bookshelf", 1, Some("local")),
        ]);
        let went = Added {
            materials: vec!["2 yards 500D Cordura".to_string()],
            ..Added::default()
        };
        let after = mark_global(&bytes, &went);
        let offered = local_materials(&after);
        assert_eq!(offered.len(), 1);
        assert_eq!(offered[0].said, "an old bookshelf");
        assert_eq!(mark_global(b"not json", &went), b"not json".to_vec());
    }

    fn with_tools(tools: Value) -> Vec<u8> {
        serde_json::to_vec(&json!({ "version": 2, "tools": tools, "materials": [] })).unwrap()
    }

    #[test]
    fn only_the_projects_own_tools_are_offered_with_the_days_they_came_with() {
        let bytes = with_tools(json!([
            { "kind": "jigsaw", "name": "Jigsaw", "scope": "global" },
            { "kind": "soldering_iron", "name": "Soldering iron", "scope": "local",
              "when": { "days": ["sat", "sun"], "note": "at Sam's" } },
            { "kind": "band_saw", "scope": "local" },
            { "kind": "drill_press" },
            { "kind": "", "scope": "local" },
        ]));
        let offered = local_tools(&bytes);
        let kinds: Vec<&str> = offered.iter().map(|t| t.kind.as_str()).collect();
        assert_eq!(kinds, vec!["soldering_iron", "band_saw", "drill_press"]);
        assert_eq!(
            offered[0].when,
            Availability::weekends().with_note("at Sam's")
        );
        assert!(offered[1].when.is_plain(), "no days said: every day");
        assert_eq!(
            offered[1].name, "Band saw",
            "the taxonomy's name when none is given"
        );
        assert!(offered.iter().all(|t| !t.keep && t.access == Access::Owned));
        assert!(local_tools(b"not json").is_empty());
        assert!(local_tools(b"{}").is_empty());
        assert!(Leftovers::from_inventory(b"{}").is_empty());
        assert!(!Leftovers::from_inventory(&bytes).is_empty());
    }

    #[test]
    fn days_are_written_and_read_the_same_way_and_a_bad_entry_is_every_day() {
        assert_eq!(when_to_json(&Availability::always()), None);
        let w = Availability::on(&[Day::Tue, Day::Sat])
            .unwrap()
            .with_note("makerspace");
        let json = when_to_json(&w).unwrap();
        assert_eq!(json["days"], json!(["tue", "sat"]));
        assert_eq!(when_from_json(&json), w);
        assert_eq!(when_from_json(&Value::Null), Availability::always());
        assert_eq!(
            when_from_json(&json!({ "days": ["someday"], "note": "x" })),
            Availability::always().with_note("x"),
            "a day it cannot read is every day, and the note stays"
        );
        assert_eq!(
            when_from_json(&json!({ "note": "when my brother visits" })).note(),
            "when my brother visits"
        );
        let any_with_note = Availability::always().with_note("at the makerspace");
        assert_eq!(
            when_from_json(&when_to_json(&any_with_note).unwrap()),
            any_with_note
        );
    }

    #[test]
    fn the_tools_that_are_ticked_join_the_workshop_with_their_access_and_days() {
        let library = Library::in_memory().unwrap();
        library.add_tool("jigsaw", "", Access::Owned, None).unwrap();
        let tool = |kind: &str, keep: bool, access: Access, when: Availability| LeftTool {
            kind: kind.into(),
            name: kind.into(),
            when,
            access,
            keep,
        };
        let left = Leftovers {
            materials: Vec::new(),
            tools: vec![
                tool(
                    "soldering_iron",
                    true,
                    Access::Shared,
                    Availability::weekends(),
                ),
                tool("band_saw", false, Access::Owned, Availability::always()),
                tool("jigsaw", true, Access::Owned, Availability::always()),
                tool("drill_press", true, Access::Owned, Availability::always()),
            ],
        };
        assert_eq!(left.chosen(), 3);
        let added = add_leftovers(&library, &left).unwrap();
        assert_eq!(added.tools_new, 2);
        assert_eq!(added.tools, vec!["soldering_iron", "jigsaw", "drill_press"]);
        let now = library.tools().unwrap();
        let kinds: Vec<&str> = now.iter().map(|t| t.kind.as_str()).collect();
        assert_eq!(
            kinds,
            vec!["jigsaw", "soldering_iron", "drill_press"],
            "the unticked one is not added, and the jigsaw not twice"
        );
        assert_eq!(now[1].access, Access::Shared);
        assert_eq!(now[1].when, Availability::weekends());
        assert_eq!(now[2].access, Access::Owned);
        assert!(now[2].when.is_plain());
    }

    #[test]
    fn what_went_to_the_workshop_is_marked_global_for_tools_too() {
        let bytes = with_tools(json!([
            { "kind": "soldering_iron", "scope": "local" },
            { "kind": "band_saw", "scope": "local" },
        ]));
        let went = Added {
            tools: vec!["soldering_iron".into()],
            tools_new: 1,
            ..Added::default()
        };
        let after = mark_global(&bytes, &went);
        let still: Vec<String> = local_tools(&after).into_iter().map(|t| t.kind).collect();
        assert_eq!(still, vec!["band_saw".to_string()]);
        let value: Value = serde_json::from_slice(&after).unwrap();
        assert_eq!(value["tools"][0]["scope"], "global");
    }

    #[test]
    fn what_was_added_is_told_in_plain_words() {
        let m = |n: usize| (0..n).map(|i| format!("line {i}")).collect::<Vec<_>>();
        let said = |materials: usize, tools: usize, new: usize| {
            Added {
                materials: m(materials),
                tools: (0..tools).map(|i| format!("t{i}")).collect(),
                tools_new: new,
            }
            .words()
        };
        assert_eq!(said(1, 0, 0), "1 material line added to your workshop");
        assert_eq!(said(2, 0, 0), "2 material lines added to your workshop");
        assert_eq!(said(0, 1, 1), "1 tool added to your workshop");
        assert_eq!(
            said(2, 3, 3),
            "2 material lines and 3 tools added to your workshop"
        );
        assert_eq!(
            said(0, 2, 1),
            "1 tool added to your workshop (1 tool was already there)"
        );
        assert_eq!(
            said(0, 2, 0),
            "Nothing new was added to your workshop (2 tools were already there)"
        );
    }

    #[test]
    fn a_tools_days_are_changed_in_the_form_and_kept() {
        let mut e = edit();
        e.tool_text = "soldering iron".into();
        e.add_tool_words();
        let id = e.tools()[0].id;
        assert!(e.tools()[0].when.is_plain());
        e.edit_when(id);
        let (open, form) = e.when_editing.as_mut().unwrap();
        assert_eq!(*open, id);
        form.preset(Availability::weekends());
        form.note = "when my brother ".into();
        form.note.push_str("visits");
        e.save_when();
        assert!(e.when_editing.is_none());
        assert_eq!(
            e.tools()[0].when,
            Availability::weekends().with_note("when my brother visits")
        );
        assert!(e.hint.as_deref().is_some_and(|h| h.contains("weekends")));
        assert!(e.summary().contains("One tool is only there on some days"));
        // Cancelled changes are not kept.
        e.edit_when(id);
        e.when_editing
            .as_mut()
            .unwrap()
            .1
            .preset(Availability::weekdays());
        e.when_editing = None;
        assert_eq!(e.tools()[0].when.days(), Availability::weekends().days());
        // An unknown tool opens nothing.
        e.edit_when(id + 99);
        assert!(e.when_editing.is_none());
    }

    #[test]
    fn the_last_day_cannot_be_unticked_and_the_note_keeps_its_spaces() {
        let mut form = WhenEditor::new(&Availability::on(&[Day::Sat]).unwrap());
        form.toggle(Day::Sat);
        assert!(form.covers(Day::Sat));
        assert!(form.hint.as_deref().is_some_and(|h| h.contains("wishlist")));
        form.toggle(Day::Sun);
        assert!(form.covers(Day::Sun) && form.hint.is_none());
        form.note = "  at   Sam's ".into();
        assert_eq!(form.note, "  at   Sam's ", "kept as typed while typing");
        assert_eq!(form.result().note(), "at Sam's");
        assert_eq!(form.result().days(), vec![Day::Sat, Day::Sun]);
    }

    #[test]
    fn taking_a_tool_out_closes_its_days_form() {
        let mut e = edit();
        e.tool_text = "jigsaw".into();
        e.add_tool_words();
        let id = e.tools()[0].id;
        e.edit_when(id);
        assert!(e.when_editing.is_some());
        e.remove_tool(id);
        assert!(e.when_editing.is_none());
    }

    #[test]
    fn a_stock_line_is_guessed_a_kind_and_weighs_its_size_times_the_density() {
        let mut e = edit();
        e.material_text = "15 pine 2x4s, 3 foot".into();
        e.add_material();
        let m = &e.materials()[0];
        assert_eq!(m.kind_name, "Pine", "{:?}", e.hint);
        assert!(e
            .hint
            .as_deref()
            .is_some_and(|h| h.contains("taken as pine")));
        // 1.5 x 3.5 in dressed (38.1 x 88.9 mm), 914.4 mm long, 0.50 g/cm³: 1.55 kg each,
        // 23.2 kg for 15.
        let v = piece_volume_mm3(&m.item).unwrap();
        assert!((v - 38.1 * 88.9 * 914.4).abs() < 1e-3, "{v}");
        assert_eq!(
            weight_words(m).as_deref(),
            Some("about 1.5 kg each, 23.2 kg in all")
        );
        let id = m.id;
        e.set_kind(id, "Oak");
        assert_eq!(e.materials()[0].kind_name, "Oak");
        e.set_kind(id, "");
        assert_eq!(weight_words(&e.materials()[0]), None, "no kind, no weight");
        e.material_text = "2 yards 500D Cordura".into();
        e.add_material();
        let cloth = &e.materials()[1];
        assert!(cloth.kind_name.is_empty(), "not a kind the catalogue has");
        assert_eq!(weight_words(cloth), None);
    }

    #[test]
    fn running_low_is_said_on_the_page_once_a_line_is_watched() {
        let mut e = edit();
        e.material_text = "5 pine 2x4s, 8 foot".into();
        e.add_material();
        let id = e.materials()[0].id;
        assert!(e.running_low().is_empty(), "nobody is watching it");
        e.set_low_at(id, 3);
        assert!(e.running_low().is_empty(), "5 is above 3");
        e.change_qty(id, -2);
        assert_eq!(e.running_low().len(), 1);
        assert!(e.summary().contains("One material is running low"));
        e.set_low_at(id, 0);
        assert_eq!(e.materials()[0].low_at, None, "0 is off");
        assert!(e.running_low().is_empty());
    }

    #[test]
    fn where_a_line_is_kept_is_saved_when_the_box_is_left() {
        let mut e = edit();
        e.material_text = "half sheet 3/4 ply".into();
        e.add_material();
        let id = e.materials()[0].id;
        e.places.insert(id, "  garage / sheet rack ".into());
        assert_eq!(e.materials()[0].place, "", "not until the box is left");
        e.keep_place(id);
        assert_eq!(e.materials()[0].place, "garage / sheet rack");
        assert_eq!(e.places[&id], "garage / sheet rack");
    }

    fn a_photo_file(dir: &Path) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join("IMG_0001.png");
        image::RgbImage::from_pixel(300, 200, image::Rgb([200, 170, 120]))
            .save(&path)
            .unwrap();
        path
    }

    #[test]
    fn a_photo_goes_to_the_line_waiting_for_it_or_else_to_the_next_line_typed() {
        let dir = std::env::temp_dir().join(format!("makercad-stock-photo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let photo = a_photo_file(&dir.join("camera"));
        let mut e = edit().with_media(dir.join("media"));
        // Dropped before the line is typed: it waits, then goes with the line.
        e.take_photo(&photo);
        assert!(e.pending_photo.is_some());
        e.material_text = "half sheet 3/4 ply".into();
        e.add_material();
        assert!(e.pending_photo.is_none());
        assert_eq!(e.materials()[0].photos.len(), 1, "{:?}", e.hint);
        let kept = &e.materials()[0].photos[0].file;
        assert!(dir.join("media").join(kept).exists());
        assert!(dir
            .join("media")
            .join(crate::photos::thumb_name(kept))
            .exists());
        // Asked for on a line: the next photo goes there, and the line stops waiting.
        e.material_text = "15 pine 2x4s, 3 foot".into();
        e.add_material();
        let pine = e.materials()[1].id;
        e.want_photo(pine);
        assert_eq!(e.photo_for, Some(pine));
        e.photo_path = format!("\"{}\"", photo.display());
        let path = crate::photos::path_from_words(&e.photo_path).unwrap();
        e.take_photo(&path);
        assert_eq!(e.photo_for, None);
        assert_eq!(e.materials()[1].photos.len(), 1);
        assert!(e
            .hint
            .as_deref()
            .is_some_and(|h| h.starts_with("Photo added")));
        // Asking again stops waiting; a file that is not a picture is refused and said so.
        e.want_photo(pine);
        e.want_photo(pine);
        assert_eq!(e.photo_for, None);
        e.want_photo(pine);
        e.take_photo(&dir.join("camera").join("missing.jpg"));
        assert!(e.hint.as_deref().is_some_and(|h| h.contains("not added")));
        assert_eq!(e.materials()[1].photos.len(), 1);
        // A photo taken off is gone from the line.
        let photo_id = e.materials()[1].photos[0].id;
        e.remove_photo(photo_id);
        assert!(e.materials()[1].photos.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_a_folder_a_photo_is_not_kept_and_that_is_said() {
        let mut e = edit();
        e.take_photo(Path::new("anything.jpg"));
        assert!(e.pending_photo.is_none());
        assert!(e
            .hint
            .as_deref()
            .is_some_and(|h| h.contains("saved on this computer")));
    }

    #[test]
    fn a_price_typed_is_kept_once_dated_and_words_that_are_not_a_price_are_refused() {
        let mut e = edit();
        e.material_text = "15 pine 2x4s, 3 foot".into();
        e.add_material();
        let id = e.materials()[0].id;
        assert_eq!(e.prices[&id], "");
        e.prices.insert(id, " $3.40 ".into());
        e.keep_price(id);
        let m = &e.materials()[0];
        assert_eq!(m.prices.len(), 1);
        assert_eq!(
            (m.prices[0].each, m.prices[0].currency.as_str()),
            (3.4, "$")
        );
        assert_eq!(m.prices[0].on_day, crate::shell::today());
        assert_eq!(e.prices[&id], "$3.40");
        // The same price again is not a new one; another is.
        e.keep_price(id);
        assert_eq!(e.materials()[0].prices.len(), 1);
        e.prices.insert(id, "3.10 USD".into());
        e.keep_price(id);
        assert_eq!(e.materials()[0].prices.len(), 2);
        assert_eq!(e.prices[&id], "3.10 USD");
        e.prices.insert(id, "cheap".into());
        e.keep_price(id);
        assert_eq!(e.materials()[0].prices.len(), 2);
        assert!(e
            .hint
            .as_deref()
            .is_some_and(|h| h.contains("is not a price")));
        assert_eq!(
            e.prices[&id], "3.10 USD",
            "the box goes back to the last price"
        );
    }

    #[test]
    fn a_workshop_can_be_opened_from_a_file_and_kept() {
        let dir =
            std::env::temp_dir().join(format!("makercad-workshop-edit-{}", std::process::id()));
        let path = dir.join("library.db");
        {
            let mut e = WorkshopEdit::open(&path).unwrap();
            e.tool_text = "jigsaw".into();
            e.add_tool_words();
        }
        let again = WorkshopEdit::open(&path).unwrap();
        assert_eq!(again.tools().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
