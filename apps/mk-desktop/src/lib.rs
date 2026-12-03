//! MakerCAD's desktop shell: our own egui shell (decision D23) around SolidCraft's kernel and
//! viewport. The opening screen, and the Design workspace (SolidCraft's engine inside our shell,
//! P1) with its application bar, environment tabs, Project rail, step strip, view bar, title
//! block, status bar and command search (`shell.rs`, doc 19); the Quest, the project file and the
//! cut list follow.
//!
//! Every button, menu, search result and shortcut becomes an [`Act`], carried out in one place
//! ([`MakerApp::run`]).

pub mod commands;
pub mod cut_pdf;
pub mod design;
pub mod drafting;
pub mod environments;
pub mod findings_panel;
pub mod graphics;
pub mod hatch;
pub mod home;
mod icon_data;
pub mod icons;
pub mod journey;
pub mod materials;
pub mod money;
pub mod photos;
pub mod probe;
pub mod project_file;
pub mod quantity;
pub mod quest_screen;
pub mod sancho;
pub mod scale_figure;
pub mod shell;
pub mod space;
pub mod stage;
pub mod stock_cut;
pub mod theme;
pub mod tools;
pub mod view_cube;
pub mod workshop_screen;

use std::time::{Duration, Instant};

use egui::{vec2, Align2, CornerRadius, Frame, Key, Margin, Modifiers, RichText, Stroke};

use commands::{Act, Command, Units};
use environments::Env;
use home::{ChipKind, HomeAction, HomeIcons, HomeModel, Recent};
use theme::Look;

/// The settings key the look is stored under. Never change it (compatibility rule C3).
const LOOK_KEY: &str = "look";
/// The settings key the units are stored under. Never change it (C3).
const UNITS_KEY: &str = "units";
/// The settings key Guided or Direct is stored under ("guided" or "direct"; doc 19 S4.2).
const MODE_KEY: &str = "mode";
/// The settings key for a folded step strip ("hidden"; S10.10).
const STEPS_KEY: &str = "steps";

/// How the shell was started.
#[derive(Clone, Debug)]
pub struct Launch {
    /// When `main` started, for the first-frame time.
    pub started: Instant,
    /// The graphics backend choice; `None` when there is no window (headless snapshots).
    pub graphics: Option<graphics::Choice>,
    /// Show the design canvas's sample projects instead of this machine's (for screenshots).
    pub demo: bool,
    /// Maximize this long after the first frame (OpenGL misbehaves when it starts maximized).
    pub maximize_after: Option<Duration>,
    /// Write a PNG of the window here once it has settled, then close (`--screenshot`).
    pub screenshot: Option<std::path::PathBuf>,
    /// Start in this look instead of the saved one (`--look`).
    pub look: Option<Look>,
    /// Open SolidCraft's sample plate in the Design workspace at start (`--sample`).
    pub sample: bool,
    /// With `sample`: frame the plate alone, not the plate and Sancho (`--fit`, for screenshots).
    pub fit: bool,
    /// With `sample`: turn the view for this many seconds, print the frame times and close
    /// (`--spin`, for measuring).
    pub spin: Option<f64>,
    /// Open command search at start with this typed (`--search`, for screenshots and checks).
    pub search: Option<String>,
    /// With `sample`: start on this environment's tab (`--tab`).
    pub tab: Option<Env>,
    /// Open "Start something new" at this step (1 to 9) with a sample dresser's answers filled in
    /// before it (`--quest`, for screenshots and reviews).
    pub quest: Option<usize>,
    /// Open the Design workspace with the Findings panel showing the golden dresser's findings:
    /// `Some(true)` with its five seeded faults, `Some(false)` without (`--findings`, for
    /// screenshots and reviews).
    pub findings: Option<bool>,
    /// Open "My workshop" at this step (1 to 3) (`--workshop`, for screenshots and reviews).
    pub workshop: Option<usize>,
    /// Open a sample project's end-of-project offer over the Design workspace (`--finish`).
    pub finish: bool,
    /// With `--workshop` or `--quest`: also open the "when can you use it?" form on a tool
    /// (`--when`, for screenshots and reviews).
    pub when: bool,
    /// With `--quest`: a size typed in feet and inches on the sizes step, not yet confirmed
    /// (`--typed`, for screenshots and reviews).
    pub typed: bool,
    /// Start in Direct mode, whatever was saved (`--direct`, for screenshots and reviews).
    pub direct: bool,
    /// Open an empty design, as a new project's first moment (`--blank`).
    pub blank: bool,
    /// Open doc 08's dresser frame (18 pine parts) on the Stock & Cut tab (`--frame`, for
    /// screenshots and reviews).
    pub frame: bool,
    /// With `blank`: an unsaved project measured in inches (`--inches`, for screenshots).
    pub inches: bool,
    /// With `blank`: a side and a shelf against it, to let one into the other (`--shelf`, for
    /// screenshots of joinery, doc 21).
    pub shelf: bool,
    /// With `shelf`: that joint made between them ("dowels", "screws", "pockets", "cams"; `--joint`,
    /// for screenshots of what a joint takes).
    pub joint: Option<String>,
    /// With `blank`: the ribbon group whose menu is open at the start ("join"; `--menu`, for
    /// screenshots of the joint menu). Opened once; it closes as any menu does.
    pub menu: Option<String>,
    /// With `blank`: take the journey's first steps with their answers as given (1: the outline,
    /// 2: the outline made solid) (`--journey N`).
    pub journey: usize,
    /// With `blank`: open this tool's task panel (`--tool outline|solid`).
    pub tool: Option<tools::Tool>,
    /// With `tool`: the panel draws on this side of the part (`--on front`).
    pub on: Option<design::Side>,
    /// With `journey` 2: make the outline this many mm high (`--high MM`), not a board's
    /// thickness, so its sides are worth drawing on.
    pub high: Option<f64>,
    /// With `frame`: make this many of it (`--copies N`).
    pub copies: Option<u32>,
    /// With `frame`: cut with the workshop's saw of this name (`--saw NAME`).
    pub saw: Option<String>,
    /// With `frame`: show "We've cut it" asked, before the yes (`--cutting`, for screenshots;
    /// the workshop is not changed).
    pub cutting: bool,
    /// Roll the timeline back to keep its first n steps (`--roll N`, for screenshots).
    pub roll: Option<usize>,
    /// Show the marking menu open on the part's edge, corner or face, or on empty space, as a
    /// right-click there would (`--marking edge|corner|face|space`, for screenshots).
    pub marking: Option<String>,
    /// Start with the browser shown (`--browser`).
    pub browser: bool,
    /// Start with the overall sizes drawn (`--sizes`).
    pub sizes: bool,
}

/// What `--spin` measured: the time of each frame (egui's input time), once the view has settled.
#[derive(Default)]
struct Spin {
    times: Vec<f64>,
    reported: bool,
}

impl Spin {
    /// `"N frames in S s: mean X ms, median Y ms, p95 Z ms (F FPS)"` over the intervals.
    fn report(&self) -> String {
        let mut gaps: Vec<f64> = self
            .times
            .windows(2)
            .map(|w| (w[1] - w[0]) * 1000.0)
            .collect();
        if gaps.is_empty() {
            return "no frames measured".into();
        }
        gaps.sort_by(f64::total_cmp);
        let n = gaps.len();
        let mean = gaps.iter().sum::<f64>() / n as f64;
        let at = |q: f64| {
            gaps.get(((n as f64 - 1.0) * q).round() as usize)
                .copied()
                .unwrap_or(mean)
        };
        let span =
            self.times.last().copied().unwrap_or(0.0) - self.times.first().copied().unwrap_or(0.0);
        format!(
            "{n} frames in {span:.1} s: mean {mean:.1} ms, median {:.1} ms, p95 {:.1} ms ({:.0} FPS)",
            at(0.5),
            at(0.95),
            1000.0 / mean
        )
    }
}

/// Which screen the window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Home,
    /// "Start something new".
    Quest,
    Design,
    /// "My workshop": the walkthrough for the global tools and materials.
    Workshop,
}

/// The app.
pub struct MakerApp {
    launch: Launch,
    look: Look,
    applied: Option<Look>,
    recents: Vec<Recent>,
    keep_going: Option<(String, String)>,
    sancho_says: String,
    frames: u32,
    first_frame: Option<Duration>,
    adapter: Option<String>,
    settings_open: bool,
    help_open: bool,
    notice: Option<(String, f64)>,
    maximize_at: Option<f64>,
    icons: icons::Icons,
    shot_done: std::sync::Arc<std::sync::atomic::AtomicBool>,
    render_state: Option<eframe::egui_wgpu::RenderState>,
    screen: Screen,
    design: Option<design::Design>,
    /// The open design's project file, once it has one (saved or opened).
    project: Option<project_file::Project>,
    /// The folder projects are saved in and listed from.
    projects_dir: std::path::PathBuf,
    /// The project files in that folder, newest first: the opening screen's rows.
    listed: Vec<project_file::Listed>,
    /// The Quest in progress ("Start something new").
    quest: Option<quest_screen::NewProject>,
    /// Sancho's Findings panel, when shown (doc 07 section 7.4).
    findings: Option<findings_panel::FindingsPanel>,
    /// "My workshop", when open (D30).
    workshop: Option<workshop_screen::WorkshopEdit>,
    /// The screen "My workshop" goes back to.
    workshop_from: Screen,
    /// How many tools and material lines the workshop holds, for the opening screen.
    workshop_counts: Option<(usize, usize)>,
    /// The end-of-project offer, when open: the project's local materials and tools.
    finishing: Option<workshop_screen::Leftovers>,
    spin: Spin,
    /// The environment tab in front.
    env: Env,
    /// Lengths in millimetres or inches.
    units: Units,
    /// Guided (the Project rail and the step strip) or Direct (doc 19 S4). Guided is the default;
    /// Direct is chosen, and remembered.
    guided: bool,
    /// Whether the step strip is open, or folded to one line (S10.10).
    steps_shown: bool,
    /// The open task panel, if any (doc 19 S2.4).
    task: Option<tools::TaskPanel>,
    /// Stock & Cut for the open design: its parts, the stock, the cut plan (doc 08).
    cut: Option<stock_cut::StockCut>,
    /// The steps' log of a design that is not a project yet (which design, the lines): it goes
    /// into the project when it is saved (doc 19 S5.4).
    steps_pending: (u64, Vec<u8>),
    /// The stage whose skip cost the strip is saying now (S10.11): told once the step moves on.
    telling: Option<journey::Stage>,
    /// Whether the open marking menu is about a part (else empty space).
    /// What the last right-click on the canvas was on: the marking menu's set (S6.3).
    marking: design::Under,
    /// Whether the browser is shown (S2.1).
    browser: bool,
    /// Whether the design's overall sizes are drawn on the canvas (S3.14).
    show_sizes: bool,
    /// The browser's sizes (name, value, note), and the design edit they were read at.
    browser_sizes: (u64, Vec<(String, String, String)>),
    /// Command search (Ctrl+K).
    search: shell::Search,
    /// SolidCraft's examples (name, one line).
    examples: Vec<(&'static str, &'static str)>,
    /// Every command, for search.
    commands: Vec<Command>,
}

/// Frames drawn before `--screenshot` takes its picture, so layout and icons have settled.
const SCREENSHOT_AFTER_FRAMES: u32 = 12;

impl MakerApp {
    /// Builds the app from eframe's creation context.
    pub fn new(cc: &eframe::CreationContext<'_>, launch: Launch) -> Self {
        let look = launch.look.unwrap_or_else(|| {
            cc.storage
                .and_then(|s| s.get_string(LOOK_KEY))
                .and_then(|k| Look::from_key(&k))
                .unwrap_or(Look::Daydream)
        });
        let adapter = cc.wgpu_render_state.as_ref().map(|rs| {
            let info = rs.adapter.get_info();
            format!("{} \u{b7} {:?}", info.name, info.backend)
        });
        let units = cc
            .storage
            .and_then(|s| s.get_string(UNITS_KEY))
            .and_then(|k| Units::from_key(&k))
            .unwrap_or(Units::Mm);
        let saved = |key: &str| cc.storage.and_then(|s| s.get_string(key));
        let guided = !launch.direct && saved(MODE_KEY).as_deref() != Some("direct");
        let steps_shown = saved(STEPS_KEY).as_deref() != Some("hidden");
        let examples = design::examples();
        let commands = commands::all(&examples);
        let mut app = Self {
            look,
            applied: None,
            recents: Vec::new(),
            keep_going: None,
            sancho_says: "Hi, I'm Sancho! Tell me what you want to make, and we'll work out how \
                          to build it with what you have."
                .into(),
            frames: 0,
            first_frame: None,
            adapter,
            settings_open: false,
            help_open: false,
            notice: None,
            maximize_at: None,
            icons: icons::Icons::default(),
            shot_done: Default::default(),
            render_state: cc.wgpu_render_state.clone(),
            screen: Screen::Home,
            design: None,
            project: None,
            projects_dir: project_file::folder(),
            listed: Vec::new(),
            quest: None,
            findings: None,
            workshop: None,
            workshop_from: Screen::Home,
            workshop_counts: None,
            finishing: None,
            spin: Spin::default(),
            env: Env::Design,
            units,
            guided,
            steps_shown,
            task: None,
            cut: None,
            steps_pending: (0, Vec::new()),
            telling: None,
            marking: design::Under::Space,
            browser: launch.browser,
            show_sizes: launch.sizes,
            browser_sizes: (0, Vec::new()),
            search: shell::Search::default(),
            examples,
            commands,
            launch,
        };
        if app.launch.demo {
            app.load_demo();
        } else {
            app.refresh_projects();
            app.refresh_workshop_counts();
        }
        if app.launch.sample {
            app.open_example(0, 0.0);
            if app.launch.fit {
                if let Some(design) = app.design.as_mut() {
                    design.fit_view();
                }
            }
            if let Some(tab) = app.launch.tab {
                app.env = tab;
            }
        }
        if let Some(faulted) = app.launch.findings {
            if app.design.is_none() {
                app.open_example(0, 0.0);
            }
            if app.design.is_some() {
                app.env = Env::Design;
                let mut panel = findings_panel::FindingsPanel::golden(faulted);
                // A screenshot shows one derivation open.
                panel.open_why_for("structure.screw_through");
                app.findings = Some(panel);
            }
        }
        if let Some(step) = app.launch.workshop {
            if let Some(e) = app.open_workshop(step.saturating_sub(1)) {
                eprintln!("makercad: {e}");
            }
            if app.launch.when {
                // The form on the first tool that is only there some days, else the first tool.
                if let Some(edit) = app.workshop.as_mut() {
                    let id = edit
                        .tools()
                        .iter()
                        .find(|t| !t.when.is_plain())
                        .or(edit.tools().first())
                        .map(|t| t.id);
                    if let Some(id) = id {
                        edit.edit_when(id);
                    }
                }
            }
        }
        if app.launch.finish {
            app.sample_finish();
        }
        if let Some(step) = app.launch.quest {
            let mut quest = app.new_quest();
            quest.fill_sample();
            if app.launch.when {
                quest.fill_days_sample();
            }
            if app.launch.typed {
                quest.fill_typed_sample();
            }
            quest.go_to(step.saturating_sub(1));
            app.quest = Some(quest);
            app.screen = Screen::Quest;
        }
        if let Some(text) = app.launch.search.clone() {
            app.search.open_with(&text);
        }
        if app.launch.frame {
            match design::Design::from_script("Dresser frame", &stock_cut::frame_script()) {
                Ok(mut design) => {
                    design.about = Some("The carcass frame of doc 08's dresser".into());
                    app.design = Some(design);
                    // Doc 08's example is in inches: an unsaved project that measures in them,
                    // so the app's own default is left as it is.
                    app.project = project_file::Project::new("Dresser frame", "doc 08 section 8.4")
                        .ok()
                        .map(|mut project| {
                            project.set_units(mk_units::system::System::Imperial);
                            // A sample budget, so the page shows the cost against one.
                            project.intent.budget = Some(mk_project::project::Budget {
                                cap_minor: 5000,
                                currency: "USD".into(),
                                spend_only_if_needed: false,
                            });
                            // `--copies N`: a plan for that many frames, as "How many?" makes;
                            // `--saw NAME`: cut with that saw, as "Cut with" does.
                            if app.launch.copies.is_some() || app.launch.saw.is_some() {
                                let mut plan = serde_json::json!({ "version": 1 });
                                if let Some(n) = app.launch.copies {
                                    plan["copies"] = n.into();
                                }
                                if let Some(saw) = &app.launch.saw {
                                    plan["saw"] = saw.as_str().into();
                                }
                                put_entry(
                                    &mut project,
                                    stock_cut::PLAN_ENTRY,
                                    plan.to_string().into_bytes(),
                                );
                            }
                            project
                        });
                    app.screen = Screen::Design;
                    app.env = Env::Stock;
                }
                Err(e) => eprintln!("makercad: --frame did not build: {e}"),
            }
        }
        if app.launch.blank {
            app.open_blank();
            if app.launch.inches {
                app.project =
                    project_file::Project::new("Spice rack", "")
                        .ok()
                        .map(|mut project| {
                            project.set_units(mk_units::system::System::Imperial);
                            project
                        });
            }
            let system = app.units_now().system();
            let (w, d, h) = tools::defaults(system);
            if let Some(design) = app.design.as_mut() {
                let mut steps = Vec::new();
                if app.launch.shelf {
                    steps.push(design.draw_outline((0.0, 0.0), 18.0, 300.0));
                    steps.push(design.make_solid(400.0));
                    let up = design::Plane::level(200.0);
                    steps.push(design.draw_outline_at((209.0, 0.0), 400.0, 300.0, &up));
                    steps.push(design.make_solid_as(18.0, design::Pull::NewPart));
                    let boxes = design.part_boxes();
                    if let (Some(joint), [side, shelf, ..]) =
                        (app.launch.joint.as_deref(), boxes.as_slice())
                    {
                        let (inner, outer) = (shelf.name.as_str(), side.name.as_str());
                        steps.push(match joint {
                            "dowels" => design.dowels(inner, outer, 8.0, 30.0),
                            "screws" => design.screws(inner, outer, &design::WOOD_SCREWS[1], 45.0),
                            "pockets" => design.pocket_screws(inner, outer, 32.0),
                            "cams" => design.cam_locks(inner, outer, design::CAM_FROM_END),
                            other => {
                                Err(format!("--joint {other}: dowels, screws, pockets or cams"))
                            }
                        });
                    }
                } else if app.launch.journey >= 1 {
                    steps.push(design.draw_outline((0.0, 0.0), w, d));
                }
                if app.launch.journey >= 2 && !app.launch.shelf {
                    steps.push(design.make_solid(app.launch.high.unwrap_or(h)));
                }
                for e in steps.into_iter().filter_map(Result::err) {
                    eprintln!("makercad: --journey: {e}");
                }
                if app.launch.fit {
                    design.fit_view();
                }
            }
            if let Some(tool) = app.launch.tool {
                app.run(Act::OpenTool(tool), 0.0);
                if let Some(task) = app.task.as_mut() {
                    task.draw_on(app.launch.on);
                }
            }
            // A blank design opens on the tab asked for too (`--joint dowels --tab stock`).
            if let Some(tab) = app.launch.tab.filter(|_| app.design.is_some()) {
                app.env = tab;
            }
        }
        if let Some(keep) = app.launch.roll {
            app.run(Act::RollTo(Some(keep)), 0.0);
        }
        app
    }

    /// Opens SolidCraft's example number `index` in the Design workspace.
    fn open_example(&mut self, index: usize, now: f64) {
        let name = self.examples.get(index).map_or("the example", |e| e.0);
        match design::Design::example(index) {
            Ok(d) => {
                self.design = Some(d);
                // An example is not a project until it is saved.
                self.project = None;
                self.screen = Screen::Design;
                self.env = Env::Design;
            }
            Err(e) => self.notice = Some((format!("{name} did not build: {e}"), now + 8.0)),
        }
    }

    /// Reads the projects folder again and makes the opening screen's rows from it.
    fn refresh_projects(&mut self) {
        self.listed = project_file::list(&self.projects_dir);
        let now = std::time::SystemTime::now();
        self.recents = self
            .listed
            .iter()
            .map(|l| Recent {
                name: project_file::stem(&l.file).to_string(),
                done: 0,
                under_way: false,
                when: saved_when(l.modified, now),
                chip: "saved".into(),
                chip_kind: ChipKind::Neutral,
            })
            .collect();
        self.keep_going = self.recents.first().map(|r| {
            (
                r.name.clone(),
                format!("Last {}. Open it to carry on where you left off.", r.when),
            )
        });
    }

    /// The units lengths are shown in now: the open project's own measuring system (D34), or
    /// the default for new projects when none is open or the project has not said.
    fn units_now(&self) -> Units {
        self.project
            .as_ref()
            .and_then(project_file::Project::units)
            .map_or(self.units, Units::from_system)
    }

    /// Works Stock & Cut out again when the design (or the stock) has changed since: the parts
    /// by SolidCraft's measure, the workshop's lines (its file is read, never made here) and the
    /// project's own, and what was chosen before (this session's, else the project's kept plan).
    fn refresh_cut(&mut self) {
        // In the project's measuring system: changing it lays the plan out again.
        let rules = stock_cut::Rules::for_system(self.units_now().system());
        let Some(design) = self.design.as_mut() else {
            self.cut = None;
            return;
        };
        let stamp = design.edits();
        let id = design.id();
        // The kerf is the chosen saw's, when one was chosen; the rest are the project's.
        let fresh = |c: &stock_cut::StockCut| {
            let kerf_mm = c.saw.as_ref().map_or(rules.kerf_mm, |s| s.kerf_mm);
            c.stamp == stamp && c.rules == stock_cut::Rules { kerf_mm, ..rules }
        };
        if self.cut.as_ref().is_some_and(fresh) {
            return;
        }
        // Another design starts from its own project's plan, not this one's choices.
        if self.cut.as_ref().is_some_and(|c| c.design != id) {
            self.cut = None;
        }
        let parts = design.parts();
        let library = quest_screen::library_path()
            .filter(|path| path.exists())
            .and_then(|path| mk_inventory::library::Library::open(&path).ok());
        let workshop = library
            .as_ref()
            .and_then(|library| library.materials().ok())
            .unwrap_or_default();
        let saws = library
            .as_ref()
            .and_then(|library| library.tools().ok())
            .map(|tools| stock_cut::saws(&tools))
            .unwrap_or_default();
        let entry = |name: &str| {
            self.project.as_ref().and_then(|p| {
                p.others
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, bytes)| bytes.clone())
            })
        };
        let own: Vec<(String, u32)> = entry(quest_screen::INVENTORY_ENTRY)
            .map(|bytes| {
                workshop_screen::local_materials(&bytes)
                    .into_iter()
                    .map(|l| (l.said, l.qty))
                    .collect()
            })
            .unwrap_or_default();
        let (choices, kept, ordered, copies, saw, done) = match self.cut.take() {
            Some(before) => (
                before.choices,
                before.kept,
                before.ordered,
                before.copies,
                before.saw.map(|s| s.label),
                before.done,
            ),
            None => match entry(stock_cut::PLAN_ENTRY) {
                Some(bytes) => {
                    let kept = stock_cut::read_plan(&bytes);
                    (
                        kept.choices,
                        Some(kept.names),
                        kept.ordered,
                        kept.copies,
                        kept.saw,
                        kept.cut,
                    )
                }
                None => (Default::default(), None, Default::default(), 1, None, None),
            },
        };
        // The saw chosen before, while the workshop still has it.
        let saw = saw.and_then(|label| saws.iter().find(|s| s.label == label).cloned());
        let sources = stock_cut::sources(&workshop, &own);
        let mut cut = stock_cut::StockCut::new(stamp, parts, sources, choices, kept, rules);
        cut.design = id;
        cut.ordered = ordered;
        cut.saws = saws;
        cut.hardware = design.hardware();
        cut.joints = design.joints().into_iter().cloned().collect();
        if saw.is_some() {
            cut.cut_with(saw);
        }
        if copies > 1 {
            cut.set_copies(copies);
        }
        cut.done = done;
        cut.confirming = self.launch.cutting && cut.done.is_none();
        self.cut = Some(cut);
    }

    /// "Print the cut list": the plan as a PDF (`cut_pdf`) beside the projects, named for the
    /// project, opened in the computer's own PDF viewer to print. Returns what to tell the person.
    fn print_cut(&mut self) -> String {
        let Some(cut) = self.cut.as_ref() else {
            return "There is no cut plan to print.".into();
        };
        let name = self
            .design
            .as_ref()
            .map_or_else(|| "Project".to_string(), |d| d.name.clone());
        let pdf = cut_pdf::cut_list_pdf(cut, &name, &shell::today());
        let file: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || " -_".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let path = self
            .projects_dir
            .join(format!("{} cut list.pdf", file.trim()));
        let written =
            std::fs::create_dir_all(&self.projects_dir).and_then(|()| std::fs::write(&path, pdf));
        if let Err(e) = written {
            return format!("The cut list was not saved: {e}");
        }
        let shown = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        match open_file(&path) {
            Ok(()) => {
                format!("The cut list is open to print, and saved as {shown} with your projects.")
            }
            Err(_) => format!("The cut list is saved as {shown} with your projects."),
        }
    }

    /// "Yes, we've cut it": every board and sheet the plan cuts from comes off its workshop line
    /// (a line used up is no longer on hand, its prices kept), each offcut kept goes on as a line
    /// of its own, and the plan keeps the day and what was done, so the page says so rather than
    /// laying the cuts out from what is left. Returns what to tell the person.
    fn cut_done(&mut self) -> String {
        let Some(cut) = self.cut.as_ref() else {
            return "There is no cut plan.".into();
        };
        let after = stock_cut::after_cut(&cut.plan, &cut.sources, cut.rules.system);
        let Some(path) = quest_screen::library_path().filter(|path| path.exists()) else {
            return "There is no workshop to change: add your stock in My workshop first.".into();
        };
        let changed = mk_inventory::library::Library::open(&path).and_then(|library| {
            for &(id, left) in &after.left {
                library.set_qty(id, left)?;
                if left == 0 {
                    library.set_on_hand(id, false)?;
                }
            }
            for line in &after.offcuts {
                let m = library.add_material(&line.said)?;
                if !line.kind_name.is_empty() {
                    library.set_kind(m.id, &line.kind_name)?;
                }
            }
            Ok(())
        });
        if let Err(e) = changed {
            return format!("Your workshop was not changed as it should be: {e}");
        }
        let done = stock_cut::Cutting {
            on: shell::today(),
            boards: after.boards,
            sheets: after.sheets,
            own: after.own,
            offcuts: after.offcuts.iter().map(|l| l.said.clone()).collect(),
        };
        let said = stock_cut::done_words(&done);
        let bytes = self.cut.as_mut().map(|cut| {
            cut.done = Some(done);
            cut.confirming = false;
            cut.keep()
        });
        if let (Some(bytes), Some(project)) = (bytes, self.project.as_mut()) {
            put_entry(project, stock_cut::PLAN_ENTRY, bytes);
        }
        self.refresh_workshop_counts();
        said
    }

    /// "Bought" on the shopping list's thing `index`: it joins the workshop as a stock line with
    /// its kind and its price (dated today), comes off "on order", and the cuts are laid out
    /// again with it. Returns what to tell the person.
    fn bought(&mut self, index: usize) -> String {
        let Some(cut) = self.cut.as_ref() else {
            return "There is no shopping list.".into();
        };
        let Some(buy) = cut.plan.buy.get(index).cloned() else {
            return "That is no longer on the list.".into();
        };
        let Some(line) = stock_cut::bought_line(&buy, &cut.sources) else {
            return "Add it in My workshop: its size has no lumber name to write it with.".into();
        };
        let Some(path) = quest_screen::library_path() else {
            return "There is no folder for the workshop.".into();
        };
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let today = shell::today();
        let added = mk_inventory::library::Library::open(&path).and_then(|library| {
            let m = library.add_material(&line.said)?;
            library.set_kind(m.id, &line.kind_name)?;
            if let Some(each) = &line.each {
                library.add_price(m.id, each.amount, &each.currency, "", &today)?;
            }
            Ok(m)
        });
        match added {
            Ok(_) => {
                if let Some(cut) = self.cut.as_mut() {
                    cut.ordered.remove(&buy.what);
                    // The stock changed: the plan is laid out again on the next frame.
                    cut.stamp = 0;
                }
                self.refresh_workshop_counts();
                format!(
                    "\u{201c}{}\u{201d} is in your workshop now, and the cuts use it.",
                    line.said
                )
            }
            Err(e) => format!("Not added: {e}"),
        }
    }

    /// The open design's steps' log: the project's, else what this session has for the design.
    fn steps_log(&self) -> Vec<u8> {
        if let Some(project) = self.project.as_ref() {
            return project
                .others
                .iter()
                .find(|(n, _)| n == journey::STEPS_ENTRY)
                .map(|(_, b)| b.clone())
                .unwrap_or_default();
        }
        let id = self.design.as_ref().map(design::Design::id);
        match id {
            Some(id) if id == self.steps_pending.0 => self.steps_pending.1.clone(),
            _ => Vec::new(),
        }
    }

    /// Adds a line to the steps' log ("skipped" or "told" a stage, dated today).
    fn log_step(&mut self, what: &str, stage: journey::Stage) {
        let line = journey::step_line(what, stage, &shell::today());
        if let Some(project) = self.project.as_mut() {
            match project
                .others
                .iter_mut()
                .find(|(n, _)| n == journey::STEPS_ENTRY)
            {
                Some((_, bytes)) => bytes.extend_from_slice(line.as_bytes()),
                None => project
                    .others
                    .push((journey::STEPS_ENTRY.to_string(), line.into_bytes())),
            }
            return;
        }
        let Some(id) = self.design.as_ref().map(design::Design::id) else {
            return;
        };
        if self.steps_pending.0 != id {
            self.steps_pending = (id, Vec::new());
        }
        self.steps_pending.1.extend_from_slice(line.as_bytes());
    }

    /// "Keep this cut plan": the plan goes into the project (written on its next save), and the
    /// strip's "Lay out the cuts" step is done. Returns what to tell the person.
    fn keep_cut(&mut self) -> String {
        let Some(cut) = self.cut.as_mut() else {
            return "There is no cut plan to keep.".into();
        };
        let bytes = cut.keep();
        match self.project.as_mut() {
            Some(project) => {
                put_entry(project, stock_cut::PLAN_ENTRY, bytes);
                "Cut plan kept. Save (Ctrl+S) writes it into the project file.".into()
            }
            None => "Cut plan kept. Saving makes this a project, with the plan in it.".into(),
        }
    }

    /// Saves the open design as a project file (Ctrl+S); its first save makes the project.
    /// Returns what to tell the person.
    fn save_project(&mut self) -> String {
        let Some(design) = self.design.as_ref() else {
            return "Open a design first (Examples), then save it as a project.".into();
        };
        let bytes = match design.design_bytes() {
            Ok(bytes) => bytes,
            Err(e) => return format!("Not saved: the design could not be written ({e})."),
        };
        if self.project.is_none() {
            match project_file::Project::new(&design.name, design.about.as_deref().unwrap_or("")) {
                Ok(mut project) => {
                    // A new project measures in what new projects start from.
                    project.set_units(self.units.system());
                    self.project = Some(project);
                }
                Err(e) => return format!("Not saved: {e}"),
            }
        }
        // A steps' log kept before the project existed goes into it now.
        let id = self.design.as_ref().map(design::Design::id);
        if let (Some(project), Some(id)) = (self.project.as_mut(), id) {
            if self.steps_pending.0 == id && !self.steps_pending.1.is_empty() {
                let lines = std::mem::take(&mut self.steps_pending.1);
                put_entry(project, journey::STEPS_ENTRY, lines);
            }
        }
        // A cut plan kept before the project existed goes into it now.
        if let (Some(cut), Some(project)) = (self.cut.as_ref(), self.project.as_mut()) {
            if cut.is_kept() {
                let kept = stock_cut::plan_json(
                    &cut.plan,
                    &cut.sources,
                    &cut.choices,
                    &cut.ordered,
                    cut.copies,
                    cut.saw.as_ref(),
                    cut.done.as_ref(),
                );
                put_entry(project, stock_cut::PLAN_ENTRY, kept);
            }
        }
        // Where it goes: kept while one is said, and taken out when it has no fixed space.
        if let (Some(design), Some(project)) = (self.design.as_ref(), self.project.as_mut()) {
            match design.space {
                Some(s) => put_entry(project, space::SPACE_ENTRY, space::space_json(&s)),
                None => project.others.retain(|(n, _)| n != space::SPACE_ENTRY),
            }
            // The joints' instructions: those built, kept with the design (doc 21 §21.4).
            let joints: Vec<design::JointNote> = design.joints().into_iter().cloned().collect();
            if joints.is_empty() {
                project.others.retain(|(n, _)| n != design::JOINTS_ENTRY);
            } else {
                put_entry(project, design::JOINTS_ENTRY, design::joints_json(&joints));
            }
        }
        let Some(project) = self.project.as_ref() else {
            return "Not saved.".into();
        };
        let result = project.save(&self.projects_dir, &bytes);
        let file = project.file.clone();
        self.refresh_projects();
        match result {
            Ok(path) => format!(
                "Saved {file} in {}",
                path.parent().unwrap_or(&path).display()
            ),
            Err(e) => format!("Not saved: {e}"),
        }
    }

    /// Opens the project file listed at `index` in the Design workspace. Returns what to tell
    /// the person.
    fn open_project(&mut self, index: usize) -> String {
        let Some(listed) = self.listed.get(index).cloned() else {
            return "That project is no longer in the folder.".into();
        };
        let loaded = match project_file::open(&self.projects_dir, &listed.file) {
            Ok(loaded) => loaded,
            Err(e) => return format!("{} did not open: {e}", listed.file),
        };
        let name = loaded.project.intent.name.clone();
        match design::Design::from_design_bytes(&name, &loaded.design) {
            Ok(mut d) => {
                d.about = Some(loaded.project.intent.goal.clone());
                d.space = loaded
                    .project
                    .others
                    .iter()
                    .find(|(n, _)| n == space::SPACE_ENTRY)
                    .and_then(|(_, bytes)| space::read_space(bytes));
                d.joint_notes = loaded
                    .project
                    .others
                    .iter()
                    .find(|(n, _)| n == design::JOINTS_ENTRY)
                    .map(|(_, bytes)| design::read_joints(bytes))
                    .unwrap_or_default();
                self.design = Some(d);
                self.project = Some(loaded.project);
                self.screen = Screen::Design;
                self.env = Env::Design;
                let mut text = if loaded.recovered {
                    format!(
                        "{} was damaged, so its recovery copy (the save before) opened.",
                        listed.file
                    )
                } else {
                    format!("Opened {}.", listed.file)
                };
                if loaded.changed_outside > 0 {
                    text.push_str(&format!(
                        " {} of its parts changed outside MakerCAD since it was saved.",
                        loaded.changed_outside
                    ));
                }
                text
            }
            Err(e) => format!("{}: its design did not open ({e})", listed.file),
        }
    }

    /// Carries out what the person asked for: a button, a menu, a search result or a shortcut.
    fn run(&mut self, act: Act, now: f64) {
        let mut say = |text: String, seconds: f64| self.notice = Some((text, now + seconds));
        match act {
            Act::Home => self.screen = Screen::Home,
            Act::OpenExample(i) => self.open_example(i, now),
            // Ctrl+K again closes it.
            Act::Search if self.search.open => self.search.open = false,
            Act::Search => self.search.open(),
            Act::Settings => self.settings_open = true,
            Act::About => self.help_open = true,
            Act::Save => {
                let text = self.save_project();
                self.notice = Some((text, now + 6.0));
            }
            // The browser, and the findings panel, count against the panel budget with the rail:
            // two at most (S2.3), so opening one closes the other while the rail is shown.
            Act::ShowSizes => self.show_sizes = !self.show_sizes,
            Act::Browser => {
                self.browser = !self.browser;
                if self.browser && self.guided {
                    self.findings = None;
                }
            }
            Act::ShowBody(i, shown) => {
                if let Some(d) = self.design.as_mut() {
                    if let Some(name) = d.bodies().get(i).map(|b| b.name.clone()) {
                        if let Err(e) = d.show_body(&name, shown) {
                            self.notice = Some((e, now + 5.0));
                        }
                    }
                }
            }
            Act::Findings => {
                if self.guided {
                    self.browser = false;
                }
                if self.design.is_some() {
                    self.env = Env::Design;
                    self.screen = Screen::Design;
                    self.findings = match self.findings {
                        Some(_) => None,
                        None => Some(findings_panel::FindingsPanel::golden(true)),
                    };
                }
            }
            Act::Workshop => {
                if let Some(e) = self.open_workshop(0) {
                    self.notice = Some((e, now + 8.0));
                }
            }
            Act::FinishProject => {
                let own = self
                    .project
                    .as_ref()
                    .and_then(|p| {
                        p.others
                            .iter()
                            .find(|(name, _)| name == quest_screen::INVENTORY_ENTRY)
                    })
                    .map(|(_, bytes)| workshop_screen::Leftovers::from_inventory(bytes));
                match own {
                    None => {
                        self.notice = Some((
                            "Open or make a project first: finishing is something a project does."
                                .into(),
                            now + 6.0,
                        ))
                    }
                    Some(left) if left.is_empty() => {
                        self.notice = Some((
                            "This project has no materials or tools of its own left to offer."
                                .into(),
                            now + 6.0,
                        ))
                    }
                    Some(left) => self.finishing = Some(left),
                }
            }
            Act::SetLook(look) => self.look = look,
            // The switch never asks, never warns and loses nothing (doc 19 S4.6).
            Act::SetGuided(guided) => self.guided = guided,
            Act::ShowSteps(shown) => {
                self.steps_shown = shown;
                self.guided = true;
            }
            Act::GoToStage(stage) => {
                // A drawn stage is changed in place (doc 19 S10.4): its sizes panel opens.
                let drawn = matches!(stage, journey::Stage::Sketch | journey::Stage::Model)
                    && self
                        .design
                        .as_ref()
                        .is_some_and(design::Design::has_outline);
                let has_part = self.design.as_ref().is_some_and(design::Design::has_body);
                if drawn {
                    self.run(Act::OpenTool(tools::Tool::Sizes), now);
                } else if stage == journey::Stage::Intent {
                    // Asked over the canvas (S10.1), done, skipped or not yet.
                    self.run(Act::OpenTool(tools::Tool::Intent), now);
                } else if stage == journey::Stage::Space {
                    // Asked over the canvas: the space is drawn round the part.
                    self.run(Act::OpenTool(tools::Tool::Space), now);
                } else if stage == journey::Stage::Material && has_part {
                    self.run(Act::OpenTool(tools::Tool::Material), now);
                } else if let Some(env) = stage.place() {
                    self.run(Act::Tab(env), now);
                }
            }
            Act::OpenTool(tool) => {
                let system = self.units_now().system();
                if let Some(design) = self.design.as_mut() {
                    let panel = match tool {
                        tools::Tool::Sizes => {
                            Some(tools::TaskPanel::sizes(&design.sizes(), system))
                        }
                        tools::Tool::Hole => {
                            design.top().map(|top| tools::TaskPanel::hole(top, system))
                        }
                        tools::Tool::Round => {
                            design.top().map(|top| tools::TaskPanel::round(top, system))
                        }
                        tools::Tool::Bevel => {
                            design.top().map(|top| tools::TaskPanel::bevel(top, system))
                        }
                        tools::Tool::LetIn => {
                            let parts = design.part_boxes();
                            (parts.len() > 1).then(|| tools::TaskPanel::let_in(parts, system))
                        }
                        tools::Tool::Dowels => {
                            let parts = design.part_boxes();
                            (parts.len() > 1).then(|| tools::TaskPanel::dowels(parts, system))
                        }
                        tools::Tool::Screws => {
                            let parts = design.part_boxes();
                            (parts.len() > 1).then(|| tools::TaskPanel::screws(parts, system))
                        }
                        tools::Tool::Pockets => {
                            let parts = design.part_boxes();
                            (parts.len() > 1).then(|| tools::TaskPanel::pockets(parts, system))
                        }
                        tools::Tool::Cams => {
                            let parts = design.part_boxes();
                            (parts.len() > 1).then(|| tools::TaskPanel::cams(parts, system))
                        }
                        tools::Tool::Space => Some(tools::TaskPanel::space(
                            design.space,
                            design.extent(),
                            system,
                        )),
                        tools::Tool::Material => design.top().map(|top| {
                            let weighed = design.weigh();
                            tools::TaskPanel::material(
                                top,
                                weighed.as_ref().map(|w| w.volume_mm3),
                                weighed.as_ref().map_or("", |w| w.material.as_str()),
                                system,
                            )
                        }),
                        tools::Tool::Intent => {
                            let goal = design.about.clone().unwrap_or_default();
                            Some(tools::TaskPanel::intent(&design.name, &goal, system))
                        }
                        tools::Tool::Outline
                        | tools::Tool::Circle
                        | tools::Tool::Shape
                        | tools::Tool::Solid => {
                            let top = design.top();
                            Some(
                                tools::TaskPanel::new(tool, system)
                                    .with_part(top, design.drawn_on_part()),
                            )
                        }
                    };
                    match panel {
                        Some(mut panel) => {
                            if panel.joins() {
                                panel.workshop = workshop_tools();
                            }
                            self.task = Some(panel);
                            self.env = Env::Design;
                            self.screen = Screen::Design;
                        }
                        None => {
                            let what = match tool {
                                tools::Tool::Hole => "A hole goes into a part",
                                tools::Tool::Material => "Saying what it's made of needs a part",
                                tools::Tool::Bevel => "Bevelling needs a part",
                                tools::Tool::LetIn => "A dado or a rabbet needs two parts",
                                tools::Tool::Dowels => "Dowels need two parts",
                                tools::Tool::Screws => "Screws need two parts",
                                tools::Tool::Pockets => "Pocket screws need two parts",
                                tools::Tool::Cams => "Cam locks need two parts",
                                _ => "Rounding over needs a part",
                            };
                            self.notice = Some((
                                format!("{what}: draw the outline and make it solid first."),
                                now + 6.0,
                            ));
                        }
                    }
                } else {
                    self.notice = Some((
                        "The tools work on a design: start a project or open an example first."
                            .into(),
                        now + 6.0,
                    ));
                }
            }
            // The marking menu on an edge or a corner: "Round over" or "Bevel" with what was under
            // the pointer picked.
            Act::OnEdge(tool, _) | Act::OnCorner(tool, _) => {
                let system = self.units_now().system();
                if let Some(design) = self.design.as_mut() {
                    if let Some(top) = design.top() {
                        let edges = match act {
                            Act::OnEdge(_, edge) => vec![edge],
                            Act::OnCorner(_, at) => design.edges_meeting(&top.body, at),
                            _ => Vec::new(),
                        };
                        self.task = Some(tools::TaskPanel::on_edges(tool, top, system, edges));
                        self.env = Env::Design;
                        self.screen = Screen::Design;
                    }
                }
            }
            // The timeline's marker moved, or played to the end.
            Act::RollTo(keep) => {
                if let Some(design) = self.design.as_mut() {
                    if let Err(e) = design.roll_to(keep) {
                        self.notice = Some((e, now + 5.0));
                    }
                    self.env = Env::Design;
                    self.screen = Screen::Design;
                }
            }
            // An open project measures in its own system (D34): the choice is its. With none
            // open it is the default new projects start from.
            Act::SetUnits(units) => match self.project.as_mut() {
                Some(project) => project.set_units(units.system()),
                None => self.units = units,
            },
            Act::Later(l) if l.phase == "now" => say(format!("{}: {}", l.what, l.note), 6.0),
            Act::Later(l) => say(format!("{} comes in {}. {}", l.what, l.phase, l.note), 7.0),
            Act::Skip(stage) => {
                // Silent, like advancing (S5.6): the strip shows the next step. One undo step
                // (S10.13), which Undo takes back with a line of its own in the log.
                if let Some(d) = self.design.as_mut().filter(|_| stage.skippable()) {
                    d.answered(design::Answer::Skip(stage));
                    self.log_step(journey::SKIPPED, stage);
                    self.task = None;
                }
            }
            Act::Tab(env) => {
                if self.design.is_some() {
                    self.env = env;
                    self.screen = Screen::Design;
                } else {
                    say(
                        "The environments are tabs of a project: open one first (Examples).".into(),
                        6.0,
                    );
                }
            }
            Act::FitView | Act::WholeView | Act::LookFrom(_) | Act::Sancho => {
                if let Some(d) = self.design.as_mut() {
                    match act {
                        Act::FitView => d.glide(design::Design::fit_view),
                        Act::WholeView => d.glide(design::Design::home_view),
                        Act::LookFrom(side) => d.glide(|d| d.look_from(side)),
                        _ => d.show_sancho(!d.sancho_shown()),
                    }
                    self.env = Env::Design;
                }
            }
            Act::Undo | Act::Redo => {
                if let Some(d) = self.design.as_mut() {
                    let undo = act == Act::Undo;
                    let (label, result, done) = if undo {
                        (d.undo_label().map(str::to_string), d.undo(), "Undone")
                    } else {
                        (d.redo_label().map(str::to_string), d.redo(), "Redone")
                    };
                    self.env = Env::Design;
                    if let Ok(Some(answer)) = &result {
                        self.answer_again(answer, undo);
                    }
                    match (result, label) {
                        (Ok(_), Some(label)) => {
                            self.notice = Some((format!("{done}: {label}"), now + 3.0))
                        }
                        (Ok(_), None) => {}
                        (Err(e), _) => self.notice = Some((e, now + 5.0)),
                    }
                }
            }
        }
    }

    /// The look in use.
    pub fn look(&self) -> Look {
        self.look
    }

    /// Changes the look (as Settings does).
    pub fn set_look(&mut self, look: Look) {
        self.look = look;
    }

    /// The design canvas's sample content (docs/design/ui-v1/Main.dc.html).
    fn load_demo(&mut self) {
        let row = |name: &str, done, under_way, when: &str, chip: &str, chip_kind| Recent {
            name: name.into(),
            done,
            under_way,
            when: when.into(),
            chip: chip.into(),
            chip_kind,
        };
        self.recents = vec![
            row(
                "Alcove dresser",
                2,
                true,
                "due Dec 12",
                "2 open pages",
                ChipKind::Waiting,
            ),
            row(
                "Sharpener + box",
                4,
                false,
                "no deadline",
                "log complete",
                ChipKind::Done,
            ),
            row(
                "Hike pack v2",
                1,
                false,
                "due Mar 3",
                "just started",
                ChipKind::Neutral,
            ),
        ];
        self.keep_going = Some((
            "Alcove dresser".into(),
            "Last time: cut list done, two drawers glued. Next: drawer runners.".into(),
        ));
        self.sancho_says = "Welcome back! It's been 3 days. The drawer fronts are waiting.".into();
    }

    fn workshop_line(&self) -> String {
        let pc = match &self.adapter {
            Some(a) => format!("this PC: {a}"),
            None => "this PC: no window (snapshot)".into(),
        };
        if self.launch.demo {
            format!("41 tools \u{b7} 23 materials \u{b7} 6 salvage \u{b7} {pc}")
        } else {
            match self.workshop_counts {
                Some((tools, materials)) if tools + materials > 0 => format!(
                    "{tools} tool{} \u{b7} {materials} material line{} \u{b7} {pc}",
                    if tools == 1 { "" } else { "s" },
                    if materials == 1 { "" } else { "s" },
                ),
                _ => format!("No tools or materials yet \u{b7} {pc}"),
            }
        }
    }

    /// Counts what the workshop library holds, for the opening screen (nothing is made if the
    /// file does not exist yet).
    fn refresh_workshop_counts(&mut self) {
        self.workshop_counts = quest_screen::library_path()
            .filter(|path| path.exists())
            .and_then(|path| workshop_screen::counts(&path));
    }

    /// Opens "My workshop" at `step`, going back to the screen in front when it is done. Returns
    /// what went wrong, if anything.
    fn open_workshop(&mut self, step: usize) -> Option<String> {
        let path = quest_screen::library_path()?;
        match workshop_screen::WorkshopEdit::open(&path) {
            Ok(mut edit) => {
                edit.go_to(step);
                if self.screen != Screen::Workshop {
                    self.workshop_from = self.screen;
                }
                self.workshop = Some(edit);
                self.screen = Screen::Workshop;
                None
            }
            Err(e) => Some(format!("The workshop could not be opened: {e}")),
        }
    }

    /// "My workshop", until the person is done.
    fn workshop_screen(&mut self, ui: &mut egui::Ui) {
        let palette = self.look.palette();
        let Some(edit) = self.workshop.as_mut() else {
            self.screen = Screen::Home;
            return;
        };
        let action = egui::CentralPanel::default()
            .frame(Frame::NONE)
            .show(ui, |ui| workshop_screen::show(ui, edit, &palette))
            .inner;
        if action == Some(workshop_screen::WorkshopAction::Close) {
            self.workshop = None;
            self.screen = self.workshop_from;
            self.refresh_workshop_counts();
            // The stock may have changed: Stock & Cut works its plan out again.
            if let Some(cut) = self.cut.as_mut() {
                cut.stamp = 0;
            }
        }
    }

    /// The end-of-project offer (D30, D31): the finished project's own materials and tools, to
    /// add to the workshop.
    fn finish_window(&mut self, ctx: &egui::Context, now: f64) {
        let p = self.look.palette();
        let Some(items) = self.finishing.as_mut() else {
            return;
        };
        let mut action = None;
        egui::Window::new("Finish the project")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_width(600.0);
                action = workshop_screen::finish_ui(ui, items, &p);
            });
        match action {
            Some(workshop_screen::FinishAction::NotNow) => self.finishing = None,
            Some(workshop_screen::FinishAction::Add) => {
                let text = self.finish_add();
                self.notice = Some((text, now + 8.0));
            }
            None => {}
        }
    }

    /// Adds the ticked leftovers to the workshop, marks them global in the project's snapshot
    /// and saves the project. Returns what to tell the person.
    fn finish_add(&mut self) -> String {
        let Some(items) = self.finishing.take() else {
            return "Nothing to add.".into();
        };
        let Some(path) = quest_screen::library_path() else {
            return "There is no folder for the workshop.".into();
        };
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let added = mk_inventory::library::Library::open(&path)
            .and_then(|library| workshop_screen::add_leftovers(&library, &items));
        let added = match added {
            Ok(added) => added,
            Err(e) => {
                self.finishing = Some(items);
                return format!("Not added: {e}");
            }
        };
        if let Some(project) = self.project.as_mut() {
            for (name, bytes) in project.others.iter_mut() {
                if name == quest_screen::INVENTORY_ENTRY {
                    *bytes = workshop_screen::mark_global(bytes, &added);
                }
            }
        }
        self.refresh_workshop_counts();
        let saved = self.save_project();
        format!("{}. {saved}", added.words())
    }

    /// A sample project with a few materials of its own and the offer open on them, for
    /// `--finish` screenshots.
    fn sample_finish(&mut self) {
        if self.design.is_none() {
            self.open_example(0, 0.0);
        }
        let inventory = serde_json::json!({
            "version": 2,
            "tools": [
                { "kind": "jigsaw", "name": "Jigsaw", "scope": "global" },
                { "kind": "soldering_iron", "name": "Soldering iron", "scope": "local",
                  "when": { "days": ["sat", "sun"], "note": "at Sam's" } },
                { "kind": "band_saw", "name": "Band saw", "scope": "local" },
            ],
            "materials": [
                { "said": "15 pine 2x4s, 3 foot", "qty": 15, "scope": "global" },
                { "said": "2 yards 500D Cordura", "qty": 2, "scope": "local" },
                { "said": "half sheet 3/4 ply", "qty": 1, "scope": "local" },
                { "said": "6 pine 1x4s, 4 foot", "qty": 6, "scope": "local" },
            ],
        });
        let bytes = serde_json::to_vec_pretty(&inventory).unwrap_or_default();
        if let Ok(mut project) = project_file::Project::new("Alcove dresser", "A sample project") {
            project
                .others
                .push((quest_screen::INVENTORY_ENTRY.to_string(), bytes.clone()));
            self.project = Some(project);
        }
        let mut left = workshop_screen::Leftovers::from_inventory(&bytes);
        if let Some(first) = left.materials.first_mut() {
            first.keep = true;
            first.left = 1;
        }
        if let Some(first) = left.tools.first_mut() {
            first.keep = true;
            first.access = mk_inventory::taxonomy_data::Access::Shared;
        }
        self.finishing = Some(left);
    }

    fn status_line(&self) -> String {
        let mut parts = vec![
            format!("MakerCAD {}", env!("CARGO_PKG_VERSION")),
            "foundation build".into(),
        ];
        if let Some(c) = &self.launch.graphics {
            parts.push(format!("graphics: {}", c.describe()));
        }
        if let Some(t) = self.first_frame {
            parts.push(format!("first frame {} ms", t.as_millis()));
        }
        if let (Screen::Design, Some(d)) = (self.screen, &self.design) {
            parts.push(format!("built in {:.0} ms", d.build_ms));
            if let Some(ms) = d.last_draw_ms {
                parts.push(format!("scene {:.0} ms ({})", ms, d.renderer));
            }
        }
        parts.join("  \u{b7}  ")
    }

    fn act(&mut self, action: HomeAction, now: f64) {
        let say = |text: &str| Some((text.to_string(), now + 5.0));
        self.notice = match action {
            HomeAction::Settings => {
                self.settings_open = true;
                None
            }
            HomeAction::Help => {
                self.help_open = true;
                None
            }
            // The journey is not a screen (doc 19 S10.1): a new project opens on its canvas at
            // once, and the first question is asked there, over it, in a task panel whose
            // answer Enter accepts. The rest are asked at their own steps.
            HomeAction::StartNew => {
                self.quest = Some(self.new_quest());
                let text = self.create_project(true);
                if self.screen == Screen::Design {
                    let name = self.design.as_ref().map(|d| d.name.clone());
                    self.task = Some(tools::TaskPanel::intent(
                        name.as_deref().unwrap_or(""),
                        "",
                        self.units_now().system(),
                    ));
                    None
                } else {
                    Some((text, now + 8.0))
                }
            }
            HomeAction::KeepGoing if !self.listed.is_empty() => {
                Some((self.open_project(0), now + 6.0))
            }
            HomeAction::KeepGoing if self.keep_going.is_some() => {
                say("These are the design canvas's sample projects (--demo); they do not open.")
            }
            HomeAction::KeepGoing => {
                say("Nothing saved yet. Open an example and save it (Ctrl+S) to make a project.")
            }
            HomeAction::OpenRecent(i) if i < self.listed.len() => {
                Some((self.open_project(i), now + 6.0))
            }
            HomeAction::OpenRecent(_) => {
                say("These are the design canvas's sample projects (--demo); they do not open.")
            }
            HomeAction::OpenWorkshop => self.open_workshop(0).map(|e| (e, now + 8.0)),
            HomeAction::ImportProject => say("Import comes with the project file (P1)."),
            HomeAction::Examples => {
                self.open_example(0, now);
                None
            }
        };
    }

    fn windows(&mut self, ctx: &egui::Context) {
        let mut settings_open = self.settings_open;
        let units_now = self.units_now();
        egui::Window::new("Settings")
            .open(&mut settings_open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::RIGHT_TOP, vec2(-32.0, 80.0))
            .show(ctx, |ui| {
                ui.label(RichText::new("Look").strong());
                ui.horizontal(|ui| {
                    for look in Look::ALL {
                        if ui
                            .selectable_label(self.look == look, look.name())
                            .clicked()
                        {
                            self.look = look;
                        }
                    }
                });
                ui.add_space(8.0);
                ui.label(RichText::new("Sizes in").strong());
                // A project measures in its own system; new projects start from the default.
                if let Some(project) = self.project.as_mut() {
                    ui.horizontal(|ui| {
                        ui.label("This project");
                        for (units, name) in [(Units::Mm, "millimetres"), (Units::In, "inches")] {
                            if ui.selectable_label(units_now == units, name).clicked() {
                                project.set_units(units.system());
                            }
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.label("New projects");
                    for (units, name) in [(Units::Mm, "millimetres"), (Units::In, "inches")] {
                        if ui.selectable_label(self.units == units, name).clicked() {
                            self.units = units;
                        }
                    }
                });
                ui.add_space(8.0);
                ui.label(RichText::new("Graphics").strong());
                let graphics = self
                    .launch
                    .graphics
                    .as_ref()
                    .map(graphics::Choice::describe)
                    .unwrap_or_else(|| "none (headless)".into());
                ui.label(graphics);
                ui.label(
                    RichText::new(
                        "To change it, start with --backend dx12, vulkan or gl. --retest forgets \
                         what worked and tries the best backend again.",
                    )
                    .size(13.0),
                );
            });
        self.settings_open = settings_open;

        let mut help_open = self.help_open;
        let status = self.status_line();
        let adapter = self.adapter.clone().unwrap_or_else(|| "none".into());
        egui::Window::new("About MakerCAD")
            .open(&mut help_open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::RIGHT_TOP, vec2(-32.0, 80.0))
            .show(ctx, |ui| {
                ui.label(RichText::new("Design with what you have.").size(16.0).strong());
                ui.label("A project tool with a CAD core, for people who design and build the thing themselves.");
                ui.add_space(8.0);
                ui.label(format!("Graphics adapter: {adapter}"));
                ui.label(RichText::new(status).size(13.0));
                ui.label(RichText::new("MIT OR Apache-2.0. Built on SolidCraft's kernel (MIT OR Apache-2.0).").size(13.0));
            });
        self.help_open = help_open;
    }
}

impl MakerApp {
    /// What the open project knows, for the Project rail and the step strip (doc 19 S5.3).
    fn facts(&self) -> journey::Facts {
        let design = self.design.as_ref();
        let said = |text: &str| !text.trim().is_empty() && text != project_file::UNSTATED_GOAL;
        let goal = self.project.as_ref().is_some_and(|p| said(&p.intent.goal));
        let about = design.and_then(|d| d.about.as_deref()).is_some_and(said);
        journey::Facts {
            intent: goal || about,
            outline: design.is_some_and(design::Design::has_outline),
            body: design.is_some_and(design::Design::has_body),
            material: design.is_some_and(design::Design::has_material),
            // Laid out: a cut plan was kept for the parts the design has now.
            plan: self
                .cut
                .as_ref()
                .is_some_and(|c| c.is_kept() && design.is_some_and(|d| d.edits() == c.stamp)),
            skipped: journey::read_steps(&self.steps_log()).0,
            ..journey::Facts::default()
        }
    }

    /// The Design workspace (doc 11 §11.4, doc 19 S2): the application bar and the environment
    /// tabs along the top; in Guided mode the Project rail down the left and the step strip along
    /// the bottom (S4.4); SolidCraft's model view filling the rest, with the view bar and the
    /// title block on it. A tab whose environment comes later shows what it will do instead.
    fn design_screen(&mut self, ui: &mut egui::Ui, now: f64) {
        self.refresh_cut();
        let p = self.look.palette();
        let env = self.env;
        let guided = self.guided;
        let steps_shown = self.steps_shown;
        let tool_open = self.task.is_some();
        // Read before anything is drawn: Enter in a box keeps that box; Enter outside one runs
        // the open task panel (S10.4). Escape closes the panel.
        let ctx = ui.ctx().clone();
        let typing = ctx.egui_wants_keyboard_input();
        let (enter, escape) =
            ctx.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
        let enter = enter && !typing && !self.search.open;
        if escape && tool_open && !self.search.open {
            self.task = None;
        }
        let facts = self.facts();
        let name = self
            .design
            .as_ref()
            .map_or_else(String::new, |d| d.name.clone());
        let about = self.design.as_ref().and_then(|d| d.about.clone());
        let step = journey::next_step(&name, &facts);
        let states = journey::states(&name, &facts);
        // What an earlier skip costs here, said once (S10.11): told when the step moves on.
        let told = journey::read_steps(&self.steps_log()).1;
        let here = step.as_ref().map(|s| s.stage);
        if let Some(was) = self.telling.filter(|was| Some(*was) != here) {
            self.log_step(journey::TOLD, was);
            self.telling = None;
        }
        let note = here
            .filter(|stage| !told.has(*stage))
            .and_then(|stage| journey::skip_cost(stage, &facts));
        if note.is_some() {
            self.telling = here;
        }
        // Where the step is already being done, its own button is the one accent (S3.4).
        let doing = if tool_open {
            Some("Fill in the panel on the left, then press Enter")
        } else if step.as_ref().and_then(|s| s.act) == Some(Act::Tab(env)) {
            Some("Check what each part is cut from, then keep the cut plan")
        } else {
            None
        };
        let units = self.units_now().key().to_string();
        let system = self.units_now().system();
        let date = shell::today();
        let mut acts: Vec<Act> = Vec::new();
        let browsing = self.browser_rows(system);
        {
            let design = self.design.as_ref();
            let model = shell::BarModel {
                name: design.map_or("", |d| d.name.as_str()),
                about: design.and_then(|d| d.about.as_deref()),
                undo: design.and_then(|d| d.undo_label()),
                redo: design.and_then(|d| d.redo_label()),
                sancho: design.and_then(|d| d.sancho_label().map(|l| (d.sancho_shown(), l))),
                examples: &self.examples,
                guided,
            };
            let mut kit = shell::Kit::new(self.look, &mut self.icons);
            let bar = |fill| {
                Frame::new()
                    .fill(fill)
                    .inner_margin(Margin::symmetric(12, 0))
                    .stroke(Stroke::new(1.0, p.line))
            };
            egui::Panel::top("project-bar")
                .exact_size(shell::BAR_H)
                .frame(bar(p.panel))
                .show(ui, |ui| {
                    acts.extend(shell::project_bar(ui, &mut kit, &model))
                });
            egui::Panel::top("env-tabs")
                .exact_size(shell::TABS_H)
                .frame(bar(p.bg2))
                .show(ui, |ui| acts.extend(shell::env_tabs(ui, &mut kit, env)));
            // The ribbon (S2.1): the Design tab's tools in their groups, the same commands as
            // search and the keys. Guided and Direct both have it (S2.5).
            if env == Env::Design {
                if let Some(d) = design {
                    let joints = || tools::joint_menu(&workshop_tools());
                    let ribbon = shell::RibbonModel {
                        open: self.task.as_ref().map(|t| t.tool),
                        has_part: d.has_body(),
                        joints: &joints,
                        open_menu: self.launch.menu.take(),
                    };
                    egui::Panel::top("ribbon")
                        .exact_size(shell::RIBBON_H)
                        .frame(bar(p.bg2))
                        .show(ui, |ui| {
                            acts.extend(shell::ribbon(ui, &mut kit, &self.commands, &ribbon))
                        });
                }
            }
            // Guided adds exactly three things (S4.4): the rail, the strip and its why line.
            // Direct removes exactly those, and moves nothing else (S4.5, S2.5).
            if guided {
                egui::Panel::bottom("step-strip")
                    .exact_size(if steps_shown {
                        shell::STRIP_H
                    } else {
                        shell::STRIP_FOLDED_H
                    })
                    .frame(
                        Frame::new()
                            .fill(p.bg2)
                            .stroke(Stroke::new(1.0, p.line))
                            .inner_margin(Margin::symmetric(16, 4)),
                    )
                    .show(ui, |ui| {
                        acts.extend(shell::step_strip(
                            ui,
                            &mut kit,
                            step.as_ref(),
                            steps_shown,
                            doing,
                            note,
                        ))
                    });
                let rail = shell::RailModel {
                    states,
                    intent: about.as_deref(),
                };
                egui::Panel::left("project-rail")
                    .exact_size(shell::RAIL_W)
                    .resizable(false)
                    .frame(
                        Frame::new()
                            .fill(p.bg2)
                            .stroke(Stroke::new(1.0, p.line))
                            .inner_margin(Margin::symmetric(10, 0)),
                    )
                    .show(ui, |ui| {
                        acts.extend(shell::project_rail(ui, &mut kit, &rail))
                    });
            }
            if env == Env::Design {
                if let Some(findings) = self.findings.as_mut() {
                    egui::Panel::right("findings")
                        .exact_size(findings_panel::WIDTH)
                        .resizable(false)
                        .frame(
                            Frame::new()
                                .fill(p.bg2)
                                .stroke(Stroke::new(1.0, p.line))
                                .inner_margin(Margin::symmetric(12, 0)),
                        )
                        .show(ui, |ui| findings.show(ui, &p));
                }
                // The browser (S2.1): the project's tree, on the left beside the rail.
                if let (Some((bodies, drawings)), Some(d)) = (&browsing, design) {
                    let model = shell::BrowserModel {
                        name: &d.name,
                        about: d.about.as_deref(),
                        space: d.space.map(|s| {
                            format!(
                                "{} wide, {} deep, {} high",
                                mk_units::system::show(s.width, system),
                                mk_units::system::show(s.depth, system),
                                mk_units::system::show(s.height, system)
                            )
                        }),
                        bodies,
                        drawings,
                        sizes: &self.browser_sizes.1,
                    };
                    egui::Panel::left("browser")
                        .exact_size(shell::BROWSER_W)
                        .resizable(false)
                        .frame(
                            Frame::new()
                                .fill(p.bg2)
                                .stroke(Stroke::new(1.0, p.line))
                                .inner_margin(Margin::symmetric(10, 0)),
                        )
                        .show(ui, |ui| acts.extend(shell::browser(ui, &mut kit, &model)));
                }
                // The timeline (S2.1): the design's steps in order, along the canvas's foot.
                let steps = self
                    .design
                    .as_ref()
                    .map(design::Design::timeline)
                    .unwrap_or_default();
                if !steps.is_empty() {
                    egui::Panel::bottom("timeline")
                        .exact_size(shell::TIMELINE_H)
                        .frame(
                            Frame::new()
                                .fill(p.bg2)
                                .stroke(Stroke::new(1.0, p.line))
                                .inner_margin(Margin::symmetric(12, 0)),
                        )
                        .show(ui, |ui| acts.extend(shell::timeline(ui, &mut kit, &steps)));
                }
            }
        }
        let render_state = self.render_state.clone();
        let mut outcome = None;
        let mut cut_action = None;
        let budget = self
            .project
            .as_ref()
            .and_then(|project| project.intent.budget.clone());
        egui::CentralPanel::default()
            .frame(Frame::NONE)
            .show(ui, |ui| {
                if env == Env::Design {
                    let rect = ui.max_rect();
                    // While the outline panel is open, a drag on the view draws it; while the
                    // hole panel is, a click on the part places it.
                    let tool = self.task.as_ref().map(|t| t.tool);
                    let drawing = matches!(tool, Some(tools::Tool::Outline | tools::Tool::Circle));
                    let placing = tool == Some(tools::Tool::Hole);
                    let picking = self
                        .task
                        .as_ref()
                        .is_some_and(tools::TaskPanel::picks_edges);
                    if let Some(design) = self.design.as_mut() {
                        design.set_mat(system);
                        let view = design.show(ui, render_state.as_ref(), &p, drawing);
                        // Every mark drawn over the model from here gets a halo (drafting.rs), so it
                        // reads on a pale part and a dark stage in every look.
                        let marks = drafting::next_mark(ui.ctx(), ui.layer_id());
                        if let Some(task) = self.task.as_mut() {
                            match task.tool {
                                tools::Tool::Outline | tools::Tool::Circle => {
                                    outline_drag(design, task, &view)
                                }
                                tools::Tool::Hole => hole_click(design, task, &view),
                                tools::Tool::Round | tools::Tool::Bevel => {
                                    edge_click(design, task, &view)
                                }
                                tools::Tool::Shape => corner_click(design, task, &view),
                                tools::Tool::LetIn
                                | tools::Tool::Dowels
                                | tools::Tool::Screws
                                | tools::Tool::Pockets
                                | tools::Tool::Cams => part_click(design, task, &view),
                                tools::Tool::Solid
                                | tools::Tool::Sizes
                                | tools::Tool::Intent
                                | tools::Tool::Material
                                | tools::Tool::Space => {}
                            }
                            tools::paint_preview(&ui.painter_at(view.rect), task, &p, |q| {
                                design.on_screen(view.rect, q)
                            });
                        }
                        // The marking menu (S6.3): a right-click, not a right-drag (that turns the
                        // view), offers what fits what is under the pointer.
                        if view.secondary_clicked() {
                            self.marking = view
                                .interact_pointer_pos()
                                .map_or(design::Under::Space, |at| design.under(view.rect, at));
                        }
                        let under = self.marking;
                        let open = view
                            .context_menu(|ui| {
                                if let Some(a) =
                                    shell::marking_menu(ui, &self.commands, under, system)
                                {
                                    acts.push(a);
                                }
                            })
                            .is_some();
                        // `--marking`: the menu shown open where a right-click would open it.
                        let pinned = self
                            .launch
                            .marking
                            .as_deref()
                            .and_then(|kind| marking_spot(design, kind))
                            .and_then(|q| design.on_screen(view.rect, q));
                        if let Some(at) = pinned {
                            let under = design.under(view.rect, at);
                            egui::Area::new(egui::Id::unique("pinned-marking-menu"))
                                .fixed_pos(at + egui::vec2(4.0, 4.0))
                                .order(egui::Order::Foreground)
                                .show(ui.ctx(), |ui| {
                                    egui::Frame::menu(ui.style()).show(ui, |ui| {
                                        // Drawn as egui draws the right-click menu.
                                        egui::containers::menu::menu_style(ui.style_mut());
                                        ui.set_max_width(260.0);
                                        if let Some(a) =
                                            shell::marking_menu(ui, &self.commands, under, system)
                                        {
                                            acts.push(a);
                                        }
                                    });
                                });
                            paint_under(&ui.painter_at(view.rect), under, &p, |q| {
                                design.on_screen(view.rect, q)
                            });
                        } else if open {
                            // The edge or corner the open menu is about, as Round's pick shows it.
                            paint_under(&ui.painter_at(view.rect), under, &p, |q| {
                                design.on_screen(view.rect, q)
                            });
                        }
                        // How big it is, drawn as dimensions (S3.14), while asked for and no panel
                        // draws its own.
                        if self.show_sizes && self.task.is_none() && design.has_body() {
                            if let Some(extent) = design.extent() {
                                let to_screen = |q| design.on_screen(view.rect, q);
                                tools::paint_box_sizes(
                                    &ui.painter_at(view.rect),
                                    extent,
                                    &p,
                                    system,
                                    &to_screen,
                                );
                            }
                        }
                        // The space it goes in, faint, whenever its own panel is not open.
                        let asking = self
                            .task
                            .as_ref()
                            .is_some_and(|t| t.tool == tools::Tool::Space);
                        if let (Some(space), false) = (design.space, asking) {
                            let to_screen = |q| design.on_screen(view.rect, q);
                            tools::paint_space(
                                &ui.painter_at(view.rect),
                                &space,
                                design.extent(),
                                &p,
                                system,
                                &to_screen,
                                false,
                            );
                        }
                        drafting::halo_since(ui.ctx(), ui.layer_id(), marks, p.panel);
                        if let Some(dir) = view_cube::show(ui, design.camera(), view.rect, &p) {
                            design.look_toward(view_cube::vector(dir));
                        }
                    }
                    if let Some(task) = self.task.as_mut() {
                        outcome = tools::show_over(&ctx, rect, task, &p, enter);
                    }
                    let mut kit = shell::Kit::new(self.look, &mut self.icons);
                    acts.extend(shell::view_bar(ui, &mut kit, rect));
                    let title = shell::TitleModel {
                        name: &name,
                        about: about.as_deref(),
                        units: &units,
                        date: &date,
                    };
                    shell::title_block(ui, &kit, rect, &title);
                    ui.painter().text(
                        rect.left_bottom() + vec2(12.0, -10.0),
                        Align2::LEFT_BOTTOM,
                        if tool == Some(tools::Tool::Circle) {
                            "drag from the middle: draw the circle \u{b7} right-drag: turn \u{b7} \
                             middle-drag: move \u{b7} scroll: zoom"
                        } else if drawing {
                            "drag: draw the outline \u{b7} right-drag: turn \u{b7} middle-drag: \
                             move \u{b7} scroll: zoom"
                        } else if tool == Some(tools::Tool::Shape) {
                            "click: the next corner \u{b7} drag: turn \u{b7} middle-drag: move \
                             \u{b7} scroll: zoom"
                        } else if picking {
                            "click an edge: pick it (again: put it back) \u{b7} drag: turn \u{b7} \
                             middle-drag: move \u{b7} scroll: zoom"
                        } else if placing {
                            "click: place the hole \u{b7} drag: turn \u{b7} middle-drag: move \
                             \u{b7} scroll: zoom"
                        } else {
                            "drag: turn \u{b7} middle-drag or Shift+right-drag: move \u{b7} \
                             scroll: zoom \u{b7} double-click: fit"
                        },
                        egui::FontId::proportional(11.0),
                        p.muted,
                    );
                } else if let (Env::Stock, Some(cut)) = (env, self.cut.as_mut()) {
                    egui::Frame::new().fill(p.bg2).show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        cut_action = stock_cut::show(ui, cut, budget.as_ref(), &p);
                    });
                } else {
                    egui::Frame::new().fill(p.bg2).show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        let mut kit = shell::Kit::new(self.look, &mut self.icons);
                        acts.extend(shell::env_page(ui, &mut kit, env));
                    });
                }
            });
        if let Some(outcome) = outcome {
            self.finish_tool(outcome);
        }
        match cut_action {
            Some(stock_cut::CutAction::Keep) => {
                let said = self.keep_cut();
                self.notice = Some((said, now + 6.0));
            }
            Some(stock_cut::CutAction::Workshop) => {
                if let Some(e) = self.open_workshop(1) {
                    self.notice = Some((e, now + 8.0));
                }
            }
            Some(stock_cut::CutAction::Order(what)) => {
                if let Some(cut) = self.cut.as_mut() {
                    cut.order(&what);
                    // A kept plan carries what is on order.
                    if cut.is_kept() {
                        let bytes = cut.keep();
                        if let Some(project) = self.project.as_mut() {
                            put_entry(project, stock_cut::PLAN_ENTRY, bytes);
                        }
                    }
                }
            }
            Some(stock_cut::CutAction::Bought(index)) => {
                let said = self.bought(index);
                self.notice = Some((said, now + 6.0));
            }
            Some(stock_cut::CutAction::Cut) => {
                let said = self.cut_done();
                self.notice = Some((said, now + 8.0));
            }
            Some(stock_cut::CutAction::Print) => {
                let said = self.print_cut();
                self.notice = Some((said, now + 8.0));
            }
            Some(stock_cut::CutAction::Uncut) => {
                if let Some(cut) = self.cut.as_mut() {
                    cut.done = None;
                    // Laid out again on the next frame, from what the workshop has now.
                    cut.stamp = 0;
                    if cut.is_kept() {
                        let bytes = cut.keep();
                        if let Some(project) = self.project.as_mut() {
                            put_entry(project, stock_cut::PLAN_ENTRY, bytes);
                        }
                    }
                }
                self.notice = Some((
                    "Laid out again from what your workshop has now.".into(),
                    now + 6.0,
                ));
            }
            Some(stock_cut::CutAction::Budget(budget)) => {
                let said = match self.project.as_mut() {
                    Some(project) => {
                        let said = match &budget {
                            Some(b) if b.spend_only_if_needed && b.cap_minor == 0 => {
                                "Budget kept: only what you have.".to_string()
                            }
                            Some(b) => format!("Budget kept: {}.", stock_cut::budget_text(b)),
                            None => "No budget now.".to_string(),
                        };
                        project.intent.budget = budget;
                        format!("{said} Save (Ctrl+S) writes it into the project file.")
                    }
                    None => "Save this as a project first; then it can have a budget.".into(),
                };
                self.notice = Some((said, now + 6.0));
            }
            None => {}
        }
        for act in acts {
            self.run(act, now);
        }
    }

    /// Carries out what a task panel asked for. Done, the panel closes and the strip moves on
    /// without a word (S5.6); refused, the panel stays open and says why (S7.5).
    fn finish_tool(&mut self, outcome: tools::Outcome) {
        let Some(design) = self.design.as_mut() else {
            self.task = None;
            return;
        };
        // Where the outline goes and what "Make it solid" makes: the panel's own choices.
        let (plane, pull) = self
            .task
            .as_ref()
            .map_or((design::Plane::BENCH, design::Pull::NewPart), |t| {
                (t.plane(), t.pull)
            });
        let result = match outcome {
            tools::Outcome::Cancel => Ok(()),
            tools::Outcome::Outline {
                centre,
                width_mm,
                depth_mm,
            } => design.draw_outline_at(centre, width_mm, depth_mm, &plane),
            tools::Outcome::Solid { height_mm } => design.make_solid_as(height_mm, pull),
            tools::Outcome::Sizes(changes) => design.set_sizes(&changes),
            tools::Outcome::Hole {
                at,
                diameter_mm,
                depth_mm,
            } => design.drill(at, diameter_mm, depth_mm),
            tools::Outcome::Round {
                edges,
                radius_mm,
                picked,
            } => design.round_over(edges, radius_mm, &picked),
            tools::Outcome::Bevel {
                edges,
                distance_mm,
                picked,
            } => design.bevel(edges, distance_mm, &picked),
            tools::Outcome::LetIn {
                inner,
                outer,
                depth_mm,
            } => design.let_in(&inner, &outer, depth_mm),
            tools::Outcome::Dowels {
                inner,
                outer,
                diameter_mm,
                length_mm,
            } => design.dowels(&inner, &outer, diameter_mm, length_mm),
            tools::Outcome::Screws {
                inner,
                outer,
                screw,
                length_mm,
            } => design.screws(&inner, &outer, &screw, length_mm),
            tools::Outcome::Pockets {
                inner,
                outer,
                length_mm,
            } => design.pocket_screws(&inner, &outer, length_mm),
            tools::Outcome::Cams {
                inner,
                outer,
                from_end_mm,
            } => design.cam_locks(&inner, &outer, from_end_mm),
            tools::Outcome::Circle {
                centre,
                diameter_mm,
            } => design.draw_circle_at(centre, diameter_mm, &plane),
            tools::Outcome::Shape { corners } => design.draw_shape_at(&corners, &plane),
            // What it's made of: the look and the weight change at once (S10.9, doc 20).
            tools::Outcome::Material { kind } => design.make_of(kind),
            // Where it goes: the box on the stage and the fit change at once; one undo step.
            tools::Outcome::Space(after) => {
                let before = design.space;
                if before != after {
                    design.answered(design::Answer::Space { before, after });
                    design.space = after;
                }
                Ok(())
            }
            // What it is for: the title block changes at once (S10.9); the project keeps it. A
            // changed answer is one undo step (S10.13).
            tools::Outcome::Intent { name, goal } => {
                let before = (design.name.clone(), design.about.clone());
                let after = (name, Some(goal));
                if before != after {
                    design.answered(design::Answer::Intent {
                        before,
                        after: after.clone(),
                    });
                    self.say_intent(after);
                }
                Ok(())
            }
        };
        match result {
            Ok(()) => self.task = None,
            Err(e) => {
                if let Some(task) = self.task.as_mut() {
                    task.refused = Some(format!(
                        "SolidCraft's kernel refused it ({e}). Nothing was changed; check the \
                         sizes, or undo the last step and try again."
                    ));
                }
            }
        }
    }

    /// The browser's lists while it is shown: the parts and the drawings, read each frame (cheap),
    /// and the named sizes, read again only when the design changed (`parameters.list`).
    fn browser_rows(
        &mut self,
        system: mk_units::system::System,
    ) -> Option<(Vec<design::BodyRow>, Vec<String>)> {
        if !self.browser || self.env != Env::Design {
            return None;
        }
        let d = self.design.as_mut()?;
        // Read again when the design changes, or the units do.
        let stamp = d.edits() * 2 + u64::from(system == mk_units::system::System::Imperial);
        if self.browser_sizes.0 != stamp {
            let sizes = d
                .sizes()
                .into_iter()
                .map(|s| (s.name, mk_units::system::show(s.mm, system), s.note))
                .collect();
            self.browser_sizes = (stamp, sizes);
        }
        Some((d.bodies(), d.drawings()))
    }

    /// Puts what it is called and what it is for where they show and where they are kept: the
    /// design's title block and the project's intent (written on its next save).
    fn say_intent(&mut self, (name, about): (String, Option<String>)) {
        if let Some(project) = self.project.as_mut() {
            project.intent.name = name.clone();
            project.intent.goal = about
                .clone()
                .unwrap_or_else(|| project_file::UNSTATED_GOAL.to_string());
        }
        if let Some(design) = self.design.as_mut() {
            design.name = name;
            design.about = about;
        }
    }

    /// Takes an answer back (Undo) or gives it again (Redo) where the app keeps it: the intent
    /// as it was, or a line in the steps' log (the log is only ever added to).
    fn answer_again(&mut self, answer: &design::Answer, undo: bool) {
        match answer {
            design::Answer::Intent { before, after } => {
                self.say_intent(if undo { before } else { after }.clone());
            }
            design::Answer::Space { before, after } => {
                if let Some(design) = self.design.as_mut() {
                    design.space = if undo { *before } else { *after };
                }
            }
            design::Answer::Skip(stage) => {
                let what = if undo {
                    journey::UNSKIPPED
                } else {
                    journey::SKIPPED
                };
                self.log_step(what, *stage);
            }
        }
    }

    /// Opens an empty design, as a new project's first moment: for `--blank` (screenshots and
    /// reviews of the journey's first steps).
    fn open_blank(&mut self) {
        match design::Design::from_script("Spice rack", &serde_json::json!({ "commands": [] })) {
            Ok(mut design) => {
                design.about = Some("A small spice rack for the kitchen wall".into());
                self.design = Some(design);
                self.project = None;
                self.screen = Screen::Design;
                self.env = Env::Design;
            }
            Err(e) => eprintln!("makercad: the empty design did not start: {e}"),
        }
    }

    /// The short message over the bottom of the window.
    fn show_notice(&mut self, ctx: &egui::Context, now: f64) {
        if let Some((text, until)) = self.notice.clone() {
            if now > until {
                self.notice = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
                egui::Area::new(egui::Id::unique("notice"))
                    .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -48.0))
                    .show(ctx, |ui| {
                        Frame::new()
                            .fill(theme::SANCHO_INK)
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(18, 12))
                            .show(ui, |ui| {
                                ui.label(RichText::new(text).size(13.0).color(theme::PAPER));
                            });
                    });
            }
        }
    }
}

/// What Fusion's one-key shortcuts ask for in this frame's input (doc 19 S6.4), as the commands
/// name them (R an outline, E pull up, F round over, F6 fit), and S for command search. Each key
/// is taken out of the input with its letter, so it is not also typed into the box it opens.
fn one_key_acts(i: &mut egui::InputState, commands: &[commands::Command]) -> Vec<Act> {
    let swallow = |i: &mut egui::InputState, name: &str| {
        i.events
            .retain(|e| !matches!(e, egui::Event::Text(t) if t.eq_ignore_ascii_case(name)));
    };
    let mut acts = Vec::new();
    if i.consume_key(Modifiers::NONE, Key::S) {
        swallow(i, "s");
        acts.push(Act::Search);
    }
    for c in commands {
        if let Some(k) = commands::one_key(c.key) {
            if i.consume_key(Modifiers::NONE, k) {
                swallow(i, c.key);
                acts.push(c.act);
            }
        }
    }
    acts
}

/// Puts `bytes` into the project as the entry `name`, in place of one already there.
fn put_entry(project: &mut project_file::Project, name: &str, bytes: Vec<u8>) {
    match project.others.iter_mut().find(|(n, _)| n == name) {
        Some((_, old)) => *old = bytes,
        None => project.others.push((name.to_string(), bytes)),
    }
}

/// A drag on the view while the outline panel is open: from where the press landed on the bench
/// top to where the pointer is now, it sets the panel's place and sizes (snapped, S3.12). A press
/// that misses the bench (the view looking along it, or above the horizon) draws nothing.
fn outline_drag(design: &design::Design, task: &mut tools::TaskPanel, view: &egui::Response) {
    let primary = egui::PointerButton::Primary;
    // On the bench, or on the part's top or a side when the panel draws there.
    let plane = task.plane();
    if view.drag_started_by(primary) {
        let origin = view.ctx.input(|i| i.pointer.press_origin());
        task.drag_from = origin.and_then(|at| design.on_sketch(view.rect, at, &plane));
    }
    if view.dragged_by(primary) {
        let now = view
            .interact_pointer_pos()
            .and_then(|at| design.on_sketch(view.rect, at, &plane));
        if let (Some(a), Some(b)) = (task.drag_from, now) {
            task.drag(a, b);
        }
    }
    if view.drag_stopped() {
        task.drag_from = None;
    }
}

/// A click on the view while the hole panel is open: where it lands on the part's top plane
/// places the hole (snapped, measured from the edges). A click off the part says so in the panel.
fn hole_click(design: &design::Design, task: &mut tools::TaskPanel, view: &egui::Response) {
    let Some(z) = task.top.as_ref().map(|t| t.z) else {
        return;
    };
    if !view.clicked_by(egui::PointerButton::Primary) {
        return;
    }
    if let Some(p) = view
        .interact_pointer_pos()
        .and_then(|at| design.on_plane(view.rect, at, z))
    {
        task.place(p);
    }
}

/// The pointer over the view while "Shape from points" is open: where it lands on the drawing
/// level is the next corner's place (shown), and a click puts a corner there.
fn corner_click(design: &design::Design, task: &mut tools::TaskPanel, view: &egui::Response) {
    let plane = task.plane();
    task.point_at(
        view.hover_pos()
            .and_then(|at| design.on_sketch(view.rect, at, &plane)),
    );
    if view.clicked_by(egui::PointerButton::Primary) {
        if let Some(p) = view
            .interact_pointer_pos()
            .and_then(|at| design.on_sketch(view.rect, at, &plane))
        {
            task.add_corner(p);
        }
    }
}

/// The workshop's tools that can be used, each its taxonomy kind and its name (tools only wished
/// for left out): what a joint's panel says it is made with. None when there is no workshop yet.
fn workshop_tools() -> Vec<(String, String)> {
    quest_screen::library_path()
        .filter(|path| path.exists())
        .and_then(|path| mk_inventory::library::Library::open(&path).ok())
        .and_then(|library| library.tools().ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|t| t.access != mk_inventory::taxonomy_data::Access::Wishlist)
        .map(|t| (t.kind, t.label))
        .collect()
}

/// A click on the view while a joint's panel is open: the part under the pointer (the engine's
/// exact pick, so a part behind another is never taken) fills the chooser whose turn it is.
fn part_click(design: &mut design::Design, task: &mut tools::TaskPanel, view: &egui::Response) {
    if !view.clicked_by(egui::PointerButton::Primary) {
        return;
    }
    if let Some(name) = view
        .interact_pointer_pos()
        .and_then(|at| design.body_at(view.rect, at))
    {
        task.pick_part(&name);
    }
}

/// The pointer over the view while "Round over" picks edges: the edge under it is shown, found
/// again only when the pointer moves (each look is one exact ray against the part), and a click
/// picks it or puts it back.
fn edge_click(design: &mut design::Design, task: &mut tools::TaskPanel, view: &egui::Response) {
    if !task.picks_edges() {
        task.hover = None;
        return;
    }
    let Some(body) = task.top.as_ref().map(|t| t.body.clone()) else {
        return;
    };
    let moved = view.ctx.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
    let clicked = view.clicked_by(egui::PointerButton::Primary);
    match view.hover_pos() {
        None => task.hover = None,
        Some(at) if moved || clicked => task.hover = design.edge_at(view.rect, at, &body),
        Some(_) => {}
    }
    if clicked {
        if let Some(edge) = task.hover {
            task.toggle(edge);
        }
    }
}

/// Opens `path` in the program the computer opens that kind of file with.
fn open_file(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut command = std::process::Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command.arg(path).spawn().map(|_| ())
}

/// The edge or corner a marking menu is open on, drawn as Round shows the edge under the
/// pointer: the edge in a plain line, a corner as a dot. Nothing for a face or empty space.
fn paint_under(
    painter: &egui::Painter,
    under: design::Under,
    p: &theme::Palette,
    to_screen: impl Fn((f64, f64, f64)) -> Option<egui::Pos2>,
) {
    match under {
        design::Under::Edge(edge) => {
            let shown: Option<Vec<_>> = edge.polyline().iter().map(|&q| to_screen(q)).collect();
            if let Some(shown) = shown {
                painter.add(egui::Shape::line(
                    shown,
                    egui::Stroke::new(theme::line::EDGE, p.ink),
                ));
            }
        }
        design::Under::Corner { at, .. } => {
            if let Some(c) = to_screen(at) {
                painter.circle_filled(c, 3.5, p.ink);
            }
        }
        design::Under::Face | design::Under::Space => {}
    }
}

/// Where `--marking` opens the menu on the newest part (mm): just inside the middle of its front
/// top edge (`edge`), its front right top corner (`corner`), the middle of its top (`face`), or
/// clear of it on the bench (`space`).
fn marking_spot(design: &mut design::Design, kind: &str) -> Option<(f64, f64, f64)> {
    let top = design.top()?;
    let (w, d) = (top.max.0 - top.min.0, top.max.1 - top.min.1);
    let middle = ((top.min.0 + top.max.0) / 2.0, (top.min.1 + top.max.1) / 2.0);
    match kind {
        "edge" => Some((middle.0, top.min.1 + d * 0.02, top.z)),
        "corner" => Some((top.max.0 - w * 0.01, top.min.1 + d * 0.01, top.z)),
        "face" => Some((middle.0, middle.1, top.z)),
        "space" => Some((top.max.0 + w * 0.4, top.min.1 - d * 0.4, top.base)),
        _ => None,
    }
}

/// When a project file was last saved, for the opening screen ("saved today").
fn saved_when(modified: Option<std::time::SystemTime>, now: std::time::SystemTime) -> String {
    match modified.and_then(|m| now.duration_since(m).ok()) {
        None => "saved".into(),
        Some(age) => match age.as_secs() / 86_400 {
            0 => "saved today".into(),
            1 => "saved yesterday".into(),
            days => format!("saved {days} days ago"),
        },
    }
}

/// Writes an egui image as a PNG.
fn save_png(image: &egui::ColorImage, path: &std::path::Path) -> Result<(), String> {
    let [w, h] = image.size;
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
    let width = u32::try_from(w).map_err(|e| e.to_string())?;
    let height = u32::try_from(h).map_err(|e| e.to_string())?;
    let buffer = image::RgbaImage::from_raw(width, height, bytes)
        .ok_or_else(|| "the picture's size and pixels disagree".to_string())?;
    buffer.save(path).map_err(|e| e.to_string())
}

impl eframe::App for MakerApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.applied != Some(self.look) {
            theme::apply(&ctx, self.look);
            self.applied = Some(self.look);
        }
        let now = ctx.input(|i| i.time);
        self.frames = self.frames.saturating_add(1);
        if self.first_frame.is_none() {
            self.first_frame = Some(self.launch.started.elapsed());
            if self.adapter.is_none() {
                self.adapter = frame.wgpu_render_state().map(|rs| {
                    let info = rs.adapter.get_info();
                    format!("{} \u{b7} {:?}", info.name, info.backend)
                });
            }
            self.maximize_at = self.launch.maximize_after.map(|d| now + d.as_secs_f64());
        }
        // A backend counts as working once a few frames have gone to the screen.
        if self.frames < 4 {
            ctx.request_repaint();
        } else if self.frames == 4 {
            if let Some(c) = &self.launch.graphics {
                graphics::mark_ok(c);
            }
        }
        if let Some(at) = self.maximize_at {
            if now >= at {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                self.maximize_at = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        // `--screenshot PATH`: the real window, drawn by the real renderer, saved as a PNG.
        if let Some(path) = self.launch.screenshot.clone() {
            use std::sync::atomic::Ordering;
            if self.shot_done.load(Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if self.frames == SCREENSHOT_AFTER_FRAMES {
                let done = self.shot_done.clone();
                let repaint = ctx.clone();
                let callback = egui::ScreenshotCallback::new(move |image| {
                    match save_png(&image, &path) {
                        Ok(()) => eprintln!("makercad: wrote {}", path.display()),
                        Err(e) => eprintln!("makercad: {}: {e}", path.display()),
                    }
                    done.store(true, Ordering::SeqCst);
                    repaint.request_repaint();
                });
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(callback));
            }
            ctx.request_repaint();
        }
        // `--spin SECONDS`: turn the view a little every frame, then report the frame times.
        if let (Some(seconds), Screen::Design) = (self.launch.spin, self.screen) {
            if self.frames > SCREENSHOT_AFTER_FRAMES && !self.spin.reported {
                if let Some(design) = self.design.as_mut() {
                    design.turn(4.0);
                }
                self.spin.times.push(now);
                let first = self.spin.times.first().copied().unwrap_or(now);
                if now - first >= seconds {
                    eprintln!("makercad: spin: {}", self.spin.report());
                    self.spin.reported = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            ctx.request_repaint();
        }

        // Shortcuts: Ctrl+K anywhere; undo and redo when no text field has the keyboard.
        let mut acts: Vec<Act> = Vec::new();
        let typing = ctx.egui_wants_keyboard_input();
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND, Key::K) {
                acts.push(Act::Search);
            }
            if self.screen == Screen::Design && i.consume_key(Modifiers::COMMAND, Key::S) {
                acts.push(Act::Save);
            }
            if !typing && !self.search.open && self.screen == Screen::Design {
                if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                    || i.consume_key(Modifiers::COMMAND, Key::Y)
                {
                    acts.push(Act::Redo);
                } else if i.consume_key(Modifiers::COMMAND, Key::Z) {
                    acts.push(Act::Undo);
                }
                // Fusion's one-key shortcuts (doc 19 S6.4), as the commands name them: R draws
                // an outline, E pulls it up, F rounds over, F6 fits the view.
                if self.design.is_some() {
                    acts.extend(one_key_acts(i, &self.commands));
                }
            }
        });
        for act in acts.drain(..) {
            self.run(act, now);
        }

        let palette = self.look.palette();
        let design_open = self.screen == Screen::Design && self.design.is_some();
        let details = self.status_line();
        let backend = self
            .launch
            .graphics
            .as_ref()
            .map_or_else(|| "no window".to_string(), |c| c.backend.clone());
        let sancho_mm = self
            .design
            .as_ref()
            .filter(|_| design_open)
            .and_then(design::Design::sancho_height_mm);
        {
            let meter = self
                .cut
                .as_ref()
                .filter(|_| design_open)
                .map(|c| match &c.done {
                    Some(done) => format!("cut on {}", done.on),
                    None => c.plan.meter(&c.sources).join(" \u{b7} "),
                })
                .filter(|m| !m.is_empty());
            // Where it goes, said in a few words while a space is.
            let fit = self.design.as_ref().filter(|_| design_open).and_then(|d| {
                let space = d.space?;
                let (lo, hi) = d.extent()?;
                let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
                Some(space::fit_short(&space::fit(size, &space)))
            });
            let status = shell::StatusModel {
                units: self.units_now(),
                document: self.project.is_some(),
                sancho_mm,
                backend: &backend,
                details: &details,
                design: design_open,
                meter: meter.as_deref(),
                fit: fit.as_deref(),
            };
            let mut kit = shell::Kit::new(self.look, &mut self.icons);
            egui::Panel::bottom("status")
                .frame(
                    Frame::new()
                        .fill(palette.bg2)
                        .inner_margin(Margin::symmetric(16, 4))
                        .stroke(Stroke::new(1.0, palette.line)),
                )
                .show(ui, |ui| {
                    acts.extend(shell::status_bar(ui, &mut kit, &status))
                });
        }
        for act in acts.drain(..) {
            self.run(act, now);
        }

        if design_open {
            self.design_screen(ui, now);
        } else if self.screen == Screen::Quest && self.quest.is_some() {
            self.quest_screen(ui, now);
        } else if self.screen == Screen::Workshop && self.workshop.is_some() {
            self.workshop_screen(ui);
        } else {
            self.home_screen(ui, &ctx, now);
        }
        self.windows(&ctx);
        self.finish_window(&ctx, now);
        let mut kit = shell::Kit::new(self.look, &mut self.icons);
        let found = shell::search_window(
            &ctx,
            &mut kit,
            &mut self.search,
            &self.commands,
            design_open,
        );
        if let Some(act) = found {
            self.run(act, now);
        }
        self.show_notice(&ctx, now);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        // A screenshot run leaves the settings alone; so does a `--look` start the person didn't
        // change (2026-11-19: a Night Workshop screenshot turned the next start dark).
        if self.launch.screenshot.is_some() {
            return;
        }
        storage.set_string(UNITS_KEY, self.units.key().to_string());
        // A `--direct` start the person did not change leaves their saved mode alone.
        if !(self.launch.direct && !self.guided) {
            let mode = if self.guided { "guided" } else { "direct" };
            storage.set_string(MODE_KEY, mode.to_string());
        }
        let steps = if self.steps_shown { "shown" } else { "hidden" };
        storage.set_string(STEPS_KEY, steps.to_string());
        if self.launch.look != Some(self.look) {
            storage.set_string(LOOK_KEY, self.look.key().to_string());
        }
    }
}

impl MakerApp {
    /// "Start something new": the Quest, until it is confirmed or cancelled.
    fn quest_screen(&mut self, ui: &mut egui::Ui, now: f64) {
        let palette = self.look.palette();
        let Some(np) = self.quest.as_mut() else {
            self.screen = Screen::Home;
            return;
        };
        let action = egui::CentralPanel::default()
            .frame(Frame::NONE)
            .show(ui, |ui| quest_screen::show(ui, np, &palette))
            .inner;
        match action {
            Some(quest_screen::QuestAction::Cancel) => {
                self.quest = None;
                self.screen = Screen::Home;
            }
            Some(quest_screen::QuestAction::Create) => {
                let text = self.create_project(false);
                self.notice = Some((text, now + 8.0));
            }
            Some(quest_screen::QuestAction::SkipToDesigning) => {
                let text = self.create_project(true);
                self.notice = Some((text, now + 8.0));
            }
            None => {}
        }
    }

    /// A new Quest, with the maker's workshop read from the library when it can be.
    fn new_quest(&self) -> quest_screen::NewProject {
        let mut quest = quest_screen::NewProject::new(self.units != Units::Mm);
        if let Some(path) = quest_screen::library_path() {
            match quest_screen::Workshop::open(&path) {
                Ok(workshop) => quest.workshop = workshop,
                Err(e) => eprintln!("makercad: the workshop library could not be read: {e}"),
            }
        }
        quest
    }

    /// Makes the project the Quest describes, saves it, and opens it on an empty design.
    /// Returns what to tell the person.
    fn create_project(&mut self, skip_rest: bool) -> String {
        let Some(np) = self.quest.as_mut() else {
            return "There is no new project to make.".into();
        };
        let created = match np.finish(skip_rest) {
            Ok(created) => created,
            Err(e) => return format!("Not made: {e}"),
        };
        let mut project = match project_file::Project::new(&created.name, &created.goal) {
            Ok(project) => project,
            Err(e) => return format!("Not made: {e}"),
        };
        project.file = project_file::free_file_name(&self.projects_dir, &created.name);
        project.intent.deadline = created.deadline.map(|due| mk_project::project::Deadline {
            due,
            windows: Vec::new(),
            milestones: Vec::new(),
        });
        project.intent.budget = created.budget.clone();
        project.manifest.environments = created.environments.clone();
        project.set_units(created.units);
        project.others.push((
            quest_screen::INVENTORY_ENTRY.to_string(),
            created.inventory.clone(),
        ));
        let empty = serde_json::json!({ "commands": [] });
        let mut design = match design::Design::from_script(&created.name, &empty) {
            Ok(design) => design,
            Err(e) => return format!("Not made: the empty design did not start ({e})."),
        };
        design.about = (project.intent.goal != project_file::UNSTATED_GOAL)
            .then(|| project.intent.goal.clone());
        let saved = design
            .design_bytes()
            .and_then(|bytes| project.save(&self.projects_dir, &bytes));
        let file = project.file.clone();
        self.design = Some(design);
        self.project = Some(project);
        self.quest = None;
        self.screen = Screen::Design;
        self.env = Env::Design;
        self.refresh_projects();
        let mut text = match saved {
            Ok(_) => format!("{} is made and saved as {file}.", created.name),
            Err(e) => format!("{} is made, but not saved yet: {e}", created.name),
        };
        if let Some(scale) = created.scale {
            text.push_str(&format!(" {} scale.", scale.name()));
        }
        if !created.outstanding.is_empty() {
            text.push_str(&format!(
                " {} questions are still open for later.",
                created.outstanding.len()
            ));
        }
        // What was typed into the Quest is the project's own (D30); say so once.
        let materials = workshop_screen::local_materials(&created.inventory).len();
        let tools = workshop_screen::local_tools(&created.inventory).len();
        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let own = match (materials, tools) {
            (0, 0) => None,
            (m, 0) => Some((plural(m, "material line", "material lines"), m)),
            (0, t) => Some((plural(t, "tool", "tools"), t)),
            (m, t) => Some((
                format!(
                    "{} and {}",
                    plural(m, "material line", "material lines"),
                    plural(t, "tool", "tools")
                ),
                m + t,
            )),
        };
        if let Some((what, n)) = own {
            text.push_str(&format!(
                " {what} {} only for this project; what is left can be offered to your workshop \
                 when it is finished.",
                if n == 1 { "is" } else { "are" },
            ));
        }
        text
    }

    /// The opening screen.
    fn home_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: f64) {
        let palette = self.look.palette();

        let ppp = ctx.pixels_per_point();
        let mut home_icons = HomeIcons::default();
        for (id, points) in HomeIcons::WANTED {
            let px = (points * ppp).round().clamp(1.0, 512.0) as u32;
            let texture = self.icons.get(ctx, id, self.look, px);
            match id {
                "app.settings" => home_icons.settings = texture,
                "app.help" => home_icons.help = texture,
                "app.new" => home_icons.new = texture,
                "app.open" => home_icons.open = texture,
                _ => home_icons.workshop = texture,
            }
        }
        let keep_going = self
            .keep_going
            .as_ref()
            .map(|(a, b)| (a.as_str(), b.as_str()));
        let workshop_line = self.workshop_line();
        let model = HomeModel {
            palette,
            icons: home_icons,
            recents: &self.recents,
            keep_going,
            workshop_line,
            sancho_says: &self.sancho_says,
            sancho_height_mm: 1680.0,
        };
        let action = egui::CentralPanel::default()
            .frame(Frame::NONE)
            .show(ui, |ui| home::show(ui, &model))
            .inner;
        if let Some(action) = action {
            self.act(action, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{commands, design, hole_click, one_key_acts, outline_drag, tools, Act, Spin};
    use egui::{pos2, vec2, Event, Key, Modifiers, PointerButton, Pos2, Rect, Sense};
    use mk_units::system::System;

    /// What the design screen does with the view's response while a panel is open.
    type Handler = fn(&design::Design, &mut tools::TaskPanel, &egui::Response);

    /// Plays pointer events through egui, one frame each, over a view that fills an 800 x 600
    /// window, and hands every frame's response to `handle` as the design screen does.
    fn play(
        design: &design::Design,
        task: &mut tools::TaskPanel,
        view: Rect,
        frames: Vec<Vec<Event>>,
        handle: Handler,
    ) {
        let ctx = egui::Context::default();
        for (i, events) in frames.into_iter().enumerate() {
            let input = egui::RawInput {
                screen_rect: Some(view),
                time: Some(i as f64 * 0.05),
                events,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                let (_, response) =
                    ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                handle(design, task, &response);
            })
            .drop_without_applying_deltas();
        }
    }

    fn press(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::default(),
        }
    }

    /// R opens the outline, as in Fusion, and the "r" is not typed anywhere; a chord or another
    /// key opens nothing.
    #[test]
    fn a_fusion_key_opens_its_tool_and_is_not_also_typed() {
        let cmds = commands::all(&[]);
        let ctx = egui::Context::default();
        let key = |key: Key, modifiers: Modifiers| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let frame = |events: Vec<Event>| {
            let mut got = Vec::new();
            let mut left = 0;
            ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    got = ui.ctx().input_mut(|i| one_key_acts(i, &cmds));
                    left = ui.ctx().input(|i| {
                        i.events
                            .iter()
                            .filter(|e| matches!(e, Event::Text(_)))
                            .count()
                    });
                },
            )
            .drop_without_applying_deltas();
            (got, left)
        };
        let (acts, left) = frame(vec![key(Key::R, Modifiers::NONE), Event::Text("r".into())]);
        assert_eq!(acts, vec![Act::OpenTool(tools::Tool::Outline)]);
        assert_eq!(left, 0, "the r is not typed");
        let (acts, _) = frame(vec![key(Key::F6, Modifiers::NONE)]);
        assert_eq!(acts, vec![Act::FitView]);
        let (acts, _) = frame(vec![key(Key::S, Modifiers::NONE)]);
        assert_eq!(acts, vec![Act::Search]);
        let (acts, left) = frame(vec![key(Key::R, Modifiers::CTRL), Event::Text("x".into())]);
        assert!(acts.is_empty(), "Ctrl+R is not R");
        assert_eq!(left, 1, "other typing is left alone");
        let (acts, _) = frame(vec![key(Key::Z, Modifiers::NONE)]);
        assert!(acts.is_empty(), "Z has no shortcut");
    }

    /// The drag the way a hand makes it: the press, two moves, the release. The panel ends up
    /// holding the snapped rectangle between the two bench points, and a right-drag (it turns
    /// the view) draws nothing.
    #[test]
    fn a_drag_on_the_view_fills_in_the_outline_panel() {
        let design = design::Design::from_script("Drag", &serde_json::json!({ "commands": [] }))
            .expect("an empty design");
        let view = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let a = design
            .on_screen(view, (-100.0, -50.0, 0.0))
            .expect("on screen");
        let b = design
            .on_screen(view, (100.0, 60.0, 0.0))
            .expect("on screen");
        let half = pos2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let gesture = |button| {
            vec![
                vec![Event::PointerMoved(a)],
                vec![press(a, button, true)],
                vec![Event::PointerMoved(half)],
                vec![Event::PointerMoved(b)],
                vec![press(b, button, false)],
                vec![],
            ]
        };

        let mut task = tools::TaskPanel::new(tools::Tool::Outline, System::Metric);
        let primary = gesture(PointerButton::Primary);
        play(&design, &mut task, view, primary, outline_drag);
        assert_eq!(task.preview(), Some(((0.0, 5.0), 200.0, 110.0)));
        assert_eq!(task.drag_from, None, "the drag is over");

        // The same gesture with the circle: its middle where the press was, its reach to where
        // the pointer let go (228 mm, snapped to 230).
        let mut circle = tools::TaskPanel::new(tools::Tool::Circle, System::Metric);
        let primary = gesture(PointerButton::Primary);
        play(&design, &mut circle, view, primary, outline_drag);
        assert_eq!(circle.circle_preview(), Some(((-100.0, -50.0), 460.0)));

        let mut moved = tools::TaskPanel::new(tools::Tool::Outline, System::Metric);
        let secondary = gesture(PointerButton::Secondary);
        play(&design, &mut moved, view, secondary, outline_drag);
        assert_eq!(moved.preview(), Some(((0.0, 0.0), 300.0, 200.0)));
    }

    /// A click on the board's top, the way a hand makes it (press and release in one place),
    /// places the hole there, measured from the edges and snapped; a click off the board says so
    /// and moves nothing.
    #[test]
    fn a_click_on_the_part_places_the_hole() {
        let mut design =
            design::Design::from_script("Click", &serde_json::json!({ "commands": [] }))
                .expect("an empty design");
        design
            .draw_outline((0.0, 0.0), 300.0, 200.0)
            .expect("draws");
        design.make_solid(18.0).expect("pulls up");
        let top = design.top().expect("a part");
        let view = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let click = |at: Pos2| {
            vec![
                vec![Event::PointerMoved(at)],
                vec![press(at, PointerButton::Primary, true)],
                vec![press(at, PointerButton::Primary, false)],
                vec![],
            ]
        };

        let mut task = tools::TaskPanel::hole(top, System::Metric);
        // 37 mm from the left edge and 142 mm from the front, on the top 18 mm up.
        let on_top = design.on_screen(view, (-113.0, 42.0, 18.0)).expect("seen");
        play(&design, &mut task, view, click(on_top), hole_click);
        let texts: Vec<&str> = task.rows.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(texts, ["5 mm", "40 mm", "140 mm", "9 mm"]);
        assert_eq!(task.refused, None);

        let off = design.on_screen(view, (200.0, 0.0, 18.0)).expect("seen");
        play(&design, &mut task, view, click(off), hole_click);
        assert!(task.refused.is_some(), "a click off the part says so");
        assert_eq!(task.rows[1].text, "40 mm", "and moves nothing");
    }

    #[test]
    fn the_spin_report_reads_the_frame_intervals() {
        // 11 frames 20 ms apart, then one slow frame of 100 ms.
        let mut times: Vec<f64> = (0..11).map(|i| f64::from(i) * 0.020).collect();
        times.push(0.300);
        let report = Spin {
            times,
            reported: false,
        }
        .report();
        assert!(report.starts_with("11 frames in 0.3 s"), "{report}");
        assert!(report.contains("median 20.0 ms"), "{report}");
        assert!(report.contains("p95 100.0 ms"), "{report}");
        assert!(report.contains("(37 FPS)"), "{report}");
        assert_eq!(Spin::default().report(), "no frames measured");
    }
}
