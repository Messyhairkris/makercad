//! The Design workspace: SolidCraft's engine and kernel modelling inside MakerCAD's shell (P1).
//!
//! A design is an engine [`Session`]; every change goes through its command surface
//! (`Session::execute`), the same commands SolidCraft's app, its MCP server and the Crew use.
//!
//! **Drawing.** SolidCraft's viewport pipelines are installed once in the window's own renderer
//! (`solidcraft_viewport_egui::install`) and every frame hands them a [`Frame`]: the camera and the
//! scene's key, in an egui paint callback, so the model is drawn straight into the window's render
//! pass. The scene (design, stage, Sancho) is built and uploaded only when it changes: the design
//! changes, Sancho is shown or hidden, or a camera move ends on the floor stage, whose ground grid
//! follows the camera. Turning the view builds and uploads nothing (2026-11-21; it used to draw a
//! picture, read it back and upload it as a texture on every change, about 80–140 ms a frame
//! here). Without a GPU render state the CPU rasterizer draws a picture as before.
//!
//! **Stage.** Sancho stands beside the design at true size (decision D27). A small part sits on a
//! workbench with Sancho on the floor beside it; a big one stands on the floor with him
//! ([`crate::stage`]). The opening view frames all of it; "Fit view" frames the design.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use eframe::egui_wgpu;
use egui::{pos2, Color32, PointerButton, Rect, Sense, TextureOptions};
use serde_json::Value;
use solidcore_record::Vec3;
use solidcraft_engine::Session;
use solidcraft_viewport::hatch::HATCH_COLOURS;
use solidcraft_viewport::vec::Bounds;
use solidcraft_viewport::{
    Camera, CameraAnim, Rgb, Scene, StandardView, MAX_SECTION_PLANES, SECTION_CAP,
};
use solidcraft_viewport_gpu::view::{Frame, GpuTarget, Renderer, SceneSlot};

use crate::scale_figure::ScaleFigure;
use crate::stage;
use crate::theme::Palette;

/// How the view is drawn.
enum Drawing {
    /// Not decided yet (the first frame decides).
    Undecided,
    /// SolidCraft's viewport pipelines in the window's render pass.
    Window,
    /// SolidCraft's CPU rasterizer, as a picture (no GPU render state).
    Cpu,
}

/// The scene as last built for the GPU: its key and geometry (uploaded once per key), what it
/// spans, its section, and the camera its ground grid was laid out for.
struct Built {
    key: u64,
    slot: SceneSlot,
    bounds: Bounds,
    clip: [[f32; 4]; MAX_SECTION_PLANES],
    clip_hatch: [usize; MAX_SECTION_PLANES],
    cap: [f32; 4],
    hatch: [[f32; 3]; HATCH_COLOURS],
    camera: Camera,
    grid: bool,
}

/// An open design.
pub struct Design {
    /// Its name, for the top bar.
    pub name: String,
    /// One line on what it is, for an example ("Parametric plate with fillets, …").
    pub about: Option<String>,
    session: Session,
    camera: Camera,
    drawing: Drawing,
    built: Option<Built>,
    next_key: u64,
    /// The design or its scenery changed: the scene is built again before the next frame.
    scene_dirty: bool,
    /// CPU drawing only: the picture and whether it needs drawing again.
    texture: Option<egui::TextureHandle>,
    picture_dirty: bool,
    drawn_px: [u32; 2],
    /// How long building the design took, in ms (running its commands through the kernel).
    pub build_ms: f64,
    /// How long the last scene took to build, in ms (design, stage and Sancho into the viewport's
    /// geometry); on the CPU, the whole picture.
    pub last_draw_ms: Option<f64>,
    /// What draws the view.
    pub renderer: String,
    /// The last error, shown over the view.
    pub error: Option<String>,
    /// Sancho, the scale figure; `None` if his figure could not be read (said once on stderr).
    sancho: Option<ScaleFigure>,
    show_sancho: bool,
    /// [`Design::turn`] moved the camera since the last frame.
    turning: bool,
    /// When the camera last moved: the view is drawn plainly until it has been still for
    /// [`STILL_AFTER`], then once supersampled ([`still_ssaa`]).
    last_move: Option<Instant>,
    /// The design has a body (kept up to date each time the scene is built), for the step strip.
    body: bool,
    /// A view asked for since the last frame: the next frame starts the turn toward it.
    glide_to: Option<Camera>,
    /// The turn toward a view the person asked for, in progress (SolidCraft's eased camera move).
    glide: Option<CameraAnim>,
    /// Where the last outline was drawn.
    outline_on: Plane,
    /// A number that moves on every change (each command and each group, undo and redo
    /// included), drawn from one counter for every design, so another design never has the same
    /// one: what was worked out from it is stale when this moves.
    edits: u64,
    /// Which design this is, from the same counter: another design is another number.
    id: u64,
    /// The measuring system the bench's mat is ruled in (the project's).
    mat: mk_units::system::System,
    /// Answers given outside the engine that Undo still covers ([`Answer`]), oldest first, each
    /// with where the engine's history stood when it was given.
    answers: Vec<Given>,
    /// Answers Undo took back, for Redo, the last taken back last.
    answers_undone: Vec<Given>,
    /// The space it has to fit in, when one was said ("Where it fits").
    pub space: Option<crate::space::Space>,
    /// The joints' instructions, each kept by the name of its first step (doc 21 §21.4); those
    /// whose step is built are [`Design::joints`].
    pub joint_notes: Vec<JointNote>,
}

/// An answer the journey takes outside SolidCraft's engine that Undo covers all the same (doc 19
/// S10.13: every answer is one undo step), taken back and put back in turn with the engine's own
/// steps. The app does the putting back ([`Design::undo`] hands it the answer).
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// What it is called and what it is for (the design's name and its one line), before the
    /// answer and after it.
    Intent {
        before: (String, Option<String>),
        after: (String, Option<String>),
    },
    /// A stage skipped (S5.4).
    Skip(crate::journey::Stage),
    /// The space it has to fit in, before and after (`None`: no fixed space).
    Space {
        before: Option<crate::space::Space>,
        after: Option<crate::space::Space>,
    },
}

impl Answer {
    /// The step's name, for the undo button and the notice ("Undone: What it is for").
    pub fn label(&self) -> String {
        match self {
            Answer::Intent { .. } => crate::journey::Stage::Intent.shown().to_string(),
            Answer::Skip(stage) => format!("Skip \u{201c}{}\u{201d}", stage.shown()),
            Answer::Space { .. } => crate::space::HEADING.to_string(),
        }
    }
}

/// An answer, its name, and where the engine's history stood when it was given.
#[derive(Clone, Debug)]
struct Given {
    answer: Answer,
    label: String,
    mark: Mark,
}

/// Where the engine's history stands for the part undo works on: how many steps it holds, and
/// which is the newest (by the design it keeps). An answer is the newest step for as long as
/// this has not moved.
type Mark = (usize, usize);

/// Where [`Design::edits`] numbers come from.
static EDITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_edit() -> u64 {
    EDITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// How long the view must stay still before it is drawn with smooth edges.
const STILL_AFTER: std::time::Duration = std::time::Duration::from_millis(250);

impl Design {
    /// A design built by running `script` (`{"commands": [{"command", "params"}, ...]}`), the way
    /// SolidCraft builds its samples.
    pub fn from_script(name: &str, script: &Value) -> Result<Self, String> {
        let started = Instant::now();
        let mut session = Session::default();
        let steps = script
            .get("commands")
            .and_then(Value::as_array)
            .ok_or("the script has no commands")?;
        for step in steps {
            let id = step
                .get("command")
                .and_then(Value::as_str)
                .ok_or("a step has no command")?;
            let params = step
                .get("params")
                .cloned()
                .unwrap_or_else(|| Value::Object(Default::default()));
            session
                .execute(id, &params)
                .map_err(|e| format!("{id}: {e}"))?;
        }
        Self::from_session(name, session, started)
    }

    /// A design read from SolidCraft design bytes, as [`Design::design_bytes`] writes them (or a
    /// SolidCraft `.sc` or `.json` design file's bytes). Its timeline is evaluated again.
    pub fn from_design_bytes(name: &str, bytes: &[u8]) -> Result<Self, String> {
        let started = Instant::now();
        let doc = solidcraft_io::read_design(bytes).map_err(|e| e.to_string())?;
        Self::from_session(name, Session::new(doc), started)
    }

    /// The design in SolidCraft's own design container, as its Save writes it: the document
    /// with what is hidden put back (the session keeps that apart from the document).
    pub fn design_bytes(&self) -> Result<Vec<u8>, String> {
        let mut doc = (*self.session.doc).clone();
        doc.visibility = self.session.visibility.clone();
        solidcraft_io::write_design_container(&doc).map_err(|e| e.to_string())
    }

    fn from_session(name: &str, session: Session, started: Instant) -> Result<Self, String> {
        let camera = solidcraft_engine::view::home_camera(&session).map_err(|e| e.to_string())?;
        let build_ms = started.elapsed().as_secs_f64() * 1000.0;
        let sancho = match ScaleFigure::placeholder(f64::from(mk_sancho::DEFAULT_HEIGHT_M) * 1000.0)
        {
            Ok(figure) => Some(figure),
            Err(e) => {
                eprintln!("makercad: Sancho is not shown: {e}");
                None
            }
        };
        let body = has_bodies(&session);
        let mut design = Self {
            name: name.into(),
            about: None,
            body,
            session,
            camera,
            drawing: Drawing::Undecided,
            built: None,
            next_key: 1,
            scene_dirty: true,
            texture: None,
            picture_dirty: true,
            drawn_px: [0, 0],
            build_ms,
            last_draw_ms: None,
            renderer: String::new(),
            error: None,
            sancho,
            show_sancho: true,
            turning: false,
            last_move: None,
            glide_to: None,
            glide: None,
            outline_on: Plane::BENCH,
            edits: next_edit(),
            id: next_edit(),
            mat: mk_units::system::System::Metric,
            answers: Vec::new(),
            answers_undone: Vec::new(),
            space: None,
            joint_notes: Vec::new(),
        };
        design.home_view();
        Ok(design)
    }

    /// SolidCraft's first sample, the plate with fillets, two holes and a bored boss.
    pub fn sample() -> Result<Self, String> {
        Self::example(0)
    }

    /// SolidCraft's sample number `index` ([`examples`]), built by its own script.
    pub fn example(index: usize) -> Result<Self, String> {
        let sample = solidcraft_engine::sample::samples()
            .into_iter()
            .nth(index)
            .ok_or_else(|| format!("SolidCraft has no example {}", index + 1))?;
        let mut design = Self::from_script(sample.name, &(sample.script)())?;
        design.about = Some(sample.about.to_string());
        Ok(design)
    }

    /// Looks at the design from one side (or the corner), framed on the design alone.
    pub fn look_from(&mut self, side: StandardView) {
        let Ok(mut camera) = solidcraft_engine::view::home_camera(&self.session) else {
            return;
        };
        camera.set_view(side);
        if let Some((min, max)) = design_box(&self.session) {
            let mut b = Bounds::EMPTY;
            b.add(min);
            b.add(max);
            camera.fit(&b);
        }
        self.set_camera(camera);
    }

    /// What Undo would take back ("Bore", "What it is for"), if anything: the newest answer while
    /// no step has been taken since it, else the engine's own history.
    pub fn undo_label(&self) -> Option<&str> {
        match self.answers.last() {
            Some(given) if given.mark == self.mark() => Some(&given.label),
            _ => step_label(&self.session.undo, self.session.history_part()),
        }
    }

    /// What Redo would put back, if anything.
    pub fn redo_label(&self) -> Option<&str> {
        match self.answers_undone.last() {
            Some(given) if given.mark == self.mark() => Some(&given.label),
            _ => step_label(&self.session.redo, self.session.history_part()),
        }
    }

    /// Takes the last step back: the newest answer, when no step has been taken since it was
    /// given, else the engine's last step (`edit.undo`). Returns the answer taken back, for the
    /// app to put things as they were before it.
    pub fn undo(&mut self) -> Result<Option<Answer>, String> {
        if self.answers.last().is_some_and(|g| g.mark == self.mark()) {
            if let Some(given) = self.answers.pop() {
                let answer = given.answer.clone();
                self.answers_undone.push(given);
                self.edits = next_edit();
                return Ok(Some(answer));
            }
        }
        self.execute("edit.undo", &Value::Object(Default::default()))
            .map(|_| None)
    }

    /// Puts the last undone step back (an answer, or the engine's `edit.redo`). Returns the
    /// answer put back, for the app to give it again.
    pub fn redo(&mut self) -> Result<Option<Answer>, String> {
        if self
            .answers_undone
            .last()
            .is_some_and(|g| g.mark == self.mark())
        {
            if let Some(given) = self.answers_undone.pop() {
                let answer = given.answer.clone();
                self.answers.push(given);
                self.edits = next_edit();
                return Ok(Some(answer));
            }
        }
        self.execute("edit.redo", &Value::Object(Default::default()))
            .map(|_| None)
    }

    /// Records an answer given outside the engine as one undo step (see [`Answer`]). As after
    /// any new step, what was undone before it can no longer be redone.
    pub fn answered(&mut self, answer: Answer) {
        let label = answer.label();
        let mark = self.mark();
        self.answers.push(Given {
            answer,
            label,
            mark,
        });
        self.answers_undone.clear();
        let part = self.session.history_part();
        self.session.redo.retain(|step| step.part != part);
        self.edits = next_edit();
    }

    /// The design's timeline (S2.1): each feature in order, in a maker's words, with its icon;
    /// one past the timeline's marker is rolled back.
    pub fn timeline(&self) -> Vec<TimelineStep> {
        use solidcraft_doc::{FeatureKind as K, Operation};
        let marker = self.session.doc.marker;
        self.session
            .doc
            .features
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let (what, icon) = match &f.kind {
                    K::Sketch { .. } => ("a drawing", "sketch.new"),
                    K::Extrude { .. } => ("pulled up or cut", "make.extrude"),
                    K::Hole { .. }
                    | K::Cylinder {
                        operation: Operation::Cut,
                        ..
                    } => joint_step(&f.name).unwrap_or(("a hole", "make.hole")),
                    K::Fillet { .. } => ("rounded over", "make.round"),
                    K::Chamfer { .. } => ("bevelled", "make.bevel"),
                    K::Revolve { .. } => ("turned", "make.revolve"),
                    K::Combine {
                        operation: Operation::Cut,
                        ..
                    } => ("cut where another part goes in", "make.cut"),
                    K::Combine { .. } => ("joined", "make.join"),
                    K::Split { .. } => ("split", "make.split"),
                    K::Pattern { .. } => ("repeated", "make.repeat"),
                    K::Shell { .. } => ("hollowed", "make.hollow"),
                    _ => ("a step", "make.box"),
                };
                let later = marker.is_some_and(|m| i >= m);
                TimelineStep {
                    name: f.name.clone(),
                    what,
                    icon,
                    off: f.suppressed || later,
                    later,
                }
            })
            .collect()
    }

    /// How many of the design's steps are built while the timeline is rolled back (Fusion's
    /// history marker); `None` when every step is.
    pub fn rolled_back_to(&self) -> Option<usize> {
        let doc = &self.session.doc;
        doc.marker.filter(|&m| m < doc.features.len())
    }

    /// Rolls the timeline back so only its first `keep` steps are built (`None`: every step,
    /// "Play to the end"), one undo step ("Roll back", "Roll forward", "Play to the end"). A step
    /// added while it is rolled back goes in at the marker, before the later ones, and the marker
    /// moves on past it (the engine's own `timeline.roll_to`). Already there, nothing changes.
    pub fn roll_to(&mut self, keep: Option<usize>) -> Result<(), String> {
        let keep = keep.filter(|&k| k < self.session.doc.features.len());
        let now = self.rolled_back_to();
        if keep == now {
            return Ok(());
        }
        let label = match (keep, now) {
            (None, _) => "Play to the end",
            (Some(k), Some(m)) if k > m => "Roll forward",
            _ => "Roll back",
        };
        let position = keep.map_or(Value::from("end"), Value::from);
        self.run_group_with(label, |session| {
            session
                .execute(
                    "timeline.roll_to",
                    &serde_json::json!({ "position": position }),
                )
                .map(|_| ())
                .map_err(|e| format!("timeline.roll_to: {e}"))
        })
    }

    /// The box round everything drawn (mm: least corner, greatest corner), when anything is.
    pub fn extent(&self) -> Option<([f64; 3], [f64; 3])> {
        design_box(&self.session).map(|(lo, hi)| ([lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z]))
    }

    /// Where the engine's history stands (see [`Mark`]).
    fn mark(&self) -> Mark {
        let part = self.session.history_part();
        let steps = &self.session.undo;
        let newest = steps
            .iter()
            .rev()
            .find(|s| s.part == part)
            .map_or(0, |s| Arc::as_ptr(&s.doc) as usize);
        (steps.iter().filter(|s| s.part == part).count(), newest)
    }

    /// Runs one command on the design (the engine's command surface) and redraws. A new step
    /// (not an undo or a redo) means an answer taken back can no longer be put back.
    pub fn execute(&mut self, id: &str, params: &Value) -> Result<Value, String> {
        let before = self.mark();
        let result = self.session.execute(id, params).map_err(|e| e.to_string());
        if !matches!(id, "edit.undo" | "edit.redo") && self.mark() != before {
            self.answers_undone.clear();
        }
        self.body = has_bodies(&self.session);
        self.edits = next_edit();
        self.scene_dirty = true;
        self.picture_dirty = true;
        result
    }

    /// Runs `steps` (command, parameters) as **one** undo step called `label` (doc 19 S10.13: an
    /// answer in a task panel is one step, the same as a feature). If any step fails, the design
    /// goes back to how it was before the first, undo history included, and the error is returned.
    pub fn run_group(&mut self, label: &str, steps: &[(&str, Value)]) -> Result<(), String> {
        self.run_group_with(label, |session| {
            for (id, params) in steps {
                session
                    .execute(id, params)
                    .map_err(|e| format!("{id}: {e}"))?;
            }
            Ok(())
        })
    }

    /// [`Design::run_group`] for steps that depend on what the earlier ones answered: `steps`
    /// runs the engine's commands itself, and its error (already saying which command) is
    /// returned after the design goes back to how it was.
    pub fn run_group_with(
        &mut self,
        label: &str,
        steps: impl FnOnce(&mut Session) -> Result<(), String>,
    ) -> Result<(), String> {
        self.edits = next_edit();
        let history = self.mark();
        let mark = self.session.undo.len();
        let was_empty = design_box(&self.session).is_none();
        let checkpoint = self.session.checkpoint();
        if let Err(e) = steps(&mut self.session) {
            let back = self.session.restore_checkpoint(checkpoint);
            self.scene_dirty = true;
            self.picture_dirty = true;
            return Err(match back {
                Ok(()) => e,
                Err(b) => format!("{e} (and going back failed: {b})"),
            });
        }
        self.session.drop_checkpoint(checkpoint);
        // The first step's snapshot is the design before the group: keep it, name it, and let
        // the group's later steps fold into it.
        if self.session.undo.len() > mark {
            self.session.undo.truncate(mark + 1);
            if let Some(step) = self.session.undo.get_mut(mark) {
                step.label = label.to_string();
            }
        }
        // A new step: an answer taken back can no longer be put back.
        if self.mark() != history {
            self.answers_undone.clear();
        }
        self.body = has_bodies(&self.session);
        // The first thing drawn changes the stage (a small part gets the bench under it), so the
        // view is framed once then; after that the camera stays where it is (S10.12).
        if was_empty && design_box(&self.session).is_some() {
            self.home_view();
        }
        self.scene_dirty = true;
        self.picture_dirty = true;
        Ok(())
    }

    /// "Draw the outline": a `width_mm` by `depth_mm` rectangle on the XY plane (the bench top),
    /// centred on `centre` (mm), as SolidCraft's own sketch commands, one undo step. Its two sides
    /// are driven by named sizes ("width", "depth"; "width2" for a second outline), so they can
    /// be changed later in place ([`Design::set_sizes`], doc 19 S10.4).
    pub fn draw_outline(
        &mut self,
        centre: (f64, f64),
        width_mm: f64,
        depth_mm: f64,
    ) -> Result<(), String> {
        self.draw_outline_at(centre, width_mm, depth_mm, &Plane::BENCH)
    }

    /// [`Design::draw_outline`] on `plane`: the bench, a part's top (Fusion's sketch on a face,
    /// kept level with the bench so the drawing reads in the same left/right and front/back), or
    /// one of its sides, where the second size is how tall it is rather than how deep.
    pub fn draw_outline_at(
        &mut self,
        centre: (f64, f64),
        width_mm: f64,
        depth_mm: f64,
        plane: &Plane,
    ) -> Result<(), String> {
        let taken = self.size_names();
        let width = free_name(&taken, "width");
        let (second, note) = if plane.is_level() {
            ("depth", "Depth (front to back)")
        } else {
            ("tall", "How tall (up the side)")
        };
        let depth = free_name(&taken, second);
        let sketch = self.free_feature_name("Outline");
        let (hw, hd) = (width_mm / 2.0, depth_mm / 2.0);
        let done = self.run_group(
            crate::journey::OUTLINE_VERB,
            &[
                size_param(&width, width_mm, "Width (left to right)"),
                size_param(&depth, depth_mm, note),
                ("sketch.create", plane.sketch(&sketch)),
                (
                    "sketch.rectangle.two_point",
                    serde_json::json!({
                        "p0": [centre.0 - hw, centre.1 - hd],
                        "p1": [centre.0 + hw, centre.1 + hd]
                    }),
                ),
                // The rectangle's first side runs left to right, its second front to back.
                (
                    "sketch.dimension",
                    serde_json::json!({"entities": ["l1"], "value": width}),
                ),
                (
                    "sketch.dimension",
                    serde_json::json!({"entities": ["l2"], "value": depth}),
                ),
                ("sketch.finish", serde_json::json!({})),
            ],
        );
        if done.is_ok() {
            self.outline_on = *plane;
        }
        done
    }

    /// "Draw a circle": a round outline `diameter_mm` across on the bench top, centred on
    /// `centre` (mm), one undo step; its diameter a named size ("diameter", "diameter2"), so it
    /// can be changed later in place. "Make it solid" pulls it up like any outline.
    pub fn draw_circle(&mut self, centre: (f64, f64), diameter_mm: f64) -> Result<(), String> {
        self.draw_circle_at(centre, diameter_mm, &Plane::BENCH)
    }

    /// [`Design::draw_circle`] on `plane`: the bench, or a part's top or side.
    pub fn draw_circle_at(
        &mut self,
        centre: (f64, f64),
        diameter_mm: f64,
        plane: &Plane,
    ) -> Result<(), String> {
        let diameter = free_name(&self.size_names(), "diameter");
        let sketch = self.free_feature_name("Circle");
        let done = self.run_group(
            CIRCLE_LABEL,
            &[
                size_param(&diameter, diameter_mm, "Diameter (across)"),
                ("sketch.create", plane.sketch(&sketch)),
                (
                    "sketch.circle.center",
                    serde_json::json!({
                        "center": [centre.0, centre.1],
                        "radius": diameter_mm / 2.0
                    }),
                ),
                // A new sketch's first circle is "c1".
                (
                    "sketch.dimension",
                    serde_json::json!({"entities": ["c1"], "type": "diameter", "value": diameter}),
                ),
                ("sketch.finish", serde_json::json!({})),
            ],
        );
        if done.is_ok() {
            self.outline_on = *plane;
        }
        done
    }

    /// "Shape from points": a closed outline of straight sides through `corners` (mm, in order)
    /// on `plane` (the bench, or a part's top or side), one undo step.
    ///
    /// Its sides are named sizes (doc 19 S10.4), so "Change a size" changes them in place: the
    /// sides that are nearly level or upright are held so (SolidCraft's auto-constrain, without
    /// dimensions), then each side's length is dimensioned in turn ("side1", "side2", …; for a
    /// second shape "shape2_side1"), and a side the others already settle (the last two of an L)
    /// is left as a reference, not a size. Whatever is still free (where the shape sits, how it
    /// is turned) is then dimensioned by the engine, so the shape is fully settled.
    pub fn draw_shape_at(&mut self, corners: &[(f64, f64)], plane: &Plane) -> Result<(), String> {
        if corners.len() < 3 {
            return Err("a shape needs at least three corners".into());
        }
        let sketch = self.free_feature_name("Shape");
        let prefix = match sketch.strip_prefix("Shape ") {
            Some(n) => format!("shape{n}_"),
            None => String::new(),
        };
        let of = match sketch.strip_prefix("Shape ") {
            Some(n) => format!(" of shape {n}"),
            None => String::new(),
        };
        let taken = self.size_names();
        let points: Vec<[f64; 2]> = corners.iter().map(|c| [c.0, c.1]).collect();
        let n = corners.len();
        let lengths: Vec<f64> = (0..n)
            .map(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % n]);
                (b.0 - a.0).hypot(b.1 - a.1)
            })
            .collect();
        let create = plane.sketch(&sketch);
        let done = self.run_group_with(SHAPE_LABEL, |s| {
            let mut run = |id: &str, p: Value| s.execute(id, &p).map_err(|e| format!("{id}: {e}"));
            run("sketch.create", create)?;
            run(
                "sketch.line",
                serde_json::json!({"points": points, "closed": true}),
            )?;
            run(
                "sketch.auto_constrain",
                serde_json::json!({"dimensions": false}),
            )?;
            // Each side's length in turn; the engine says which are sizes of their own.
            let mut sides = Vec::new();
            for (i, mm) in lengths.iter().enumerate() {
                let reply = run(
                    "sketch.dimension",
                    serde_json::json!({
                        "entities": [format!("l{}", i + 1)],
                        "type": "length",
                        "value": mm,
                        "if_redundant": "driven"
                    }),
                )?;
                let driving = reply.get("redundant").is_none()
                    && reply.get("driven").and_then(Value::as_bool) != Some(true);
                if let (true, Some(param)) = (driving, reply.get("param").and_then(Value::as_str)) {
                    sides.push((i + 1, param.to_string(), *mm));
                }
            }
            run("sketch.auto_constrain", serde_json::json!({}))?;
            run("sketch.finish", serde_json::json!({}))?;
            for (i, param, mm) in sides {
                let name = free_name(&taken, &format!("{prefix}side{i}"));
                let next = if i == n { 1 } else { i + 1 };
                let note = format!("Side {i}{of} (corner {i} to {next})");
                let (id, add) = size_param(&name, mm, &note);
                run(id, add)?;
                // The side's own dimension now reads its named size.
                run(
                    "parameters.change",
                    serde_json::json!({"changes": {(param): name}}),
                )?;
            }
            Ok(())
        });
        if done.is_ok() {
            self.outline_on = *plane;
        }
        done
    }

    /// "What it's made of": the newest part becomes `kind` (doc 20), one undo step. A kind
    /// SolidCraft has built in is assigned as it is; another is made in the design first
    /// (`material.create`, its typical density and colour), once. The part's mass and its look
    /// then come from SolidCraft.
    pub fn make_of(&mut self, kind: &crate::materials::Kind) -> Result<(), String> {
        let top = self
            .top()
            .ok_or_else(|| "there is no part to say the material of".to_string())?;
        let mut steps = Vec::new();
        let defined = self
            .session
            .doc
            .user_materials
            .iter()
            .any(|m| m.name.eq_ignore_ascii_case(kind.name));
        if !kind.built_in && !defined {
            let [r, g, b] = kind.color;
            steps.push((
                "material.create",
                serde_json::json!({
                    "name": kind.name,
                    "density_g_cm3": kind.density,
                    "color": format!("#{r:02x}{g:02x}{b:02x}")
                }),
            ));
        }
        steps.push((
            "material.assign",
            serde_json::json!({"bodies": [top.body], "material": kind.name}),
        ));
        self.run_group(MATERIAL_LABEL, &steps)
    }

    /// The newest part's volume (mm³) and mass (g) as SolidCraft measures them with its
    /// material, and that material's name.
    pub fn weigh(&mut self) -> Option<Weighed> {
        let body = self.top()?.body;
        let measured = self
            .session
            .execute("inspect.measure", &serde_json::json!({}))
            .ok()?;
        let b = measured
            .get("bodies")?
            .as_array()?
            .iter()
            .find(|b| b.get("name").and_then(Value::as_str) == Some(body.as_str()))?;
        Some(Weighed {
            volume_mm3: b.get("volume_mm3")?.as_f64()?,
            mass_g: b.get("mass_g").and_then(Value::as_f64),
            material: b.get("material")?.as_str()?.to_string(),
        })
    }

    /// Rules the bench's mat in `system` (the project's): 10 mm, or quarter inches. The view is
    /// drawn again only when it changes.
    pub fn set_mat(&mut self, system: mk_units::system::System) {
        if self.mat != system {
            self.mat = system;
            self.scene_dirty = true;
            self.picture_dirty = true;
        }
    }

    /// A number that moves on every edit, and is another number for another design.
    pub fn edits(&self) -> u64 {
        self.edits
    }

    /// Which design this is: another design (opened, or made new) has another number.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Every part as it is cut: its name, its box (thinnest side first) and its material, by
    /// SolidCraft's own measure (Stock & Cut, doc 08). Hidden bodies are not parts.
    pub fn parts(&mut self) -> Vec<crate::stock_cut::Part> {
        let Ok(measured) = self
            .session
            .execute("inspect.measure", &serde_json::json!({}))
        else {
            return Vec::new();
        };
        let mut parts = crate::stock_cut::parts_from_measure(&measured);
        parts.retain(|p| self.session.body_visible(&p.name));
        parts
    }

    /// Whether any part has been said to be made of something (not SolidCraft's default).
    pub fn has_material(&self) -> bool {
        self.session
            .doc
            .materials
            .values()
            .any(|m| !m.eq_ignore_ascii_case(solidcraft_doc::DEFAULT_MATERIAL))
    }

    /// Whether the last outline was drawn on a part (its top or a side) rather than the bench:
    /// "Make it solid" then starts from adding onto the part.
    pub fn drawn_on_part(&self) -> bool {
        self.outline_on != Plane::BENCH
    }

    /// "Make it solid": pulls the last outline up by `height_mm` into a new body, one undo step,
    /// the height a named size ("height") like the outline's.
    pub fn make_solid(&mut self, height_mm: f64) -> Result<(), String> {
        self.make_solid_as(height_mm, Pull::NewPart)
    }

    /// "Make it solid" the way `pull` says: a new part, added onto the part the outline is on
    /// (joined into it), or cut down into that part as a pocket `mm` deep. One undo step, the
    /// distance a named size ("height", or "pocket" for a cut).
    pub fn make_solid_as(&mut self, mm: f64, pull: Pull) -> Result<(), String> {
        let (base, note) = match pull {
            Pull::CutIn => ("pocket", "How deep the pocket goes"),
            Pull::NewPart | Pull::AddOn => ("height", "Height"),
        };
        let name = free_name(&self.size_names(), base);
        let extrude = match pull {
            Pull::NewPart => serde_json::json!({"distance": name, "operation": "new"}),
            Pull::AddOn => serde_json::json!({"distance": name, "operation": "join"}),
            Pull::CutIn => serde_json::json!({
                "distance": name,
                "operation": "cut",
                "direction": "negative"
            }),
        };
        self.run_group(
            crate::journey::SOLID_VERB,
            &[size_param(&name, mm, note), ("solid.extrude", extrude)],
        )
    }

    /// "Drill a hole": straight down into the part from `at` (mm, a point on its top face),
    /// `diameter_mm` across, right through it or `depth_mm` deep with a flat bottom, one undo
    /// step. The diameter ("hole", "hole2" for the next) and the depth ("hole_depth", …) are
    /// named sizes like the outline's, so "Change a size" changes them in place.
    pub fn drill(
        &mut self,
        at: (f64, f64, f64),
        diameter_mm: f64,
        depth_mm: Option<f64>,
    ) -> Result<(), String> {
        let names = self.size_names();
        let diameter = free_name(&names, "hole");
        let feature = self.free_feature_name("Hole");
        let mut hole = serde_json::json!({
            "position": [at.0, at.1, at.2],
            "diameter": diameter,
            "name": feature
        });
        let mut steps = vec![size_param(&diameter, diameter_mm, "Hole diameter")];
        if let Some(mm) = depth_mm {
            let depth = free_name(&names, "hole_depth");
            steps.push(size_param(&depth, mm, "How deep the hole goes"));
            hole["depth"] = Value::String(depth);
        }
        steps.push(("solid.hole", hole));
        self.run_group(HOLE_LABEL, &steps)
    }

    /// The top of the newest shown body, where a hole is drilled from: its box seen from above
    /// and its height (`document.inspect`, measured; it changes nothing). `None` with no body.
    pub fn top(&mut self) -> Option<Top> {
        let inspected = self
            .session
            .execute(
                "document.inspect",
                &serde_json::json!({"measure": true, "timeline": false}),
            )
            .ok()?;
        let body = inspected
            .get("bodies")?
            .as_array()?
            .iter()
            .rev()
            .find(|b| b.get("visible").and_then(Value::as_bool) == Some(true))?;
        let corner = |key: &str| -> Option<[f64; 3]> {
            let c = body.get("bbox")?.get(key)?.as_array()?;
            Some([
                c.first()?.as_f64()?,
                c.get(1)?.as_f64()?,
                c.get(2)?.as_f64()?,
            ])
        };
        let (lo, hi) = (corner("min")?, corner("max")?);
        Some(Top {
            body: body.get("name")?.as_str()?.to_string(),
            min: (lo[0], lo[1]),
            max: (hi[0], hi[1]),
            z: hi[2],
            base: lo[2],
        })
    }

    /// "Round over": rounds `which` edges of the newest part by `radius_mm`, as a router's
    /// round-over bit would, one undo step. The radius is a named size ("roundover", then
    /// "roundover2"). A
    /// radius too big for the part is refused by the kernel, which names the largest that fits.
    pub fn round_over(
        &mut self,
        which: Edges,
        radius_mm: f64,
        picked: &[PickedEdge],
    ) -> Result<(), String> {
        let top = self
            .top()
            .ok_or_else(|| "there is no part to round over".to_string())?;
        // Not "round": that is a function of the engine's expressions, so no size may take it.
        let radius = free_name(&self.size_names(), "roundover");
        let feature = self.free_feature_name(ROUND_LABEL);
        let points = edge_points(&top, which, picked)?;
        self.run_group(
            ROUND_LABEL,
            &[
                size_param(&radius, radius_mm, "Round-over radius"),
                (
                    "solid.fillet",
                    serde_json::json!({
                        "body": top.body,
                        "radius": radius,
                        "edges": points,
                        "name": feature
                    }),
                ),
            ],
        )
    }

    /// "Bevel": takes `which` edges of the newest part off at 45 degrees, `distance_mm` back from
    /// each edge along both faces (a chamfer, as a block plane or a sanding block leaves), one undo
    /// step. The distance is a named size ("bevel", then "bevel2").
    pub fn bevel(
        &mut self,
        which: Edges,
        distance_mm: f64,
        picked: &[PickedEdge],
    ) -> Result<(), String> {
        let top = self
            .top()
            .ok_or_else(|| "there is no part to bevel".to_string())?;
        let distance = free_name(&self.size_names(), "bevel");
        let feature = self.free_feature_name(BEVEL_LABEL);
        let points = edge_points(&top, which, picked)?;
        self.run_group(
            BEVEL_LABEL,
            &[
                size_param(&distance, distance_mm, "Bevel, back from the edge"),
                (
                    "solid.chamfer",
                    serde_json::json!({
                        "body": top.body,
                        "distance": distance,
                        "edges": points,
                        "name": feature
                    }),
                ),
            ],
        )
    }

    /// The shown parts' boxes, in the design's order (`document.inspect`, measured; it changes
    /// nothing).
    pub fn part_boxes(&mut self) -> Vec<PartBox> {
        let Ok(inspected) = self.session.execute(
            "document.inspect",
            &serde_json::json!({"measure": true, "timeline": false}),
        ) else {
            return Vec::new();
        };
        let corner = |b: &Value, key: &str| -> Option<[f64; 3]> {
            let c = b.get("bbox")?.get(key)?.as_array()?;
            Some([
                c.first()?.as_f64()?,
                c.get(1)?.as_f64()?,
                c.get(2)?.as_f64()?,
            ])
        };
        inspected
            .get("bodies")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|b| b.get("visible").and_then(Value::as_bool) == Some(true))
            .filter_map(|b| {
                Some(PartBox {
                    name: b.get("name")?.as_str()?.to_string(),
                    lo: corner(b, "min")?,
                    hi: corner(b, "max")?,
                })
            })
            .collect()
    }

    /// Lets the part `inner` into the part `outer` it touches (doc 21): its touching end is pushed
    /// `depth_mm` into `outer` (`solid.press_pull`), and `outer` is cut where they then overlap,
    /// `inner` kept (`solid.combine`), so the groove is exactly `inner`'s size and `inner` is longer
    /// by the depth. A dado or a rabbet by where they meet ([`contact`]), one undo step named after it,
    /// the depth a named size ("dado", "rabbet"). Parts that do not touch, or a depth as thick as
    /// `outer`, are refused with why.
    pub fn let_in(&mut self, inner: &str, outer: &str, depth_mm: f64) -> Result<(), String> {
        let boxes = self.part_boxes();
        let find = |name: &str| {
            boxes
                .iter()
                .find(|b| b.name == name)
                .ok_or_else(|| format!("There is no part called {name}."))
        };
        let c = contact(find(inner)?, find(outer)?)?;
        if depth_mm <= 0.0 || depth_mm >= c.thick {
            return Err(format!(
                "A {} {depth_mm} mm deep would go through {outer}, which is {} mm thick.",
                c.kind.words().to_lowercase(),
                c.thick
            ));
        }
        let name = free_name(&self.size_names(), c.kind.size_name());
        let made = Made::LetIn { depth: depth_mm };
        let note = joint_words(made, &c, find(inner)?, find(outer)?, self.mat);
        let before = self.session.doc.features.len();
        self.run_group(
            c.kind.words(),
            &[
                size_param(&name, depth_mm, c.kind.note()),
                (
                    "solid.press_pull",
                    serde_json::json!({ "face": c.face, "distance": name, "body": inner }),
                ),
                (
                    "solid.combine",
                    serde_json::json!({
                        "target": outer,
                        "tools": [inner],
                        "operation": "cut",
                        "keep_tools": true
                    }),
                ),
            ],
        )?;
        self.note_joint(before, note);
        Ok(())
    }

    /// Dowels between the part `inner` and the part `outer` it touches (doc 21 §21.2): at each of
    /// [`joint_places`] a hole into each part, `diameter_mm` across (`solid.cylinder`, cut), so a
    /// dowel `length_mm` long sits across where they meet. The hole into `outer` is half the dowel
    /// at most and no deeper than two thirds of `outer`; the rest goes into `inner`. One undo step,
    /// "Dowels", the diameter a named size ("dowel"). Parts that do not touch are refused with why.
    pub fn dowels(
        &mut self,
        inner: &str,
        outer: &str,
        diameter_mm: f64,
        length_mm: f64,
    ) -> Result<(), String> {
        let boxes = self.part_boxes();
        let find = |name: &str| {
            boxes
                .iter()
                .find(|b| b.name == name)
                .ok_or_else(|| format!("There is no part called {name}."))
        };
        let c = contact(find(inner)?, find(outer)?)?;
        let (into_outer, into_inner) = dowel_depths(&c, length_mm);
        let name = free_name(&self.size_names(), "dowel");
        let way = |sign: f64| {
            let mut a = [0.0; 3];
            a[c.axis] = sign * c.toward;
            a
        };
        let mut steps = vec![size_param(&name, diameter_mm, "How thick the dowels are")];
        // Each dowel's hole into `outer` carries the dowel (the shopping list counts them).
        let places = joint_places(&c);
        let show = |mm: f64| mk_units::system::show(mm, self.mat);
        let size = by(&show(diameter_mm), &show(length_mm));
        let dowels = self.free_names(&format!("{DOWEL} ({size})"), places.len());
        let holes = self.free_names("Dowel hole", places.len());
        for (i, at) in places.iter().enumerate() {
            for (part, deep, sign, called) in [
                (outer, into_outer, 1.0, &dowels[i]),
                (inner, into_inner, -1.0, &holes[i]),
            ] {
                steps.push((
                    "solid.cylinder",
                    serde_json::json!({
                        "diameter": name,
                        "height": deep,
                        "base": at,
                        "axis": way(sign),
                        "operation": "cut",
                        "targets": [part],
                        "name": called
                    }),
                ));
            }
        }
        let made = Made::Dowels {
            diameter: diameter_mm,
            length: length_mm,
        };
        let note = joint_words(made, &c, find(inner)?, find(outer)?, self.mat);
        let before = self.session.doc.features.len();
        self.run_group(DOWELS_LABEL, &steps)?;
        self.note_joint(before, note);
        Ok(())
    }

    /// A butt joint: `screw` screws `length_mm` long through the part `outer` into the end of the
    /// part `inner` it touches (doc 21 §21.2), at each of [`joint_places`]. Each is a hole the
    /// screw passes through freely, right through `outer` from its far face and countersunk for
    /// the head, and a pilot it bites into, as deep into `inner` as the screw goes. One undo step,
    /// "Screws", the length a named size ("screw") the pilots follow. A screw that would not get
    /// through `outer` is refused, as are parts that do not touch.
    pub fn screws(
        &mut self,
        inner: &str,
        outer: &str,
        screw: &WoodScrew,
        length_mm: f64,
    ) -> Result<(), String> {
        let boxes = self.part_boxes();
        let find = |name: &str| {
            boxes
                .iter()
                .find(|b| b.name == name)
                .ok_or_else(|| format!("There is no part called {name}."))
        };
        let c = contact(find(inner)?, find(outer)?)?;
        if length_mm <= c.thick {
            return Err(format!(
                "A screw {length_mm} mm long would not reach {inner}: {outer} is {} mm thick.",
                c.thick
            ));
        }
        let name = free_name(&self.size_names(), "screw");
        let mut into = [0.0; 3];
        into[c.axis] = -c.toward;
        let mut steps = vec![size_param(&name, length_mm, "How long the screws are")];
        // Each screw's clearance hole carries the screw (the shopping list counts them).
        let places = joint_places(&c);
        let size = by(screw.name, &mk_units::system::show(length_mm, self.mat));
        let screws = self.free_names(&format!("{WOOD_SCREW} ({size})"), places.len());
        let pilots = self.free_names("Pilot hole", places.len());
        for (i, at) in places.into_iter().enumerate() {
            let mut far = at;
            far[c.axis] += c.toward * c.thick;
            steps.push((
                "solid.hole",
                serde_json::json!({
                    "position": far,
                    "direction": into,
                    "diameter": screw.clearance,
                    "type": "countersink",
                    "cs_diameter": screw.head,
                    "cs_angle": screw.angle,
                    "targets": [outer],
                    "name": screws[i]
                }),
            ));
            steps.push((
                "solid.hole",
                serde_json::json!({
                    "position": at,
                    "direction": into,
                    "diameter": screw.pilot,
                    "depth": format!("{name} - {} mm", c.thick),
                    "targets": [inner],
                    "name": pilots[i]
                }),
            ));
        }
        let made = Made::Screws {
            screw: *screw,
            length: length_mm,
        };
        let note = joint_words(made, &c, find(inner)?, find(outer)?, self.mat);
        let before = self.session.doc.features.len();
        self.run_group(SCREWS_LABEL, &steps)?;
        self.note_joint(before, note);
        Ok(())
    }

    /// Pocket screws `length_mm` long from the part `inner` into the part `outer` it touches (doc
    /// 21 §21.2), as a pocket-hole jig drills them: at each of [`pockets`]' mouths the stepped
    /// bit's two cuts up into `inner` at the jig's angle (`solid.cylinder`, cut), the pocket the
    /// head sits in and the pilot on through `inner`'s end. The pocket starts far enough back that
    /// it clears the face, as the bit comes in from outside: `solid.hole` runs a hole's tool on
    /// only a little way behind its mouth (1% of the model's size), which on a hole this steep
    /// leaves a lip at the back of the pocket that a bit would cut. Nothing is drilled into
    /// `outer`: pocket screws cut their own way. One undo step, "Pocket screws". Refused, with
    /// why, as [`pockets`] refuses, or when the parts do not touch.
    pub fn pocket_screws(
        &mut self,
        inner: &str,
        outer: &str,
        length_mm: f64,
    ) -> Result<(), String> {
        let boxes = self.part_boxes();
        let find = |name: &str| {
            boxes
                .iter()
                .find(|b| b.name == name)
                .ok_or_else(|| format!("There is no part called {name}."))
        };
        let c = contact(find(inner)?, find(outer)?)?;
        let p = pockets(&c, length_mm).map_err(|no| {
            no.say(|mm| mk_units::system::show(mm, mk_units::system::System::Metric))
        })?;
        // Behind the mouth, the pocket's back edge clears the face after r / tan(angle).
        let back = POCKET_BORE / 2.0 / POCKET_ANGLE_DEG.to_radians().tan() + 1.0;
        let along = |from: &[f64; 3], by: f64| -> [f64; 3] {
            std::array::from_fn(|k| from[k] + p.way[k] * by)
        };
        let cut = |base: [f64; 3], diameter: f64, height: f64, called: &str| {
            (
                "solid.cylinder",
                serde_json::json!({
                    "diameter": diameter,
                    "height": height,
                    "base": base,
                    "axis": p.way,
                    "operation": "cut",
                    "targets": [inner],
                    "name": called
                }),
            )
        };
        // Each pocket carries its screw (the shopping list counts them).
        let size = mk_units::system::show(length_mm, self.mat);
        let screws = self.free_names(&format!("{POCKET_SCREW} ({size})"), p.mouths.len());
        let pilots = self.free_names("Pocket pilot", p.mouths.len());
        let mut steps = Vec::new();
        for (i, mouth) in p.mouths.iter().enumerate() {
            steps.push(cut(
                along(mouth, -back),
                POCKET_BORE,
                back + p.bore,
                &screws[i],
            ));
            steps.push(cut(
                along(mouth, p.bore),
                POCKET_PILOT,
                p.reach - p.bore + 1.0,
                &pilots[i],
            ));
        }
        let made = Made::Pockets { length: length_mm };
        let note = joint_words(made, &c, find(inner)?, find(outer)?, self.mat);
        let before = self.session.doc.features.len();
        self.run_group(POCKETS_LABEL, &steps)?;
        self.note_joint(before, note);
        Ok(())
    }

    /// Cam locks between the part `inner` and the part `outer` it touches (doc 21 §21.2), each
    /// cam's middle `from_end_mm` back from `inner`'s end: at each of [`cams`]' places three
    /// holes (`solid.hole`, all square to their faces): the cam's round housing up into
    /// `inner`'s lower face, the bolt's way from `inner`'s end to the cam's middle, and the hole
    /// the bolt screws into in `outer`'s face. One undo step, "Cam locks". Refused, with why, as
    /// [`cams`] refuses, or when the parts do not touch.
    pub fn cam_locks(&mut self, inner: &str, outer: &str, from_end_mm: f64) -> Result<(), String> {
        let boxes = self.part_boxes();
        let find = |name: &str| {
            boxes
                .iter()
                .find(|b| b.name == name)
                .ok_or_else(|| format!("There is no part called {name}."))
        };
        let (inner_box, outer_box) = (find(inner)?, find(outer)?);
        let c = contact(inner_box, outer_box)?;
        let k = cams(&c, inner_box, from_end_mm).map_err(|no| {
            no.say(|mm| mk_units::system::show(mm, mk_units::system::System::Metric))
        })?;
        let away: [f64; 3] = std::array::from_fn(|i| -k.toward[i]);
        let hole = |at: &[f64; 3], way: [f64; 3], size: (f64, f64), part: &str, called: &str| {
            (
                "solid.hole",
                serde_json::json!({
                    "position": at,
                    "direction": way,
                    "diameter": size.0,
                    "depth": size.1,
                    "targets": [part],
                    "name": called
                }),
            )
        };
        // Each housing carries its cam and bolt (the shopping list counts them). The fitting is
        // metric in any project.
        let n = k.places.len();
        let cams = self.free_names(&format!("{CAM_LOCK} ({CAM_HOUSING} mm)"), n);
        let ways = self.free_names("Cam bolt way", n);
        let bolts = self.free_names("Cam bolt hole", n);
        let mut steps = Vec::new();
        for (i, (at, housing)) in k.places.iter().zip(&k.housings).enumerate() {
            let housed = (CAM_HOUSING, k.housing_depth);
            steps.push(hole(housing, k.up, housed, inner, &cams[i]));
            steps.push(hole(at, away, (CAM_BOLT_WAY, from_end_mm), inner, &ways[i]));
            let bolt = (CAM_BOLT_HOLE, k.bolt_depth);
            steps.push(hole(at, k.toward, bolt, outer, &bolts[i]));
        }
        let made = Made::Cams {
            from_end: from_end_mm,
        };
        let note = joint_words(made, &c, inner_box, outer_box, self.mat);
        let before = self.session.doc.features.len();
        self.run_group(CAMS_LABEL, &steps)?;
        self.note_joint(before, note);
        Ok(())
    }

    /// The edges of `body` as the kernel has them (`model.edges`): each by its two ends and the
    /// point halfway along it, which picks it. A closed edge (a circle) starts where it ends.
    pub fn edges_of(&mut self, body: &str) -> Vec<PickedEdge> {
        let Ok(listed) = self
            .session
            .execute("model.edges", &serde_json::json!({ "body": body }))
        else {
            return Vec::new();
        };
        let point = |v: Option<&Value>| -> Option<(f64, f64, f64)> {
            let a = v?.as_array()?;
            Some((
                a.first()?.as_f64()?,
                a.get(1)?.as_f64()?,
                a.get(2)?.as_f64()?,
            ))
        };
        listed
            .get("edges")
            .and_then(Value::as_array)
            .map(|edges| {
                edges
                    .iter()
                    .filter_map(|e| {
                        let mid = point(e.get("mid"))?;
                        Some(PickedEdge {
                            start: point(e.get("start")).unwrap_or(mid),
                            mid,
                            end: point(e.get("end")).unwrap_or(mid),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The design's bodies, for the browser: each one's name, whether it is shown, and what it is
    /// made of when that was said.
    pub fn bodies(&self) -> Vec<BodyRow> {
        let Ok(state) = self.session.world_state() else {
            return Vec::new();
        };
        state
            .bodies
            .iter()
            .map(|b| BodyRow {
                name: b.name.clone(),
                shown: self.session.body_visible(&b.name),
                material: self.session.doc.materials.get(&b.name).cloned(),
            })
            .collect()
    }

    /// The design's drawings (its sketches), by name, in the timeline's order.
    pub fn drawings(&self) -> Vec<String> {
        self.session
            .doc
            .features
            .iter()
            .filter(|f| matches!(f.kind, solidcraft_doc::FeatureKind::Sketch { .. }))
            .map(|f| f.name.clone())
            .collect()
    }

    /// Shows or hides the body called `name` (SolidCraft's `browser.visibility`), one undo
    /// step like any other change.
    pub fn show_body(&mut self, name: &str, shown: bool) -> Result<(), String> {
        self.execute(
            "browser.visibility",
            &serde_json::json!({"items": [name], "visible": shown}),
        )
        .map(|_| ())
    }

    /// The body under a point of the view (its name), by the engine's own exact pick: what a
    /// right-click's marking menu is about.
    pub fn body_at(&mut self, rect: Rect, at: egui::Pos2) -> Option<String> {
        let (o, d) = self.camera.ray(
            f64::from(at.x - rect.min.x),
            f64::from(at.y - rect.min.y),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        let picked = self
            .session
            .execute(
                "view.pick",
                &serde_json::json!({"rays": [{"origin": [o.x, o.y, o.z], "dir": [d.x, d.y, d.z]}]}),
            )
            .ok()?;
        let hit = picked.get("hits")?.as_array()?.first()?;
        hit.get("body").and_then(Value::as_str).map(str::to_string)
    }

    /// The edge of `body` a click at `at` in the view `rect` means: the view's ray meets the part
    /// (`view.pick`, on its exact faces, so an edge behind it is never taken), and the edge
    /// nearest that point is the one, when it shows within [`EDGE_REACH`] points of the pointer.
    pub fn edge_at(&mut self, rect: Rect, at: egui::Pos2, body: &str) -> Option<PickedEdge> {
        let (o, d) = self.camera.ray(
            f64::from(at.x - rect.min.x),
            f64::from(at.y - rect.min.y),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        let picked = self
            .session
            .execute(
                "view.pick",
                &serde_json::json!({"rays": [{"origin": [o.x, o.y, o.z], "dir": [d.x, d.y, d.z]}]}),
            )
            .ok()?;
        let hit = picked.get("hits")?.as_array()?.first()?;
        if hit.get("body").and_then(Value::as_str) != Some(body) {
            return None;
        }
        let p = hit.get("point")?.as_array()?;
        let p = (
            p.first()?.as_f64()?,
            p.get(1)?.as_f64()?,
            p.get(2)?.as_f64()?,
        );
        let nearest = self
            .edges_of(body)
            .into_iter()
            .min_by(|a, b| a.distance_to(p).total_cmp(&b.distance_to(p)))?;
        let shown: Vec<egui::Pos2> = nearest
            .polyline()
            .iter()
            .filter_map(|&q| self.on_screen(rect, q))
            .collect();
        let reach = shown
            .windows(2)
            .map(|w| segment_distance(at, w[0], w[1]))
            .fold(f32::INFINITY, f32::min);
        (reach <= EDGE_REACH).then_some(nearest)
    }

    /// What a right-click at `at` in the view `rect` is on, for the marking menu (S6.3): a corner
    /// of the part the tools work on (an end of its edge under the pointer, within
    /// [`CORNER_REACH`] points), one of its edges (as [`Design::edge_at`] finds them), a face of a
    /// part, or empty space.
    pub fn under(&mut self, rect: Rect, at: egui::Pos2) -> Under {
        let Some(body) = self.body_at(rect, at) else {
            return Under::Space;
        };
        if self.top().map(|t| t.body).as_deref() != Some(body.as_str()) {
            return Under::Face;
        }
        let Some(edge) = self.edge_at(rect, at, &body) else {
            return Under::Face;
        };
        // A closed edge (a circle) starts where it ends: that is no corner.
        if apart(edge.start, edge.end) > SAME_POINT {
            for end in [edge.start, edge.end] {
                if self
                    .on_screen(rect, end)
                    .is_some_and(|s| s.distance(at) <= CORNER_REACH)
                {
                    let edges = self.edges_meeting(&body, end).len();
                    return Under::Corner { at: end, edges };
                }
            }
        }
        Under::Edge(edge)
    }

    /// The edges of `body` that start or end at `p`: the ones a corner joins.
    pub fn edges_meeting(&mut self, body: &str, p: (f64, f64, f64)) -> Vec<PickedEdge> {
        self.edges_of(body)
            .into_iter()
            .filter(|e| apart(e.start, p) <= SAME_POINT || apart(e.end, p) <= SAME_POINT)
            .collect()
    }

    /// A feature name not taken yet: `base`, then "`base` 2", "`base` 3".
    fn free_feature_name(&self, base: &str) -> String {
        let taken: Vec<&str> = self
            .session
            .doc
            .features
            .iter()
            .map(|f| f.name.as_str())
            .collect();
        std::iter::once(base.to_string())
            .chain((2..).map(|n| format!("{base} {n}")))
            .find(|n| !taken.contains(&n.as_str()))
            .unwrap_or_else(|| base.to_string())
    }

    /// `n` feature names not taken yet and not each other's, for steps made together before any
    /// of them exists: `base`, then "`base` 2", "`base` 3".
    fn free_names(&self, base: &str, n: usize) -> Vec<String> {
        let taken: Vec<&str> = self
            .session
            .doc
            .features
            .iter()
            .map(|f| f.name.as_str())
            .collect();
        std::iter::once(base.to_string())
            .chain((2..).map(|i| format!("{base} {i}")))
            .filter(|name| !taken.contains(&name.as_str()))
            .take(n)
            .collect()
    }

    /// Keeps `note` for the joint whose steps start at `before` (the design's step count before it
    /// was made), by the name of its first step.
    fn note_joint(&mut self, before: usize, mut note: JointNote) {
        if let Some(first) = self.session.doc.features.get(before) {
            note.step = first.name.clone();
            self.joint_notes.retain(|n| n.step != note.step);
            self.joint_notes.push(note);
        }
    }

    /// The instructions of the design's joints that are built and switched on, in the order they
    /// were made (doc 21 §21.4): a joint undone, rolled back or switched off drops out, and comes
    /// back with its step.
    pub fn joints(&self) -> Vec<&JointNote> {
        let doc = &self.session.doc;
        let built = doc.marker.unwrap_or(doc.features.len());
        let live: Vec<&str> = doc
            .features
            .iter()
            .take(built)
            .filter(|f| !f.suppressed)
            .map(|f| f.name.as_str())
            .collect();
        self.joint_notes
            .iter()
            .filter(|n| live.contains(&n.step.as_str()))
            .collect()
    }

    /// The hardware the design's joints take (doc 21 §21.4), each kind and size once with how
    /// many, in the order first used: read from the names of its built steps that are switched
    /// on ([`HARDWARE`]), so a joint undone, rolled back or switched off takes its pieces with it.
    pub fn hardware(&self) -> Vec<(String, usize)> {
        let doc = &self.session.doc;
        let built = doc.marker.unwrap_or(doc.features.len());
        let mut found: Vec<(String, usize)> = Vec::new();
        for f in doc.features.iter().take(built).filter(|f| !f.suppressed) {
            let Some(end) = f.name.find(')') else {
                continue;
            };
            let key = &f.name[..=end];
            if !HARDWARE.iter().any(|h| key.starts_with(&format!("{h} ("))) {
                continue;
            }
            match found.iter_mut().find(|(k, _)| k == key) {
                Some((_, n)) => *n += 1,
                None => found.push((key.to_string(), 1)),
            }
        }
        found
    }

    /// The design's named sizes: its user parameters that are lengths, with their value in mm
    /// and their note ("Width (left to right)"). The engine's `parameters.list`, which changes
    /// nothing.
    pub fn sizes(&mut self) -> Vec<Size> {
        let Ok(list) = self
            .session
            .execute("parameters.list", &serde_json::json!({}))
        else {
            return Vec::new();
        };
        list.get("parameters")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|row| row.get("source").and_then(Value::as_str) == Some("user"))
            .filter(|row| {
                matches!(
                    row.get("unit").and_then(Value::as_str),
                    Some("mm" | "cm" | "m" | "in" | "ft")
                )
            })
            .filter_map(|row| {
                Some(Size {
                    name: row.get("name")?.as_str()?.to_string(),
                    mm: row.get("value")?.as_f64()?,
                    note: row
                        .get("comment")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                })
            })
            .collect()
    }

    /// Changes named sizes (name, mm) all at once, as one undo step: the engine checks them
    /// together and rebuilds once, all or nothing.
    pub fn set_sizes(&mut self, changes: &[(String, f64)]) -> Result<(), String> {
        if changes.is_empty() {
            return Ok(());
        }
        let map: serde_json::Map<String, Value> = changes
            .iter()
            .map(|(name, mm)| (name.clone(), Value::String(format!("{mm} mm"))))
            .collect();
        self.run_group(
            "Change a size",
            &[("parameters.change", serde_json::json!({ "changes": map }))],
        )
    }

    fn size_names(&mut self) -> Vec<String> {
        self.sizes().into_iter().map(|s| s.name).collect()
    }

    /// Whether the design has an outline: a sketch on its timeline.
    pub fn has_outline(&self) -> bool {
        self.session
            .doc
            .features
            .iter()
            .any(|f| matches!(f.kind, solidcraft_doc::FeatureKind::Sketch { .. }))
    }

    /// The opening view: the design, its stage and Sancho, so its size reads at once.
    pub fn home_view(&mut self) {
        let Ok(mut camera) = solidcraft_engine::view::home_camera(&self.session) else {
            return;
        };
        let all = self.scenery_bounds();
        if !all.is_empty() {
            camera.fit(&all);
        }
        self.set_camera(camera);
    }

    /// The view that frames the design alone.
    pub fn fit_view(&mut self) {
        if let Ok(camera) = solidcraft_engine::view::home_camera(&self.session) {
            self.set_camera(camera);
        }
    }

    fn set_camera(&mut self, camera: Camera) {
        self.camera = camera;
        self.glide_to = None;
        self.glide = None;
        self.picture_dirty = true;
    }

    /// The view's camera (the view cube turns with it).
    pub fn camera(&self) -> &Camera {
        &self.camera
    }

    /// Runs a view change the person asked for (Fit, Front, the view cube) as a short eased turn
    /// instead of a jump, so they keep their bearings. Only ever started by them (S10.12).
    pub fn glide(&mut self, change: impl FnOnce(&mut Self)) {
        let from = self.camera;
        change(self);
        let to = self.camera;
        self.camera = from;
        self.glide_to = Some(to);
        self.picture_dirty = true;
    }

    /// Turns the view to look from `dir` (from the design toward the eye), keeping what is in the
    /// middle of the view and how near it is, the way a click on Fusion's view cube does.
    pub fn look_toward(&mut self, dir: (f64, f64, f64)) {
        let to = self.camera.looking_from(Vec3::new(dir.0, dir.1, dir.2));
        self.glide(|d| d.camera = to);
    }

    /// The point the wheel zooms toward: where the line under the pointer meets the plane through
    /// the middle of the view, square to it. It stays still on screen as the view zooms.
    fn zoom_anchor(&self, rect: Rect, at: egui::Pos2) -> Vec3 {
        let (o, d) = self.camera.ray(
            f64::from(at.x - rect.min.x),
            f64::from(at.y - rect.min.y),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        let (_, _, b) = self.camera.basis();
        let t0 = self.camera.target;
        let along = d.x * b.x + d.y * b.y + d.z * b.z;
        if along.abs() < 1e-9 {
            return t0;
        }
        let t = ((t0.x - o.x) * b.x + (t0.y - o.y) * b.y + (t0.z - o.z) * b.z) / along;
        Vec3::new(o.x + d.x * t, o.y + d.y * t, o.z + d.z * t)
    }

    /// Turns the view as a drag of `dx` pixels would (`--spin` measures the frame rate with it).
    pub fn turn(&mut self, dx: f64) {
        self.camera.orbit(dx, 0.0);
        self.picture_dirty = true;
        self.turning = true;
    }

    /// Sancho's label for the top bar ("Sancho 1.68 m"); `None` when there is no figure.
    pub fn sancho_label(&self) -> Option<String> {
        self.sancho
            .as_ref()
            .map(|s| format!("Sancho {:.2} m", s.height_mm / 1000.0))
    }

    /// Sancho's height in mm while he stands beside the design.
    pub fn sancho_height_mm(&self) -> Option<f64> {
        self.sancho
            .as_ref()
            .filter(|_| self.show_sancho)
            .map(|s| s.height_mm)
    }

    /// Whether the design has a body: something to stand on the stage (doc 19 S5.3's facts).
    pub fn has_body(&self) -> bool {
        self.body
    }

    /// Is Sancho standing beside the design?
    pub fn sancho_shown(&self) -> bool {
        self.show_sancho && self.sancho.is_some()
    }

    /// Shows or hides Sancho.
    pub fn show_sancho(&mut self, show: bool) {
        if show != self.show_sancho {
            self.show_sancho = show;
            self.scene_dirty = true;
            self.picture_dirty = true;
        }
    }

    /// The box around the design, its stage and (when shown) Sancho.
    fn scenery_bounds(&self) -> Bounds {
        let design = design_box(&self.session);
        let half = self
            .sancho
            .as_ref()
            .map_or(250.0, ScaleFigure::half_width_mm);
        let stage = stage::plan(design, half);
        let mut b = stage.bounds(half);
        if let Some((min, max)) = design {
            b.add(min);
            b.add(max);
        }
        if let Some(figure) = self.sancho.as_ref().filter(|_| self.show_sancho) {
            let s = figure.bounds_at(stage.sancho);
            b.add(s.min);
            b.add(s.max);
        }
        b
    }

    /// The view: takes the space left in `ui`, handles orbit, pan and zoom, and draws the model.
    /// With `draws`, a primary drag belongs to the open tool (it draws on the bench top) instead
    /// of turning the view; moving and zooming still work. Returns the view's response.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&egui_wgpu::RenderState>,
        palette: &Palette,
        draws: bool,
    ) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let mut moving = std::mem::take(&mut self.turning);
        // A turn the person asked for (a view button, the view cube) eases in over a few frames.
        let now = ui.input(|i| i.time);
        if let Some(to) = self.glide_to.take() {
            self.glide = Some(CameraAnim::new(self.camera, to, now));
        }
        if let Some(anim) = self.glide {
            let (camera, done) = anim.sample(now);
            self.camera = camera;
            self.glide = (!done).then_some(anim);
            ui.ctx().request_repaint();
            moving = true;
        }
        // The mouse as in Fusion (SolidCraft's "fusion" navigation preset): right drag or
        // Shift + middle drag turns, middle drag moves, the wheel zooms toward the pointer. A
        // left drag on the view also turns while no tool draws with it, and Shift + right drag
        // moves for a mouse or touchpad without a middle button.
        let shift = ui.input(|i| i.modifiers.shift);
        let by = |b| response.dragged_by(b);
        let orbit = (by(PointerButton::Primary) && !draws)
            || (by(PointerButton::Secondary) && !shift)
            || (by(PointerButton::Middle) && shift);
        let pan = (by(PointerButton::Middle) && !shift) || (by(PointerButton::Secondary) && shift);
        if orbit || pan {
            self.glide = None;
            let d = response.drag_delta();
            if orbit {
                self.camera.orbit(f64::from(d.x), f64::from(d.y));
            } else {
                self.camera
                    .pan(f64::from(d.x), f64::from(d.y), f64::from(rect.height()));
            }
            moving = true;
        }
        if response.hovered() {
            let (scroll, at) = ui.input(|i| (i.smooth_scroll_delta.y, i.pointer.hover_pos()));
            if scroll != 0.0 {
                self.glide = None;
                let anchor = at.map(|at| self.zoom_anchor(rect, at));
                self.camera
                    .zoom_at((-f64::from(scroll) * 0.002).exp(), anchor);
                moving = true;
            }
        }
        if moving {
            self.picture_dirty = true;
            self.last_move = Some(Instant::now());
        }
        if response.double_clicked() {
            self.glide(Self::fit_view);
        }
        // Plain frames while the view moves, then one smooth frame once it has settled (the
        // renderer keeps that picture, so a still view costs nothing more).
        let settling = self.last_move.is_some_and(|t| t.elapsed() < STILL_AFTER);
        if settling {
            ui.ctx().request_repaint_after(STILL_AFTER);
        }

        let ppp = ui.ctx().pixels_per_point();
        let px = [
            (rect.width() * ppp).round().max(16.0) as u32,
            (rect.height() * ppp).round().max(16.0) as u32,
        ];
        let painter = ui.painter_at(rect);
        solidcraft_viewport_egui::paint_background(
            &painter,
            rect,
            palette.bg_top,
            palette.bg_bottom,
        );

        if matches!(self.drawing, Drawing::Undecided) {
            self.drawing = match render_state {
                Some(rs) => {
                    install_viewport(rs);
                    self.renderer = format!("{:?}, in the window", rs.adapter.get_info().backend)
                        .to_lowercase();
                    Drawing::Window
                }
                None => {
                    self.renderer = "cpu".into();
                    Drawing::Cpu
                }
            };
        }
        match self.drawing {
            Drawing::Window => {
                // The floor stage's grid follows the camera: lay it out again once a move ends.
                let regrid = !moving
                    && self
                        .built
                        .as_ref()
                        .is_some_and(|b| b.grid && !same_view(&b.camera, &self.camera));
                if self.scene_dirty || self.built.is_none() || regrid {
                    self.rebuild();
                }
                if let Some(built) = &self.built {
                    let frame = self.frame(built, px, !settling);
                    painter.add(egui_wgpu::Callback::new_paint_callback(
                        rect,
                        solidcraft_viewport_egui::ViewportCallback(frame),
                    ));
                }
            }
            Drawing::Cpu | Drawing::Undecided => {
                if self.picture_dirty || px != self.drawn_px {
                    self.draw_picture(ui.ctx(), px);
                }
                if let Some(texture) = &self.texture {
                    painter.image(
                        texture.id(),
                        rect,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }
        }
        if let Some(error) = &self.error {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                error,
                egui::FontId::proportional(13.0),
                palette.ink,
            );
        }
        response
    }

    /// Where a point of the view (`at`, inside `rect`) lands on the bench top: the design's XY
    /// plane at z = 0, where outlines are drawn. `None` when the view looks along the plane or
    /// away from it.
    pub fn on_bench(&self, rect: Rect, at: egui::Pos2) -> Option<(f64, f64)> {
        self.on_plane(rect, at, 0.0)
    }

    /// Where a point of the view lands on the level plane `z` mm up (a part's top, where a hole
    /// is placed). `None` when the view looks along the plane or away from it.
    pub fn on_plane(&self, rect: Rect, at: egui::Pos2, z: f64) -> Option<(f64, f64)> {
        let (o, d) = self.camera.ray(
            f64::from(at.x - rect.min.x),
            f64::from(at.y - rect.min.y),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        if d.z.abs() < 1e-9 {
            return None;
        }
        let t = (z - o.z) / d.z;
        (t > 0.0).then_some((o.x + d.x * t, o.y + d.y * t))
    }

    /// Where a point of the view lands on `plane`, as (a, b) on it (see [`Plane`]). `None` when
    /// the view looks along the plane or away from it.
    pub fn on_sketch(&self, rect: Rect, at: egui::Pos2, plane: &Plane) -> Option<(f64, f64)> {
        let (o, d) = self.camera.ray(
            f64::from(at.x - rect.min.x),
            f64::from(at.y - rect.min.y),
            f64::from(rect.width()),
            f64::from(rect.height()),
        );
        plane.hit([o.x, o.y, o.z], [d.x, d.y, d.z])
    }

    /// Where a point of the design (mm: x, y, z) shows in the view `rect`, if it is in front.
    pub fn on_screen(&self, rect: Rect, p: (f64, f64, f64)) -> Option<egui::Pos2> {
        let (x, y, _) = self.camera.to_screen(
            Vec3::new(p.0, p.1, p.2),
            f64::from(rect.width()),
            f64::from(rect.height()),
            1.0e5,
        )?;
        Some(pos2(rect.min.x + x as f32, rect.min.y + y as f32))
    }

    /// The design, its stage and Sancho as one scene, and the box around all of it.
    fn build_scene(&mut self) -> Result<(Scene, Bounds, bool), String> {
        let design = design_box(&self.session);
        self.body = has_bodies(&self.session);
        let half = self
            .sancho
            .as_ref()
            .map_or(250.0, ScaleFigure::half_width_mm);
        let stage = stage::plan(design, half);
        let guides = solidcraft_engine::view::Guides {
            grid: stage.grid,
            axes: true,
        };
        let mut scene = solidcraft_engine::view::scene_with_guides(
            &self.session,
            &self.camera,
            &self.session.section,
            guides,
        )
        .map_err(|e| e.to_string())?;
        // Scenery, not design: the stage and Sancho are added to the picture only.
        let mut bounds = stage.bounds(half);
        if let Some((min, max)) = design {
            bounds.add(min);
            bounds.add(max);
        }
        scene.meshes.extend(stage.meshes(half));
        scene.lines.extend(stage.lines(self.mat));
        if self.show_sancho {
            if let Some(figure) = self.sancho.as_mut() {
                scene.meshes.push(figure.mesh_at(stage.sancho));
                let s = figure.bounds_at(stage.sancho);
                bounds.add(s.min);
                bounds.add(s.max);
            }
        }
        Ok((scene, bounds, stage.grid))
    }

    /// Builds the scene and hands it to the GPU under a new key (uploaded on the next frame).
    fn rebuild(&mut self) {
        let started = Instant::now();
        match self.build_scene() {
            Ok((scene, bounds, grid)) => {
                let key = self.next_key;
                self.next_key = self.next_key.wrapping_add(1).max(1);
                let cap = scene.cap.unwrap_or(SECTION_CAP);
                let clip_hatch: Vec<usize> = (0..scene.clip.len())
                    .map(|k| scene.clip_hatch.get(k).copied().unwrap_or(k))
                    .collect();
                self.built = Some(Built {
                    key,
                    slot: Arc::new(Mutex::new(Some(
                        solidcraft_viewport_gpu::capture::scene_geometry(&scene),
                    ))),
                    bounds,
                    clip: solidcraft_viewport_gpu::view::clip_planes(&scene.clip),
                    clip_hatch: solidcraft_viewport_gpu::view::clip_hatches(&clip_hatch),
                    cap: [
                        f32::from(cap.0) / 255.0,
                        f32::from(cap.1) / 255.0,
                        f32::from(cap.2) / 255.0,
                        if scene.plain_cap { 0.0 } else { 1.0 },
                    ],
                    hatch: scene.part_hatch.map_or_else(Default::default, |c| {
                        c.map(|Rgb(r, g, b)| [r, g, b].map(|x| f32::from(x) / 255.0))
                    }),
                    camera: self.camera,
                    grid,
                });
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
        self.scene_dirty = false;
        self.last_draw_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
    }

    /// This frame of the view: the current camera over the scene as built.
    fn frame(&self, built: &Built, [w, h]: [u32; 2], still: bool) -> Frame {
        let empty = || Arc::new(Mutex::new(None));
        let cam = &self.camera;
        let m = cam.view_proj(
            f64::from(w) / f64::from(h.max(1)),
            view_radius(&built.bounds, cam),
        );
        let (eye, back) = (cam.eye(), cam.back());
        Frame {
            product_lights: None,
            product: false,
            upload_error: None,
            key: built.key,
            slot: built.slot.clone(),
            sketch_key: 0,
            sketch_slot: empty(),
            hl_key: 0,
            hl_slot: empty(),
            pv_key: 0,
            pv_slot: empty(),
            pv_hide: false,
            preview_bounds: None,
            view_proj: m.to_f32(),
            turned_depth: Some(m.turned_depth_f32()),
            back: [back.x as f32, back.y as f32, back.z as f32],
            size_px: [w as f32, h as f32],
            clip: built.clip,
            clip_hatch: built.clip_hatch,
            cap: built.cap,
            images: Vec::new(),
            clouds: Vec::new(),
            analysis: [0.0; 8],
            analysis_colors: [0.0; 36],
            access: None,
            outline: true,
            eye: [
                eye.x as f32,
                eye.y as f32,
                eye.z as f32,
                if cam.fov > 0.0 { 1.0 } else { 0.0 },
            ],
            ao_radius: 0.0,
            ao_samples: solidcraft_viewport_gpu::view::AO_SAMPLES,
            ssaa: if still { still_ssaa() } else { 1.0 },
            hover_tint: [0.0; 3],
            selection_tint: [0.0; 3],
            hatch: built.hatch,
            sky: [0.0; 4],
            moving: None,
        }
    }

    /// Without a GPU render state: the scene drawn by SolidCraft's CPU rasterizer, as a picture.
    fn draw_picture(&mut self, ctx: &egui::Context, px: [u32; 2]) {
        let started = Instant::now();
        self.picture_dirty = false;
        self.drawn_px = px;
        match self.build_scene() {
            Ok((mut scene, bounds, _)) => {
                scene.radius = view_radius(&bounds, &self.camera);
                let [w, h] = px;
                let rgba =
                    solidcraft_viewport::render(&scene, &self.camera, w as usize, h as usize).rgba;
                if rgba.len() == (w as usize) * (h as usize) * 4 {
                    let image =
                        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                    match &mut self.texture {
                        Some(texture) => texture.set(image, TextureOptions::LINEAR),
                        None => {
                            self.texture =
                                Some(ctx.load_texture("design-view", image, TextureOptions::LINEAR))
                        }
                    }
                    self.error = None;
                } else {
                    self.error = Some(format!(
                        "the picture came back {} bytes, not {}",
                        rgba.len(),
                        w * h * 4
                    ));
                }
            }
            Err(e) => self.error = Some(e),
        }
        self.last_draw_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
    }
}

/// Samples per pixel the view is drawn with (MSAA): 1 unless `--msaa` said otherwise.
static MSAA: std::sync::OnceLock<u32> = std::sync::OnceLock::new();

/// Sets the view's samples per pixel (1, 2 or 4) for this run, before the first design opens
/// (`--msaa`). P0 condition 2, measured 2026-11-21 on the reference PC with the plate filling a
/// 1920 × 1017 window while turning: 4 samples 21 FPS, 2 samples 35 FPS, 1 sample 57 FPS (the
/// screen's 60 Hz). So the default is 1 sample while the view moves and a supersampled frame
/// once it is still ([`still_ssaa`]).
pub fn set_msaa(samples: u32) {
    let _ = MSAA.set(samples);
}

/// How much a still view is supersampled (each side): 2 with the default single sample, which
/// gives smooth edges once, when the view stops; 1 (none) when `--msaa` asked for more samples.
fn still_ssaa() -> f32 {
    if MSAA.get().copied().unwrap_or(1) > 1 {
        1.0
    } else {
        2.0
    }
}

/// SolidCraft's viewport pipelines in the window's renderer: installed once per window (a later
/// design reuses them). The scene is drawn offscreen with depth and MSAA ([`set_msaa`], 1 sample
/// by default) where the device has it, then into the window's pass, which has one sample and no
/// depth.
fn install_viewport(rs: &egui_wgpu::RenderState) {
    if rs
        .renderer
        .read()
        .callback_resources
        .get::<Renderer>()
        .is_some()
    {
        return;
    }
    let depth = solidcraft_viewport_gpu::depth_format(&rs.device, true);
    let flags = |f| rs.adapter.get_texture_format_features(f).flags;
    let format = rs.target_format;
    let wanted = MSAA.get().copied().unwrap_or(1);
    let samples = if wanted > 1
        && flags(format).sample_count_supported(wanted)
        && flags(depth).sample_count_supported(wanted)
    {
        wanted
    } else {
        1
    };
    let scene = GpuTarget {
        format,
        depth: Some(depth),
        samples,
        tess: false,
        oit: false,
        edges: false,
    };
    let window = GpuTarget {
        format,
        depth: None,
        samples: 1,
        tess: false,
        oit: false,
        edges: false,
    };
    // What the renderer can do, the draw statistics handle and the GPU meshing still compiling
    // are not needed: bodies are meshed on the CPU here (`gpu_meshing` false).
    let _ = solidcraft_viewport_egui::install(rs, scene, window, false, false, |e| {
        eprintln!("makercad: GPU error in the view: {e}");
    });
}

/// The radius the clipping planes keep in view: everything in `bounds` around the camera's
/// target, as SolidCraft's scenes work it out.
fn view_radius(bounds: &Bounds, cam: &Camera) -> f64 {
    if bounds.is_empty() {
        return cam.half_height().max(10.0) * 2.0;
    }
    (bounds.diagonal() * 0.5).max(cam.half_height()).max(10.0)
        + distance(bounds.center(), cam.target)
}

/// Whether two cameras show the same view.
fn same_view(a: &Camera, b: &Camera) -> bool {
    a.target == b.target
        && a.yaw == b.yaw
        && a.pitch == b.pitch
        && a.roll == b.roll
        && a.distance == b.distance
        && a.fov == b.fov
}

/// The design's box (min, max), or `None` while it is empty.
/// A named size of the design: a user parameter that is a length.
#[derive(Clone, Debug, PartialEq)]
pub struct Size {
    /// Its name in the design ("width").
    pub name: String,
    /// Its value in millimetres.
    pub mm: f64,
    /// What it measures, in a maker's words ("Width (left to right)").
    pub note: String,
}

/// `base`, or `base2`, `base3`... whichever is not in `taken`.
pub fn free_name(taken: &[String], base: &str) -> String {
    if !taken.iter().any(|t| t == base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base}{n}"))
        .find(|name| !taken.contains(name))
        .unwrap_or_else(|| base.to_string())
}

/// The undo step a drilled hole makes, the same words as its panel's heading.
pub const HOLE_LABEL: &str = "Drill a hole";

/// The top of a part, seen from above: its box's corners on the bench (mm), its height (mm),
/// and the body's name.
#[derive(Clone, Debug, PartialEq)]
pub struct Top {
    /// The body's name.
    pub body: String,
    /// The left front corner (least x and y).
    pub min: (f64, f64),
    /// The right back corner.
    pub max: (f64, f64),
    /// How high its top is.
    pub z: f64,
    /// How high its bottom is.
    pub base: f64,
}

/// A body as the browser lists it: its name, whether it is shown, what it is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyRow {
    pub name: String,
    pub shown: bool,
    pub material: Option<String>,
}

/// What a joint's holes are on the timeline, in a maker's words, with the joint's own icon (doc
/// 21 §21.5 step 5): known by the names the joints give their steps (the hardware's for the
/// first, [`HARDWARE`]; free names after it, "Dowel hole 2").
const JOINT_STEPS: [(&str, &str, &str); 9] = [
    ("Dowel (", "a hole for a dowel", "make.join"),
    ("Dowel hole", "a hole for a dowel", "make.join"),
    (
        "Wood screw (",
        "a hole for a screw, countersunk",
        "join.screw",
    ),
    ("Pilot hole", "a pilot hole for a screw", "join.screw"),
    ("Pocket screw (", "a pocket for a screw", "join.pocket"),
    (
        "Pocket pilot",
        "a pilot hole for a pocket screw",
        "join.pocket",
    ),
    ("Cam lock (", "a cam's housing", "join.cam"),
    ("Cam bolt way", "the way for a cam's bolt", "join.cam"),
    ("Cam bolt hole", "a hole for a cam's bolt", "join.cam"),
];

/// A joint's hole by its name ([`JOINT_STEPS`]): what it is, and its icon.
fn joint_step(name: &str) -> Option<(&'static str, &'static str)> {
    JOINT_STEPS
        .iter()
        .find(|(start, ..)| name.starts_with(start))
        .map(|&(_, what, icon)| (what, icon))
}

/// One step of the design's timeline: its name, what it is in a maker's words, its icon, and
/// whether it is left out (suppressed, or past the marker).
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineStep {
    pub name: String,
    pub what: &'static str,
    pub icon: &'static str,
    /// Not built now: left out, or rolled back.
    pub off: bool,
    /// After the timeline's marker: rolled back.
    pub later: bool,
}

/// A side of a part to draw on (Fusion's sketch on a face). The part's box gives the face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Top,
    Front,
    Right,
    Back,
    Left,
}

impl Side {
    /// Every side a drawing can go on, in the order "Draw on" offers them.
    pub const ALL: [Side; 5] = [Side::Top, Side::Front, Side::Right, Side::Back, Side::Left];

    /// How "Draw on" names it.
    pub fn words(self) -> &'static str {
        match self {
            Side::Top => "Its top",
            Side::Front => "Its front",
            Side::Right => "Its right side",
            Side::Back => "Its back",
            Side::Left => "Its left side",
        }
    }
}

/// Where a sketch is drawn: a plane through `origin`, the sketch's own x running along `u` and its
/// y along `v` (unit lengths, square to each other), so a point (a, b) drawn on it is
/// `origin + a·u + b·v`, and a sketch on it is pulled out along `u × v`.
///
/// The bench and a part's top are level planes whose (a, b) are the design's own x and y. A
/// part's side is upright and measured from the middle of that side, across it as a person facing
/// it sees it (left to right) and up, so it is pulled out away from the part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub origin: [f64; 3],
    pub u: [f64; 3],
    pub v: [f64; 3],
}

impl Plane {
    /// The bench top.
    pub const BENCH: Plane = Plane::level(0.0);

    /// The level plane `z` mm up.
    pub const fn level(z: f64) -> Plane {
        Plane {
            origin: [0.0, 0.0, z],
            u: [1.0, 0.0, 0.0],
            v: [0.0, 1.0, 0.0],
        }
    }

    /// Whether it is level, its (a, b) the design's x and y.
    pub fn is_level(&self) -> bool {
        self.u == [1.0, 0.0, 0.0] && self.v == [0.0, 1.0, 0.0] && self.origin[..2] == [0.0, 0.0]
    }

    /// The point of the design (mm) at (a, b) on the plane.
    pub fn at(&self, (a, b): (f64, f64)) -> (f64, f64, f64) {
        let [o, u, v] = [self.origin, self.u, self.v];
        (
            o[0] + a * u[0] + b * v[0],
            o[1] + a * u[1] + b * v[1],
            o[2] + a * u[2] + b * v[2],
        )
    }

    /// The way a sketch on it is pulled out: `u × v`.
    pub fn normal(&self) -> [f64; 3] {
        let [u, v] = [self.u, self.v];
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    }

    /// Where the line from `o` along `d` meets the plane, as (a, b) on it: `None` when the line
    /// runs along the plane or meets it behind `o`.
    pub fn hit(&self, o: [f64; 3], d: [f64; 3]) -> Option<(f64, f64)> {
        let n = self.normal();
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let along = dot(d, n);
        if along.abs() < 1e-9 {
            return None;
        }
        let rel = [
            self.origin[0] - o[0],
            self.origin[1] - o[1],
            self.origin[2] - o[2],
        ];
        let t = dot(rel, n) / along;
        if t <= 0.0 {
            return None;
        }
        let p = [
            o[0] + d[0] * t - self.origin[0],
            o[1] + d[1] * t - self.origin[1],
            o[2] + d[2] * t - self.origin[2],
        ];
        Some((dot(p, self.u), dot(p, self.v)))
    }

    /// `sketch.create`'s parameters for a sketch called `name` on it: a level plane as the XY
    /// plane moved up, any other as SolidCraft's explicit plane in world coordinates.
    fn sketch(&self, name: &str) -> Value {
        if self.is_level() {
            let z = self.origin[2];
            if z.abs() < 1e-9 {
                serde_json::json!({"plane": "XY", "name": name})
            } else {
                serde_json::json!({"plane": "XY", "offset": format!("{z} mm"), "name": name})
            }
        } else {
            serde_json::json!({
                "plane": {"origin": self.origin, "x_dir": self.u, "y_dir": self.v},
                "name": name
            })
        }
    }
}

impl Top {
    /// The plane of one of the part's sides (its box's faces): see [`Plane`].
    pub fn plane(&self, side: Side) -> Plane {
        let (cx, cy, cz) = (
            (self.min.0 + self.max.0) / 2.0,
            (self.min.1 + self.max.1) / 2.0,
            (self.base + self.z) / 2.0,
        );
        let up = [0.0, 0.0, 1.0];
        let (origin, u) = match side {
            Side::Top => return Plane::level(self.z),
            Side::Front => ([cx, self.min.1, cz], [1.0, 0.0, 0.0]),
            Side::Right => ([self.max.0, cy, cz], [0.0, 1.0, 0.0]),
            Side::Back => ([cx, self.max.1, cz], [-1.0, 0.0, 0.0]),
            Side::Left => ([self.min.0, cy, cz], [0.0, -1.0, 0.0]),
        };
        Plane { origin, u, v: up }
    }

    /// How wide and how tall one of its sides is (mm), across and up as [`Top::plane`] measures
    /// it; the top's width and depth.
    pub fn side_size(&self, side: Side) -> (f64, f64) {
        let (w, d, h) = (
            self.max.0 - self.min.0,
            self.max.1 - self.min.1,
            self.z - self.base,
        );
        match side {
            Side::Top => (w, d),
            Side::Front | Side::Back => (w, h),
            Side::Right | Side::Left => (d, h),
        }
    }
}

/// The undo step a drawn circle makes, the same words as its panel's heading.
pub const CIRCLE_LABEL: &str = "Draw a circle";

/// The undo step a shape from points makes, the same words as its panel's heading.
pub const SHAPE_LABEL: &str = "Draw a shape";

/// The undo step choosing a part's material makes, the same words as its panel's heading.
pub const MATERIAL_LABEL: &str = "What it's made of";

/// A part as SolidCraft weighs it.
#[derive(Clone, Debug, PartialEq)]
pub struct Weighed {
    pub volume_mm3: f64,
    /// Its mass (g), when it has a volume.
    pub mass_g: Option<f64>,
    /// Its material's name ("Default" until one is chosen).
    pub material: String,
}

/// The undo step a round-over makes, the same words as its panel's heading.
pub const ROUND_LABEL: &str = "Round over";

/// What a bevel is called, as an undo step and a panel heading.
pub const BEVEL_LABEL: &str = "Bevel";

/// A part's box (mm): its name, its least corner and its greatest.
#[derive(Clone, Debug, PartialEq)]
pub struct PartBox {
    pub name: String,
    pub lo: [f64; 3],
    pub hi: [f64; 3],
}

/// How one part is let into another (doc 21): a dado across the middle of its face, or a rabbet
/// at its edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LetIn {
    Dado,
    Rabbet,
}

impl LetIn {
    /// Its name, as an undo step and on the panel.
    pub fn words(self) -> &'static str {
        match self {
            LetIn::Dado => "Dado",
            LetIn::Rabbet => "Rabbet",
        }
    }

    /// The named size its depth is kept as.
    pub fn size_name(self) -> &'static str {
        match self {
            LetIn::Dado => "dado",
            LetIn::Rabbet => "rabbet",
        }
    }

    /// What its named size measures, in a maker's words.
    pub fn note(self) -> &'static str {
        match self {
            LetIn::Dado => "How deep the dado goes",
            LetIn::Rabbet => "How deep the rabbet goes",
        }
    }
}

/// Where a let-in part meets the part it goes into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    /// The axis they meet along (0 x, 1 y, 2 z), and which way the let-in part goes into the other
    /// (+1 or -1).
    pub axis: usize,
    pub toward: f64,
    /// The middle of the let-in part's face that touches the other (mm): where it is pushed from.
    pub face: [f64; 3],
    /// Where they touch on that face: its least and greatest corner (mm).
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    /// How thick the part it goes into is, along the axis (mm).
    pub thick: f64,
    pub kind: LetIn,
}

/// Two faces within this of each other touch (mm).
const TOUCH: f64 = 0.01;

/// What dowels are called, as an undo step and a panel heading.
pub const DOWELS_LABEL: &str = "Dowels";

/// The hardware a joint's steps carry in their names (doc 21 §21.4), the size in brackets after
/// it in the project's system ("Dowel (8 × 30 mm)"): one step per piece, so the design itself says
/// what to buy, kept with it and following undo, rolling back and switching a step off. A feature
/// carries no other words than its name.
pub const DOWEL: &str = "Dowel";
pub const WOOD_SCREW: &str = "Wood screw";
pub const POCKET_SCREW: &str = "Pocket screw";
pub const CAM_LOCK: &str = "Cam lock";
pub const HARDWARE: [&str; 4] = [DOWEL, WOOD_SCREW, POCKET_SCREW, CAM_LOCK];

/// "a × b" for a size of hardware, the unit said once when both are in mm ("8 × 30 mm").
fn by(a: &str, b: &str) -> String {
    match (a.strip_suffix(" mm"), b.ends_with(" mm")) {
        (Some(a), true) => format!("{a} \u{d7} {b}"),
        _ => format!("{a} \u{d7} {b}"),
    }
}

/// What a butt joint's screws are called, as an undo step and a panel heading.
pub const SCREWS_LABEL: &str = "Screws";

/// A wood screw (doc 21 §21.2): its name on the box, how thick it is, the hole it passes through
/// freely, the pilot it bites into, its countersunk head (mm) and the countersink's angle
/// (degrees). The usual sizes for plywood and hardwood, not sourced to a standard: the box's own
/// sheet wins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WoodScrew {
    pub name: &'static str,
    pub mm: f64,
    pub clearance: f64,
    pub pilot: f64,
    pub head: f64,
    pub angle: f64,
}

/// Inches to mm, for the screw tables.
const IN: f64 = 25.4;

/// The wood screws a household box holds: metric (90 degree heads), then by gauge (82 degree
/// heads; 9/64, 11/64 and 13/64 in clearance; 5/64, 3/32 and 7/64 in pilots).
pub const WOOD_SCREWS: [WoodScrew; 7] = [
    WoodScrew {
        name: "3.5 mm",
        mm: 3.5,
        clearance: 4.0,
        pilot: 2.0,
        head: 7.0,
        angle: 90.0,
    },
    WoodScrew {
        name: "4 mm",
        mm: 4.0,
        clearance: 4.5,
        pilot: 2.5,
        head: 8.0,
        angle: 90.0,
    },
    WoodScrew {
        name: "4.5 mm",
        mm: 4.5,
        clearance: 5.0,
        pilot: 3.0,
        head: 9.0,
        angle: 90.0,
    },
    WoodScrew {
        name: "5 mm",
        mm: 5.0,
        clearance: 5.5,
        pilot: 3.0,
        head: 10.0,
        angle: 90.0,
    },
    WoodScrew {
        name: "#6",
        mm: 0.138 * IN,
        clearance: 9.0 / 64.0 * IN,
        pilot: 5.0 / 64.0 * IN,
        head: 0.27 * IN,
        angle: 82.0,
    },
    WoodScrew {
        name: "#8",
        mm: 0.164 * IN,
        clearance: 11.0 / 64.0 * IN,
        pilot: 3.0 / 32.0 * IN,
        head: 0.32 * IN,
        angle: 82.0,
    },
    WoodScrew {
        name: "#10",
        mm: 0.19 * IN,
        clearance: 13.0 / 64.0 * IN,
        pilot: 7.0 / 64.0 * IN,
        head: 0.37 * IN,
        angle: 82.0,
    },
];

/// The wood screws of `system`: metric by diameter, inches by gauge.
pub fn wood_screws(system: mk_units::system::System) -> &'static [WoodScrew] {
    match system {
        mk_units::system::System::Metric => &WOOD_SCREWS[..4],
        mk_units::system::System::Imperial => &WOOD_SCREWS[4..],
    }
}

/// Where the dowels or the screws between two touching parts go (doc 21 §21.2), each the middle of
/// one on the face they share (mm): along the long side of where they touch, centred across its
/// thin side, 25 mm in from each end (a quarter of it when it is short), two at least and one more
/// for each 125 mm.
pub fn joint_places(c: &Contact) -> Vec<[f64; 3]> {
    let others = [(c.axis + 1) % 3, (c.axis + 2) % 3];
    let span = |j: usize| c.hi[j] - c.lo[j];
    let (long, thin) = if span(others[0]) >= span(others[1]) {
        (others[0], others[1])
    } else {
        (others[1], others[0])
    };
    let length = span(long);
    let inset = 25.0_f64.min(length / 4.0);
    let usable = length - 2.0 * inset;
    let n = ((usable / 125.0).floor() as usize + 1).max(2);
    let step = usable / (n - 1) as f64;
    (0..n)
        .map(|i| {
            let mut at = c.lo;
            at[long] = c.lo[long] + inset + step * i as f64;
            at[thin] = (c.lo[thin] + c.hi[thin]) / 2.0;
            at
        })
        .collect()
}

/// How deep a dowel `length_mm` long goes into the part it goes into, and into the part let in
/// (mm): half of it into the first, but no deeper than two thirds of that part, the rest into the
/// second.
pub fn dowel_depths(c: &Contact, length_mm: f64) -> (f64, f64) {
    let into_outer = (length_mm / 2.0).min(c.thick * 2.0 / 3.0);
    (into_outer, length_mm - into_outer)
}

/// Where a project keeps its joints' instructions (doc 21 §21.4).
pub const JOINTS_ENTRY: &str = "project/joints.json";

/// A joint's instructions in a maker's words (doc 21 §21.4), in the project's system: what to do,
/// in order, every distance from an edge a rule can be put to. Kept with the design by the name of
/// the joint's first step, so a joint undone, rolled back or switched off drops out
/// ([`Design::joints`]).
#[derive(Clone, Debug, PartialEq)]
pub struct JointNote {
    pub step: String,
    pub title: String,
    pub words: Vec<String>,
}

/// What a joint was made with, for its instructions (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Made {
    LetIn { depth: f64 },
    Dowels { diameter: f64, length: f64 },
    Screws { screw: WoodScrew, length: f64 },
    Pockets { length: f64 },
    Cams { from_end: f64 },
}

/// The near side of a part along each axis (x, y, z), as a maker names it: distances are
/// measured from there.
fn near_side(axis: usize) -> &'static str {
    ["left end", "front", "bottom"][axis.min(2)]
}

/// A drill bit's size in `system`: millimetres, or inches in 64ths as bits are marked
/// ("11/64\"").
fn bit(mm: f64, system: mk_units::system::System) -> String {
    match system {
        mk_units::system::System::Metric => mk_units::system::show(mm, system),
        mk_units::system::System::Imperial => {
            let (mut n, mut d) = ((mm / 25.4 * 64.0).round() as u32, 64);
            while n % 2 == 0 && d > 1 {
                n /= 2;
                d /= 2;
            }
            format!("{n}/{d}\"")
        }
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

/// A joint's instructions (doc 21 §21.4): `made` between the part `inner` and the part `outer`
/// where they touch along `c`, every size in `system`, every place measured from a part's near
/// side ([`near_side`]). The joint's first step is not known yet: the note's `step` is empty.
pub fn joint_words(
    made: Made,
    c: &Contact,
    inner: &PartBox,
    outer: &PartBox,
    system: mk_units::system::System,
) -> JointNote {
    let show = |mm: f64| mk_units::system::show(mm, system);
    let others = [(c.axis + 1) % 3, (c.axis + 2) % 3];
    let span = |j: usize| c.hi[j] - c.lo[j];
    let (long, thin) = if span(others[0]) >= span(others[1]) {
        (others[0], others[1])
    } else {
        (others[1], others[0])
    };
    let (a, b) = (inner.name.as_str(), outer.name.as_str());
    let places = joint_places(c);
    let n = places.len();
    let from = |part: &PartBox, k: usize| -> Vec<String> {
        places.iter().map(|q| show(q[k] - part.lo[k])).collect()
    };
    let on_inner = format!(
        "at {} from its {}",
        and_list(&from(inner, long)),
        near_side(long)
    );
    let on_outer = format!(
        "{} from its {}, at {} from its {}",
        show(places[0][thin] - outer.lo[thin]),
        near_side(thin),
        and_list(&from(outer, long)),
        near_side(long)
    );
    let underside = if thin == 2 {
        "underside".to_string()
    } else {
        format!("{} face", near_side(thin))
    };
    match made {
        Made::LetIn { depth } => {
            let kind = c.kind.words().to_lowercase();
            let mut words = vec![format!(
                "Cut a {kind} in {b} for {a}: {} wide, {} deep and {} long.",
                show(span(thin)),
                show(depth),
                show(span(long))
            )];
            words.push(format!(
                "Its near edge is {} from {b}'s {}.",
                show(c.lo[thin] - outer.lo[thin]),
                near_side(thin)
            ));
            let across =
                c.lo[long] <= outer.lo[long] + TOUCH && c.hi[long] >= outer.hi[long] - TOUCH;
            words.push(if across {
                format!("It runs right across {b}.")
            } else {
                format!(
                    "It starts {} from {b}'s {} and stops {} short of the other side.",
                    show(c.lo[long] - outer.lo[long]),
                    near_side(long),
                    show(outer.hi[long] - c.hi[long])
                )
            });
            let length = inner.hi[c.axis] - inner.lo[c.axis] + depth;
            words.push(format!(
                "{a} is {} longer to sit in it: {} from end to end.",
                show(depth),
                show(length)
            ));
            JointNote {
                step: String::new(),
                title: format!("{} in {b} for {a}", c.kind.words()),
                words,
            }
        }
        Made::Dowels { diameter, length } => {
            let (into_outer, into_inner) = dowel_depths(c, length);
            JointNote {
                step: String::new(),
                title: format!("Dowels from {a} into {b}"),
                words: vec![
                    format!(
                        "Mark {n} places on {a}'s end, centred on its {} thickness, {on_inner}.",
                        show(span(thin))
                    ),
                    format!(
                        "Drill each {} across and {} deep into {a}'s end.",
                        bit(diameter, system),
                        show(into_inner)
                    ),
                    format!(
                        "Drill {b}'s face {} deep at the same places: {on_outer}.",
                        show(into_outer)
                    ),
                    format!(
                        "Glue {n} dowels {} into {a}, then bring the parts together.",
                        by(&show(diameter), &show(length))
                    ),
                ],
            }
        }
        Made::Screws { screw, length } => JointNote {
            step: String::new(),
            title: format!("Screws through {b} into {a}"),
            words: vec![
                format!("Mark {n} places on {b}'s outside face: {on_outer}."),
                format!(
                    "Drill each {} right through {b} and countersink it {} across, from the \
                     outside.",
                    bit(screw.clearance, system),
                    bit(screw.head, system)
                ),
                format!(
                    "Hold {a} in place and drill {} pilots {} deep into its end through the holes.",
                    bit(screw.pilot, system),
                    show(length - c.thick)
                ),
                format!("Drive {n} wood screws {}.", by(screw.name, &show(length))),
            ],
        },
        Made::Pockets { length } => JointNote {
            step: String::new(),
            title: format!("Pocket screws from {a} into {b}"),
            words: vec![
                format!("Set the pocket-hole jig for {} stock.", show(span(thin))),
                format!("Drill {n} pockets in {a}'s {underside} at its end, {on_inner}."),
                format!(
                    "Clamp {a} to {b} and drive {n} pocket screws {} long.",
                    show(length)
                ),
            ],
        },
        Made::Cams { from_end } => {
            let k = cams(c, inner, from_end).ok();
            let housing = k.as_ref().map_or(0.0, |k| k.housing_depth);
            let bolt = k.as_ref().map_or(CAM_BOLT_DEPTH, |k| k.bolt_depth);
            JointNote {
                step: String::new(),
                title: format!("Cam locks in {a}, bolted into {b}"),
                words: vec![
                    format!(
                        "Drill {n} cam housings {CAM_HOUSING} mm across and {} deep in {a}'s \
                         {underside}, their middles {} from its end, {on_inner}.",
                        show(housing),
                        show(from_end)
                    ),
                    format!(
                        "Drill an {CAM_BOLT_WAY} mm hole into {a}'s end at each place, at the \
                         middle of its thickness, {} deep, into the housing.",
                        show(from_end)
                    ),
                    format!(
                        "Drill {CAM_BOLT_HOLE} mm holes {} deep in {b}'s face at the same places \
                         ({on_outer}) and screw the bolts in.",
                        show(bolt)
                    ),
                    format!("Fit {a} over the bolts, drop the cams in and turn them to lock."),
                ],
            }
        }
    }
}

/// The joints' instructions as a project entry ([`JOINTS_ENTRY`]).
pub fn joints_json(notes: &[JointNote]) -> Vec<u8> {
    let joints: Vec<Value> = notes
        .iter()
        .map(|n| serde_json::json!({ "step": n.step, "title": n.title, "words": n.words }))
        .collect();
    serde_json::to_vec_pretty(&serde_json::json!({ "version": 1, "joints": joints }))
        .unwrap_or_default()
}

/// The joints' instructions from a project entry; none from one that cannot be read.
pub fn read_joints(bytes: &[u8]) -> Vec<JointNote> {
    let Ok(v) = serde_json::from_slice::<Value>(bytes) else {
        return Vec::new();
    };
    let text = |j: &Value, k: &str| j.get(k).and_then(Value::as_str).map(str::to_string);
    v.get("joints")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|j| {
            Some(JointNote {
                step: text(j, "step")?,
                title: text(j, "title")?,
                words: j
                    .get("words")?
                    .as_array()?
                    .iter()
                    .filter_map(|w| w.as_str().map(str::to_string))
                    .collect(),
            })
        })
        .collect()
}

/// What pocket screws are called, as an undo step and a panel heading.
pub const POCKETS_LABEL: &str = "Pocket screws";

/// A pocket-hole jig (doc 21 §21.2): how steep its pockets are from the face (degrees), and its
/// stepped bit, the pocket the screw's head sits in and the pilot ahead of it (mm; 3/8 in and
/// 9/64 in). The usual jig's, not sourced to a standard.
pub const POCKET_ANGLE_DEG: f64 = 15.0;
pub const POCKET_BORE: f64 = 9.5;
pub const POCKET_PILOT: f64 = 3.5;

/// Where pocket screws go between two touching parts, as a jig drills them.
#[derive(Clone, Debug, PartialEq)]
pub struct Pockets {
    /// Each pocket's middle where it opens on the let-in part's lower face across its thin side
    /// (mm), at [`joint_places`].
    pub mouths: Vec<[f64; 3]>,
    /// The way each is drilled and each screw goes: toward the other part, rising from the face
    /// at [`POCKET_ANGLE_DEG`] (a unit vector).
    pub way: [f64; 3],
    /// From the mouth to where the screw leaves the let-in part's end, at the middle of its
    /// thickness (mm, along `way`).
    pub reach: f64,
    /// How deep the pocket goes before its floor, where the head sits (mm, along `way`).
    pub bore: f64,
    /// How far each screw goes on into the other part (mm, along `way`): just over half of it,
    /// stopping 3 mm short of coming out of that part's far face.
    pub into_outer: f64,
}

/// Why pocket screws do not fit (doc 21 §21.2), with the sizes that say so (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoPocket {
    /// The part with the pockets is thinner than a pocket needs (12 mm).
    TooThin { thick: f64 },
    /// The screw would hardly go into the other part, which is this thick.
    TooShort { length: f64, other: f64 },
    /// The screw is too long for the part with the pockets: its head would sit outside.
    TooLong { length: f64, thick: f64 },
}

impl NoPocket {
    /// What to tell the maker, each size as `show` writes it (the project's system).
    pub fn say(&self, show: impl Fn(f64) -> String) -> String {
        match *self {
            NoPocket::TooThin { thick } => format!(
                "A pocket needs a part at least {} thick to be drilled into; this one is {}.",
                show(12.0),
                show(thick)
            ),
            NoPocket::TooShort { length, other } => format!(
                "A pocket screw {} long would hardly go into the other part, {} thick.",
                show(length),
                show(other)
            ),
            NoPocket::TooLong { length, thick } => format!(
                "A pocket screw {} long is too long for a part {} thick: its head would sit \
                 outside the pocket.",
                show(length),
                show(thick)
            ),
        }
    }
}

/// The pockets for screws `length_mm` long where the let-in part meets the other (doc 21 §21.2):
/// from the let-in part's lower face across its thin side, at the jig's angle, each coming out at
/// the middle of its end. Refused when the part is too thin to take a pocket (under 12 mm), or
/// the screw is too long or too short for it.
pub fn pockets(c: &Contact, length_mm: f64) -> Result<Pockets, NoPocket> {
    let others = [(c.axis + 1) % 3, (c.axis + 2) % 3];
    let span = |j: usize| c.hi[j] - c.lo[j];
    let thin = if span(others[0]) >= span(others[1]) {
        others[1]
    } else {
        others[0]
    };
    let thick = span(thin);
    if thick < 12.0 - TOUCH {
        return Err(NoPocket::TooThin { thick });
    }
    let (sin, cos) = POCKET_ANGLE_DEG.to_radians().sin_cos();
    let reach = thick / 2.0 / sin;
    let into_outer = (length_mm * 0.55).min((c.thick - 3.0) / cos);
    if into_outer < 6.0 {
        return Err(NoPocket::TooShort {
            length: length_mm,
            other: c.thick,
        });
    }
    let bore = reach - (length_mm - into_outer);
    if bore < POCKET_BORE / 2.0 {
        return Err(NoPocket::TooLong {
            length: length_mm,
            thick,
        });
    }
    let mut way = [0.0; 3];
    way[c.axis] = c.toward * cos;
    way[thin] = sin;
    let mouths = joint_places(c)
        .into_iter()
        .map(|at| {
            let mut m = at;
            for (k, w) in way.iter().enumerate() {
                m[k] -= w * reach;
            }
            m
        })
        .collect();
    Ok(Pockets {
        mouths,
        way,
        reach,
        bore,
        into_outer,
    })
}

/// What cam locks are called, as an undo step and a panel heading.
pub const CAMS_LABEL: &str = "Cam locks";

/// The usual knock-down cam and its bolt (doc 21 §21.2), as a flat-pack drilling sheet has them
/// (mm): the cam's round housing, the bolt's way through the part to it, and the hole the bolt
/// screws into in the other part, how deep. Not sourced to a standard: the fitting's own sheet
/// wins. The hardware is metric, so these are too, in any project.
pub const CAM_HOUSING: f64 = 15.0;
pub const CAM_BOLT_WAY: f64 = 8.0;
pub const CAM_BOLT_HOLE: f64 = 5.0;
pub const CAM_BOLT_DEPTH: f64 = 11.0;
/// How far the cam's middle sits from the part's end to start with (mm; 24 is the other usual).
pub const CAM_FROM_END: f64 = 34.0;

/// Where cam locks go between two touching parts.
#[derive(Clone, Debug, PartialEq)]
pub struct Cams {
    /// Where each bolt crosses from one part to the other: the joint's places (mm).
    pub places: Vec<[f64; 3]>,
    /// Each cam's middle on the let-in part's lower face across its thin side (mm), set back
    /// from its end.
    pub housings: Vec<[f64; 3]>,
    /// The way from the let-in part into the other (a unit vector along the joint).
    pub toward: [f64; 3],
    /// Up into the let-in part from the face the cams are set in (a unit vector).
    pub up: [f64; 3],
    /// How deep each housing goes: half the part and 4.5 mm more, so the bolt's way, at the
    /// middle of the part's thickness, runs into it clear of its floor (mm).
    pub housing_depth: f64,
    /// How deep each bolt's hole goes into the other part (mm).
    pub bolt_depth: f64,
}

/// Why cam locks do not fit (doc 21 §21.2), with the sizes that say so (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoCam {
    /// The usual 15 mm cam fits a part 15 to 22 mm thick; the one it goes in is this thick.
    Thickness { thick: f64 },
    /// The cam would break out of the part's end.
    TooNear { from_end: f64 },
    /// The cam would be past the part's far end, this far from the near one.
    TooFar { from_end: f64, room: f64 },
    /// The other part is too thin to take the bolt (under 8 mm).
    ThinOther { other: f64 },
}

impl NoCam {
    /// What to tell the maker, each size as `show` writes it (the project's system).
    pub fn say(&self, show: impl Fn(f64) -> String) -> String {
        match *self {
            NoCam::Thickness { thick } => format!(
                "The usual 15 mm cam fits a part {} to {} thick; this one is {}.",
                show(15.0),
                show(22.0),
                show(thick)
            ),
            NoCam::TooNear { from_end } => format!(
                "A cam {} from the end would break out of it: set it at least {} in.",
                show(from_end),
                show(CAM_HOUSING / 2.0 + 3.0)
            ),
            NoCam::TooFar { from_end, room } => format!(
                "A cam {} from the end would be past the part's far end, {} away.",
                show(from_end),
                show(room)
            ),
            NoCam::ThinOther { other } => format!(
                "The other part is {} thick: too thin to take the cam's bolt.",
                show(other)
            ),
        }
    }
}

/// The cam locks where `inner` meets the part it touches along `c` (doc 21 §21.2), each cam's
/// middle `from_end` mm back from `inner`'s end, set into its lower face across its thin side,
/// and each bolt across the joint at the joint's places. Refused as [`NoCam`] says.
pub fn cams(c: &Contact, inner: &PartBox, from_end: f64) -> Result<Cams, NoCam> {
    let others = [(c.axis + 1) % 3, (c.axis + 2) % 3];
    let span = |j: usize| c.hi[j] - c.lo[j];
    let thin = if span(others[0]) >= span(others[1]) {
        others[1]
    } else {
        others[0]
    };
    let thick = span(thin);
    if !(15.0 - TOUCH..=22.0 + TOUCH).contains(&thick) {
        return Err(NoCam::Thickness { thick });
    }
    if from_end < CAM_HOUSING / 2.0 + 3.0 - TOUCH {
        return Err(NoCam::TooNear { from_end });
    }
    let room = inner.hi[c.axis] - inner.lo[c.axis];
    if from_end + CAM_HOUSING / 2.0 + 3.0 > room + TOUCH {
        return Err(NoCam::TooFar { from_end, room });
    }
    if c.thick < 8.0 - TOUCH {
        return Err(NoCam::ThinOther { other: c.thick });
    }
    let mut toward = [0.0; 3];
    toward[c.axis] = c.toward;
    let mut up = [0.0; 3];
    up[thin] = 1.0;
    let places = joint_places(c);
    let housings = places
        .iter()
        .map(|at| {
            let mut h = *at;
            h[c.axis] -= c.toward * from_end;
            h[thin] = c.lo[thin];
            h
        })
        .collect();
    Ok(Cams {
        places,
        housings,
        toward,
        up,
        housing_depth: thick / 2.0 + 4.5,
        bolt_depth: CAM_BOLT_DEPTH.min(c.thick - 3.0),
    })
}

/// Where `inner` touches `outer`, from their boxes (doc 21 §21.3): along one axis a face of each
/// lies on the other's, and they overlap across the other two. `inner`'s face must lie within
/// `outer`'s (a shelf's end within a side's face), which says which way round they go. A rabbet
/// when the place they touch reaches `outer`'s edge across its thin side, else a dado. Parts that
/// overlap, do not touch, or go the other way round, are refused with what to do.
pub fn contact(inner: &PartBox, outer: &PartBox) -> Result<Contact, String> {
    let overlap = |k: usize| inner.lo[k] < outer.hi[k] - TOUCH && inner.hi[k] > outer.lo[k] + TOUCH;
    if (0..3).all(overlap) {
        return Err(format!(
            "{} and {} overlap: make the joint from parts that touch.",
            inner.name, outer.name
        ));
    }
    for k in 0..3 {
        let others = [(k + 1) % 3, (k + 2) % 3];
        if !others.iter().all(|&j| overlap(j)) {
            continue;
        }
        let toward = if (inner.hi[k] - outer.lo[k]).abs() <= TOUCH {
            1.0
        } else if (inner.lo[k] - outer.hi[k]).abs() <= TOUCH {
            -1.0
        } else {
            continue;
        };
        let within = others
            .iter()
            .all(|&j| inner.lo[j] >= outer.lo[j] - TOUCH && inner.hi[j] <= outer.hi[j] + TOUCH);
        if !within {
            return Err(format!(
                "{}'s end is bigger than where it meets {}: let {} into {} instead.",
                inner.name, outer.name, outer.name, inner.name
            ));
        }
        let plane = if toward > 0.0 {
            inner.hi[k]
        } else {
            inner.lo[k]
        };
        let (mut lo, mut hi, mut face) = ([plane; 3], [plane; 3], [plane; 3]);
        for &j in &others {
            lo[j] = inner.lo[j].max(outer.lo[j]);
            hi[j] = inner.hi[j].min(outer.hi[j]);
            face[j] = (inner.lo[j] + inner.hi[j]) / 2.0;
        }
        let thin = if hi[others[0]] - lo[others[0]] <= hi[others[1]] - lo[others[1]] {
            others[0]
        } else {
            others[1]
        };
        let at_edge = (lo[thin] - outer.lo[thin]).abs() <= TOUCH
            || (hi[thin] - outer.hi[thin]).abs() <= TOUCH;
        return Ok(Contact {
            axis: k,
            toward,
            face,
            lo,
            hi,
            thick: outer.hi[k] - outer.lo[k],
            kind: if at_edge { LetIn::Rabbet } else { LetIn::Dado },
        });
    }
    Err(format!(
        "{} does not touch {}: move it against it first.",
        inner.name, outer.name
    ))
}

/// The points that name `which` edges of the part whose box is `top` to the kernel (each edge's
/// middle): the box's edge set, or the edges clicked. None picked is refused.
fn edge_points(top: &Top, which: Edges, picked: &[PickedEdge]) -> Result<Vec<[f64; 3]>, String> {
    let points: Vec<[f64; 3]> = if which == Edges::Picked {
        picked.iter().map(|e| [e.mid.0, e.mid.1, e.mid.2]).collect()
    } else {
        edge_segments(top, which)
            .iter()
            .map(|[a, b]| [(a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, (a.2 + b.2) / 2.0])
            .collect()
    };
    if points.is_empty() {
        return Err("no edges were picked".into());
    }
    Ok(points)
}

/// Which edges of a part a round-over takes, in a maker's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edges {
    /// The four edges round its top: the ones a hand runs along.
    Top,
    /// Every edge, top, bottom and the upright corners.
    All,
    /// The four upright corners.
    Upright,
    /// The edges clicked on the part, one by one.
    Picked,
}

impl Edges {
    /// Every choice, in the panel's order.
    pub const ALL: [Edges; 4] = [Edges::Top, Edges::Upright, Edges::All, Edges::Picked];

    /// The choice in the panel.
    pub fn words(self) -> &'static str {
        match self {
            Edges::Top => "The top edges",
            Edges::Upright => "The corners",
            Edges::All => "Every edge",
            Edges::Picked => "The ones I click",
        }
    }
}

/// How near the pointer must be to an edge, on screen, for a click to pick it (points).
pub const EDGE_REACH: f32 = 12.0;

/// How near the pointer must be to a corner, on screen, for a right-click to mean the corner and
/// not the edge (points).
pub const CORNER_REACH: f32 = 10.0;

/// Two points of the part closer than this are one (mm): the kernel's ends of two edges meet
/// to far better than a hundredth.
const SAME_POINT: f64 = 0.01;

/// How far apart two points are (mm).
fn apart(a: (f64, f64, f64), b: (f64, f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2) + (a.2 - b.2).powi(2)).sqrt()
}

/// What the pointer is on, for the marking menu: S6.3 gives a face, an edge, a point and empty
/// space each their own set. An edge and a corner are of the part the tools work on (the newest
/// shown); any part's face is a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Under {
    /// Nothing: the bench, the floor, the sky.
    Space,
    /// A part, away from the edges a click would take.
    Face,
    /// One edge of the part.
    Edge(PickedEdge),
    /// A corner of the part: where it is (mm), and how many edges meet there.
    Corner { at: (f64, f64, f64), edges: usize },
}

/// One edge of a part as the kernel lists it: where it starts, the point halfway along it (which
/// names it to `solid.fillet`), and where it ends (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickedEdge {
    pub start: (f64, f64, f64),
    pub mid: (f64, f64, f64),
    pub end: (f64, f64, f64),
}

impl PickedEdge {
    /// The edge drawn as two straight pieces through its middle: exact for a straight edge, a
    /// fair sketch of a curved one.
    pub fn polyline(&self) -> [(f64, f64, f64); 3] {
        [self.start, self.mid, self.end]
    }

    /// How far `p` is from the edge (mm), along its two pieces.
    pub fn distance_to(&self, p: (f64, f64, f64)) -> f64 {
        let to = |a: (f64, f64, f64), b: (f64, f64, f64)| {
            let ab = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
            let ap = (p.0 - a.0, p.1 - a.1, p.2 - a.2);
            let len2 = ab.0 * ab.0 + ab.1 * ab.1 + ab.2 * ab.2;
            let t = if len2 > 0.0 {
                ((ap.0 * ab.0 + ap.1 * ab.1 + ap.2 * ab.2) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let q = (a.0 + ab.0 * t, a.1 + ab.1 * t, a.2 + ab.2 * t);
            ((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2) + (p.2 - q.2).powi(2)).sqrt()
        };
        to(self.start, self.mid).min(to(self.mid, self.end))
    }

    /// How long the edge is (mm), along its two pieces: exact for a straight edge, short of a
    /// curved one.
    pub fn length(&self) -> f64 {
        apart(self.start, self.mid) + apart(self.mid, self.end)
    }

    /// Whether the edge is straight: its middle on the line from end to end.
    pub fn is_straight(&self) -> bool {
        self.length() - apart(self.start, self.end) <= SAME_POINT
    }

    /// Whether this is the same edge as `other` (the same middle, to a hundredth of a mm).
    pub fn same(&self, other: &PickedEdge) -> bool {
        let (a, b) = (self.mid, other.mid);
        (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01 && (a.2 - b.2).abs() < 0.01
    }
}

/// How far `p` is from the segment `a`–`b` on screen (points).
fn segment_distance(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    let t = if len2 > 0.0 {
        ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p - (a + ab * t)).length()
}

/// The straight edges of a part's box that `which` names, each by its two ends (mm).
pub fn edge_segments(top: &Top, which: Edges) -> Vec<[(f64, f64, f64); 2]> {
    let corners = [
        (top.min.0, top.min.1),
        (top.max.0, top.min.1),
        (top.max.0, top.max.1),
        (top.min.0, top.max.1),
    ];
    let ring = |z: f64| {
        (0..4).map(move |i| {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            [(a.0, a.1, z), (b.0, b.1, z)]
        })
    };
    let upright = corners.map(|(x, y)| [(x, y, top.base), (x, y, top.z)]);
    match which {
        Edges::Top => ring(top.z).collect(),
        Edges::Upright => upright.to_vec(),
        Edges::All => ring(top.z).chain(ring(top.base)).chain(upright).collect(),
        // Picked edges are the panel's own list, not the box's.
        Edges::Picked => Vec::new(),
    }
}

/// What "Make it solid" makes of an outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pull {
    /// Its own new part (an outline on the bench).
    NewPart,
    /// Added onto the part the outline is drawn on, as one piece with it.
    AddOn,
    /// Cut down into that part: a pocket, a recess, a slot.
    CutIn,
}

impl Pull {
    /// Every choice, in the panel's order.
    pub const ALL: [Pull; 3] = [Pull::NewPart, Pull::AddOn, Pull::CutIn];

    /// The choice in the panel.
    pub fn words(self) -> &'static str {
        match self {
            Pull::NewPart => "A new part",
            Pull::AddOn => "Added onto the part",
            Pull::CutIn => "Cut into the part",
        }
    }
}

/// The `parameters.add` step for a named length.
fn size_param(name: &str, mm: f64, note: &str) -> (&'static str, Value) {
    (
        "parameters.add",
        serde_json::json!({"name": name, "expression": format!("{mm} mm"), "comment": note}),
    )
}

/// Whether the design has a shown body. Not [`design_box`]: the engine's bounds count the sketches
/// it draws too, and an outline is not yet a part.
fn has_bodies(session: &Session) -> bool {
    session.world_state().is_ok_and(|st| {
        st.bodies
            .iter()
            .any(|body| session.body_visible(&body.name))
    })
}

fn design_box(session: &Session) -> Option<(Vec3, Vec3)> {
    solidcraft_engine::view::bounds(session)
        .ok()
        .filter(|b| !b.is_empty())
        .map(|b| (b.min, b.max))
}

fn distance(a: Vec3, b: Vec3) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

/// SolidCraft's examples, in its order: (name, one line on what it is).
pub fn examples() -> Vec<(&'static str, &'static str)> {
    solidcraft_engine::sample::samples()
        .into_iter()
        .map(|s| (s.name, s.about))
        .collect()
}

/// The label of the latest step of `part` (`None`: the model) in an undo or redo list, the way
/// `edit.undo` picks the step it takes back.
fn step_label(steps: &[solidcraft_engine::Snapshot], part: Option<u64>) -> Option<&str> {
    steps
        .iter()
        .rev()
        .find(|s| s.part == part)
        .map(|s| s.label.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_name_the_engines_own_steps() {
        let mut d = Design::sample().expect("the sample builds");
        let last = d
            .undo_label()
            .map(str::to_string)
            .expect("the sample's steps are in its history");
        assert_eq!(d.redo_label(), None);
        d.undo().expect("undo");
        assert_eq!(
            d.redo_label(),
            Some(last.as_str()),
            "redo puts back what undo took"
        );
        d.redo().expect("redo");
        assert_eq!(d.undo_label(), Some(last.as_str()));
        assert_eq!(d.redo_label(), None);
    }

    fn blank() -> Design {
        Design::from_script("Spice rack", &serde_json::json!({"commands": []}))
            .expect("an empty design starts")
    }

    /// The wheel zooms toward the pointer: the point under it stays under it, in and out, away
    /// from the middle of the view.
    #[test]
    fn the_wheel_zooms_toward_the_pointer() {
        let mut d = blank();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let at = pos2(620.0, 140.0);
        for factor in [0.5, 2.0] {
            let anchor = d.zoom_anchor(rect, at);
            d.camera.zoom_at(factor, Some(anchor));
            let seen = d
                .on_screen(rect, (anchor.x, anchor.y, anchor.z))
                .expect("still in front");
            assert!((seen - at).length() < 0.5, "{factor}: {seen:?}");
        }
    }

    /// A view asked for turns toward it, it does not jump: the camera is where it was until the
    /// view is drawn, and one asked for while another turn is under way replaces it.
    #[test]
    fn a_view_asked_for_is_a_turn_toward_it() {
        let mut d = blank();
        let before = d.camera;
        d.look_toward((0.0, 0.0, 1.0));
        assert_eq!(d.camera, before, "nothing moves until the next frame");
        let to = d.glide_to.expect("a turn to start");
        assert!(to.back().z > 0.999, "toward the top");
        assert_eq!(to.target, before.target, "keeping what is in the middle");
        assert_eq!(to.distance, before.distance, "and how near it is");
        d.glide(|d| d.look_from(StandardView::Front));
        assert!(d.glide_to.expect("the newer turn").back().y < -0.999);
    }

    /// An answer given outside the engine (a skip, what it is for) is one undo step too, taken
    /// back and put back in turn with the engine's own (doc 19 S10.13).
    #[test]
    fn an_answer_is_an_undo_step_in_turn_with_the_engines() {
        use crate::journey::{Stage, OUTLINE_VERB, SOLID_VERB};
        let skip_label = "Skip \u{201c}What it's made of\u{201d}";
        let mut d = blank();
        let skip = Answer::Skip(Stage::Material);
        d.answered(skip.clone());
        assert_eq!(
            d.undo_label(),
            Some(skip_label),
            "an answer on an empty design"
        );
        d.draw_outline((0.0, 0.0), 300.0, 200.0).expect("draws");
        let named = Answer::Intent {
            before: ("Spice rack".into(), None),
            after: ("Rack".into(), Some("Holds jars".into())),
        };
        d.answered(named.clone());
        d.make_solid(18.0).expect("pulls up");
        assert_eq!(d.undo_label(), Some(SOLID_VERB));

        // Back: the body, the intent, the outline, the skip; then nothing.
        assert_eq!(d.undo(), Ok(None));
        assert!(!d.has_body());
        assert_eq!(d.undo_label(), Some("What it is for"));
        assert_eq!(d.undo(), Ok(Some(named.clone())));
        assert_eq!(d.undo_label(), Some(OUTLINE_VERB));
        assert_eq!(d.undo(), Ok(None));
        assert!(!d.has_outline());
        assert_eq!(d.undo(), Ok(Some(skip.clone())));
        assert_eq!(d.undo_label(), None);

        // Forward again, in the same order.
        assert_eq!(d.redo_label(), Some(skip_label));
        assert_eq!(d.redo(), Ok(Some(skip.clone())));
        assert_eq!(d.redo(), Ok(None));
        assert!(d.has_outline());
        assert_eq!(d.redo_label(), Some("What it is for"));
        assert_eq!(d.redo(), Ok(Some(named)));
        assert_eq!(d.redo(), Ok(None));
        assert!(d.has_body());

        // A new step after an answer was taken back: it can no longer be put back, as with any
        // step undone before a new one.
        assert_eq!(d.undo(), Ok(None));
        assert!(d.undo().expect("the intent").is_some());
        d.make_solid(10.0).expect("pulls up again");
        assert_eq!(d.redo_label(), None);
        // And a new answer clears what the engine could redo.
        assert_eq!(d.undo(), Ok(None));
        assert_eq!(d.redo_label(), Some(SOLID_VERB));
        d.answered(skip);
        assert_eq!(d.redo_label(), None);
        assert!(d.redo().is_err(), "nothing to put back");
        assert!(!d.has_body());
    }

    /// The journey's first two tools on an empty design, as a person would run them: an outline,
    /// then a body, each one undo step with the step's own name (doc 19 S10.13).
    #[test]
    fn the_outline_and_make_it_solid_are_one_undo_step_each() {
        let mut d = blank();
        assert!(!d.has_outline() && !d.has_body());
        let before = d.session.undo.len();

        d.draw_outline((0.0, 0.0), 300.0, 200.0)
            .expect("the outline draws");
        assert!(
            d.has_outline() && !d.has_body(),
            "an outline is not yet a part"
        );
        assert!(
            design_box(&d.session).is_some(),
            "but it is drawn, so the stage has a size"
        );
        assert_eq!(d.session.undo.len(), before + 1, "three commands, one step");
        assert_eq!(d.undo_label(), Some(crate::journey::OUTLINE_VERB));

        d.make_solid(18.0).expect("it pulls up");
        assert!(d.has_body());
        assert_eq!(d.session.undo.len(), before + 2);
        assert_eq!(d.undo_label(), Some(crate::journey::SOLID_VERB));
        let (min, max) = design_box(&d.session).expect("a body");
        let size = [max.x - min.x, max.y - min.y, max.z - min.z];
        for (got, want) in size.iter().zip([300.0, 200.0, 18.0]) {
            assert!((got - want).abs() < 1e-6, "{size:?}");
        }

        // One undo takes the body back and leaves the outline; a second takes the outline.
        d.undo().expect("undo");
        assert!(!d.has_body() && d.has_outline());
        d.undo().expect("undo");
        assert!(!d.has_outline() && !d.has_body());
    }

    /// An answer stays editable in place, with the same effect (doc 19 S10.4): the outline's and
    /// the height's sizes are named, listed, and changed together as one undo step.
    #[test]
    fn the_sizes_are_named_listed_and_changed_in_place() {
        let mut d = blank();
        d.draw_outline((0.0, 0.0), 300.0, 200.0).expect("draws");
        d.make_solid(18.0).expect("pulls up");
        let sizes = d.sizes();
        let named: Vec<(&str, f64)> = sizes.iter().map(|s| (s.name.as_str(), s.mm)).collect();
        assert_eq!(
            named,
            [("width", 300.0), ("depth", 200.0), ("height", 18.0)]
        );
        assert_eq!(sizes[0].note, "Width (left to right)");

        let undo = d.session.undo.len();
        d.set_sizes(&[("width".into(), 350.0), ("height".into(), 25.0)])
            .expect("changes");
        assert_eq!(d.session.undo.len(), undo + 1, "one step");
        assert_eq!(d.undo_label(), Some("Change a size"));
        let (min, max) = design_box(&d.session).expect("a body");
        let size = [max.x - min.x, max.y - min.y, max.z - min.z];
        for (got, want) in size.iter().zip([350.0, 200.0, 25.0]) {
            assert!((got - want).abs() < 1e-6, "{size:?}");
        }
        d.undo().expect("undo");
        let (min, max) = design_box(&d.session).expect("a body");
        assert!(
            (max.x - min.x - 300.0).abs() < 1e-6,
            "undo puts the width back"
        );
    }

    /// Dragging on the view lands where the eye sees it: a bench point shown on screen reads back
    /// as the same point.
    #[test]
    fn a_point_on_the_bench_and_on_the_screen_are_the_same_point() {
        let d = blank();
        let rect = Rect::from_min_size(pos2(100.0, 50.0), egui::vec2(800.0, 600.0));
        for p in [(0.0, 0.0), (50.0, -30.0), (-120.0, 75.0)] {
            let seen = d
                .on_screen(rect, (p.0, p.1, 0.0))
                .expect("in front of the camera");
            let (x, y) = d
                .on_bench(rect, seen)
                .expect("the view looks down at the bench");
            assert!(
                (x - p.0).abs() < 0.5 && (y - p.1).abs() < 0.5,
                "{p:?} came back as {x}, {y}"
            );
            // The same on a part's top, 18 mm up.
            let seen = d.on_screen(rect, (p.0, p.1, 18.0)).expect("in front");
            let (x, y) = d.on_plane(rect, seen, 18.0).expect("looks down at it");
            assert!(
                (x - p.0).abs() < 0.5 && (y - p.1).abs() < 0.5,
                "{p:?} came back as {x}, {y}"
            );
        }
    }

    /// The volume of the design's one body (mm³), as the engine measures it.
    fn volume(d: &mut Design) -> f64 {
        let inspected = d
            .execute(
                "document.inspect",
                &serde_json::json!({"measure": true, "timeline": false}),
            )
            .expect("inspects");
        inspected["bodies"][0]["volume_mm3"]
            .as_f64()
            .unwrap_or_else(|| panic!("a closed body: {inspected}"))
    }

    /// A hole drilled into the board's top goes right through it, is one undo step named after
    /// its panel, and its diameter is a named size that changes the hole in place.
    #[test]
    fn a_drilled_hole_goes_through_as_one_step_and_its_size_stays_editable() {
        let mut d = blank();
        assert_eq!(d.top(), None, "nothing to drill yet");
        d.draw_outline((0.0, 0.0), 300.0, 200.0).expect("draws");
        d.make_solid(18.0).expect("pulls up");
        let top = d.top().expect("a part");
        assert_eq!((top.min, top.max), ((-150.0, -100.0), (150.0, 100.0)));
        assert!((top.z - 18.0).abs() < 1e-6, "{top:?}");
        let board = 300.0 * 200.0 * 18.0;
        assert!((volume(&mut d) - board).abs() < 1.0);

        let steps = d.session.undo.len();
        d.drill((-100.0, 0.0, top.z), 10.0, None).expect("drills");
        assert_eq!(d.session.undo.len(), steps + 1, "one undo step");
        assert_eq!(d.undo_label(), Some(HOLE_LABEL));
        assert_eq!(HOLE_LABEL, crate::tools::Tool::Hole.heading());
        let through = |r: f64| board - std::f64::consts::PI * r * r * 18.0;
        assert!(
            (volume(&mut d) - through(5.0)).abs() < 1.0,
            "{}",
            volume(&mut d)
        );

        let hole = d
            .sizes()
            .into_iter()
            .find(|s| s.name == "hole")
            .expect("named");
        assert_eq!((hole.mm, hole.note.as_str()), (10.0, "Hole diameter"));
        d.set_sizes(&[("hole".into(), 20.0)]).expect("changes");
        assert!(
            (volume(&mut d) - through(10.0)).abs() < 1.0,
            "{}",
            volume(&mut d)
        );

        // Off the part, the kernel refuses it and nothing changes.
        let steps = d.session.undo.len();
        assert!(d.drill((500.0, 0.0, top.z), 10.0, None).is_err());
        assert_eq!(d.session.undo.len(), steps);
        assert!((volume(&mut d) - through(10.0)).abs() < 1.0);

        // A second hole gets its own names.
        d.drill((100.0, 0.0, top.z), 6.0, None)
            .expect("drills again");
        assert!(d.sizes().iter().any(|s| s.name == "hole2"));
        assert!(d.session.doc.features.iter().any(|f| f.name == "Hole 2"));
    }

    /// A hole that stops short takes out a flat-bottomed cylinder that deep, no more, as one undo
    /// step; its depth is a named size that changes it in place.
    #[test]
    fn a_hole_that_stops_short_goes_that_deep_and_its_depth_stays_editable() {
        let mut d = board();
        let top = d.top().expect("a part");
        let board = 300.0 * 200.0 * 18.0;
        let steps = d.session.undo.len();
        // An M4 screw's clearance hole, 4.5 mm, 10 mm deep.
        d.drill((0.0, 0.0, top.z), 4.5, Some(10.0)).expect("drills");
        assert_eq!(d.session.undo.len(), steps + 1, "one undo step");
        let blind = |depth: f64| board - std::f64::consts::PI * 2.25 * 2.25 * depth;
        assert!(
            (volume(&mut d) - blind(10.0)).abs() < 1.0,
            "{}",
            volume(&mut d)
        );
        let depth = d
            .sizes()
            .into_iter()
            .find(|s| s.name == "hole_depth")
            .expect("named");
        assert!((depth.mm - 10.0).abs() < 1e-9);
        d.set_sizes(&[("hole_depth".into(), 15.0)])
            .expect("changes");
        assert!(
            (volume(&mut d) - blind(15.0)).abs() < 1.0,
            "{}",
            volume(&mut d)
        );
    }

    /// A circle drawn away from the origin and made solid is a disc of exactly that size there;
    /// its diameter is a named size that changes it in place; it is one undo step.
    #[test]
    fn a_circle_made_solid_is_a_disc_and_its_diameter_stays_editable() {
        let mut d = blank();
        let steps = d.session.undo.len();
        d.draw_circle((50.0, 0.0), 100.0).expect("draws");
        assert_eq!(d.session.undo.len(), steps + 1, "one undo step");
        assert_eq!(d.undo_label(), Some(CIRCLE_LABEL));
        assert_eq!(CIRCLE_LABEL, crate::tools::Tool::Circle.heading());
        assert!(d.has_outline() && !d.has_body());
        d.make_solid(18.0).expect("pulls up");
        let disc = |r: f64| std::f64::consts::PI * r * r * 18.0;
        assert!(
            (volume(&mut d) - disc(50.0)).abs() < 1.0,
            "{}",
            volume(&mut d)
        );
        let top = d.top().expect("a part");
        assert!(
            top.min.0.abs() < 1e-6 && (top.max.0 - 100.0).abs() < 1e-6,
            "{top:?}"
        );
        let size = d
            .sizes()
            .into_iter()
            .find(|s| s.name == "diameter")
            .expect("named");
        assert_eq!((size.mm, size.note.as_str()), (100.0, "Diameter (across)"));
        d.set_sizes(&[("diameter".into(), 120.0)]).expect("changes");
        assert!(
            (volume(&mut d) - disc(60.0)).abs() < 1.0,
            "{}",
            volume(&mut d)
        );
        // A second circle has its own names.
        d.draw_circle((300.0, 0.0), 40.0).expect("draws again");
        assert!(d.sizes().iter().any(|s| s.name == "diameter2"));
        assert!(d.session.doc.features.iter().any(|f| f.name == "Circle 2"));
    }

    /// The timeline is the design's steps in order, each in a maker's words with its icon.
    #[test]
    fn the_timeline_is_the_steps_in_order() {
        assert!(blank().timeline().is_empty());
        let mut d = board();
        d.drill((0.0, 0.0, 18.0), 5.0, None).expect("drills");
        let steps = d.timeline();
        assert!(steps.len() >= 3, "{steps:?}");
        assert_eq!(
            (steps[0].name.as_str(), steps[0].icon),
            ("Outline", "sketch.new")
        );
        assert_eq!(steps[1].icon, "make.extrude", "{steps:?}");
        let last = steps.last().expect("steps");
        assert_eq!(last.name, "Hole", "{steps:?}");
        assert!(steps.iter().all(|s| !s.off));
    }

    /// The browser's lists: the bodies (shown or not, and their material), the drawings; hiding a
    /// body is one undo step and the design then has no shown part.
    #[test]
    fn the_browser_lists_bodies_and_drawings_and_hides_a_body() {
        let mut d = board();
        let bodies = d.bodies();
        assert_eq!(bodies.len(), 1, "{bodies:?}");
        assert!(bodies[0].shown && bodies[0].material.is_none());
        assert_eq!(d.drawings(), ["Outline"]);
        let name = bodies[0].name.clone();
        d.show_body(&name, false).expect("hides");
        assert!(!d.bodies()[0].shown);
        assert!(!d.has_body(), "no part is shown");
        d.undo().expect("undo");
        assert!(d.bodies()[0].shown, "one Undo shows it again");
    }

    /// A board 300 x 200 x 18 mm, made the journey's way.
    fn board() -> Design {
        let mut d = blank();
        d.draw_outline((0.0, 0.0), 300.0, 200.0).expect("draws");
        d.make_solid(18.0).expect("pulls up");
        d
    }

    #[test]
    fn the_edges_of_a_part_are_named_the_way_a_maker_picks_them() {
        let top = board().top().expect("a part");
        assert!(top.base.abs() < 1e-6, "{top:?}");
        let count = |which| edge_segments(&top, which).len();
        assert_eq!(
            (count(Edges::Top), count(Edges::Upright), count(Edges::All)),
            (4, 4, 12)
        );
        for [a, b] in edge_segments(&top, Edges::Top) {
            assert!(
                (a.2 - top.z).abs() < 1e-9 && (b.2 - top.z).abs() < 1e-9,
                "on the top"
            );
        }
        let corners = edge_segments(&top, Edges::Upright);
        assert_eq!(
            corners[0],
            [(-150.0, -100.0, top.base), (-150.0, -100.0, top.z)]
        );
    }

    /// Rounding the upright corners takes out four exact quarter-round prisms; the top edges take
    /// out their section along the edges, mitred where they meet; a radius too big for the board
    /// is refused and changes nothing. Each is one undo step, its radius a named size.
    #[test]
    fn round_over_takes_off_what_a_router_would() {
        let board_mm3 = 300.0 * 200.0 * 18.0;
        // The cross-section a round-over of radius r takes off one edge.
        let section = |r: f64| (1.0 - std::f64::consts::FRAC_PI_4) * r * r;

        let mut d = board();
        let steps = d.session.undo.len();
        d.round_over(Edges::Upright, 20.0, &[])
            .expect("rounds the corners");
        assert_eq!(d.session.undo.len(), steps + 1, "one undo step");
        assert_eq!(d.undo_label(), Some(ROUND_LABEL));
        assert_eq!(ROUND_LABEL, crate::tools::Tool::Round.heading());
        let taken = board_mm3 - volume(&mut d);
        assert!((taken - 4.0 * section(20.0) * 18.0).abs() < 1.0, "{taken}");
        let round = d
            .sizes()
            .into_iter()
            .find(|s| s.name == "roundover")
            .expect("named");
        assert_eq!((round.mm, round.note.as_str()), (20.0, "Round-over radius"));

        let mut d = board();
        d.round_over(Edges::Top, 3.0, &[])
            .expect("rounds the top edges");
        let taken = board_mm3 - volume(&mut d);
        // Along the 1000 mm of edge, less what the mitres at the four corners save.
        let (most, least) = (section(3.0) * 1000.0, section(3.0) * (1000.0 - 8.0 * 3.0));
        assert!(
            taken < most + 0.5 && taken > least,
            "{taken} not in {least}..{most}"
        );

        let mut d = board();
        let steps = d.session.undo.len();
        let why = d
            .round_over(Edges::All, 10.0, &[])
            .expect_err("10 + 10 is more than 18");
        assert!(why.contains("solid.fillet"), "{why}");
        assert_eq!(d.session.undo.len(), steps, "nothing changed");
        assert!((volume(&mut d) - board_mm3).abs() < 1.0);
    }

    /// Saying what the board is made of gives it SolidCraft's mass for that material at once,
    /// as one undo step; a kind SolidCraft lacks is made in the design once, and one it has is
    /// used as it is.
    #[test]
    fn a_part_made_of_a_kind_weighs_its_volume_times_the_density() {
        let mut d = board();
        assert!(!d.has_material());
        let start = d.weigh().expect("measured");
        assert_eq!(start.material, solidcraft_doc::DEFAULT_MATERIAL);
        let cm3 = 300.0 * 200.0 * 18.0 / 1000.0;

        let steps = d.session.undo.len();
        let ply = crate::materials::kind("Birch plywood").expect("in the catalogue");
        d.make_of(ply).expect("assigns");
        assert_eq!(d.session.undo.len(), steps + 1, "one undo step");
        assert_eq!(d.undo_label(), Some(MATERIAL_LABEL));
        let w = d.weigh().expect("measured");
        assert_eq!(w.material, "Birch plywood");
        let g = w.mass_g.expect("a mass");
        assert!((g - cm3 * 0.68).abs() < 0.5, "{g}");
        assert!(d.has_material());

        let oak = crate::materials::kind("Oak").expect("in the catalogue");
        d.make_of(oak).expect("assigns a built-in");
        let g = d.weigh().and_then(|w| w.mass_g).expect("a mass");
        assert!((g - cm3 * 0.75).abs() < 0.5, "{g}");

        d.make_of(ply).expect("back to ply, not made twice");
        let made = d
            .session
            .doc
            .user_materials
            .iter()
            .filter(|m| m.name == "Birch plywood")
            .count();
        assert_eq!(made, 1);
    }

    /// An L clicked corner by corner and made solid is exactly that L: its area times its
    /// height. The shape is one undo step; fewer than three corners are refused.
    #[test]
    fn a_shape_from_points_is_exactly_the_corners_clicked() {
        let mut d = blank();
        let steps = d.session.undo.len();
        let l = [
            (0.0, 0.0),
            (200.0, 0.0),
            (200.0, 50.0),
            (50.0, 50.0),
            (50.0, 150.0),
            (0.0, 150.0),
        ];
        d.draw_shape_at(&l, &Plane::BENCH).expect("draws the L");
        assert_eq!(d.session.undo.len(), steps + 1, "one undo step");
        assert_eq!(d.undo_label(), Some(SHAPE_LABEL));
        d.make_solid(18.0).expect("pulls up");
        let area = 200.0 * 50.0 + 50.0 * 100.0;
        assert!(
            (volume(&mut d) - area * 18.0).abs() < 1.0,
            "{}",
            volume(&mut d)
        );
        assert!(d.draw_shape_at(&l[..2], &Plane::BENCH).is_err());

        // Its sides are named sizes: the first four, the last two being settled by them (its
        // sides are held level and upright, and its first corner sits on the origin).
        let sides: Vec<(String, f64)> = d
            .sizes()
            .into_iter()
            .filter(|s| s.name.starts_with("side"))
            .map(|s| (s.name, s.mm))
            .collect();
        let want = [
            ("side1", 200.0),
            ("side2", 50.0),
            ("side3", 150.0),
            ("side4", 100.0),
        ];
        assert_eq!(
            sides,
            want.map(|(n, mm)| (n.to_string(), mm)).to_vec(),
            "{sides:?}"
        );
        let note = d
            .sizes()
            .into_iter()
            .find(|s| s.name == "side1")
            .map(|s| s.note);
        assert_eq!(note.as_deref(), Some("Side 1 (corner 1 to 2)"));
        // A longer bottom keeps the step 150 long, so the upright leg widens to 100.
        d.set_sizes(&[("side1".into(), 250.0)]).expect("longer");
        let area = 250.0 * 50.0 + 100.0 * 100.0;
        assert!(
            (volume(&mut d) - area * 18.0).abs() < 1.0,
            "{}",
            volume(&mut d)
        );
    }

    /// A shape with sides at an angle is settled too: each side a named size, and where it sits
    /// and how it is turned held by the engine's own dimensions. A longer base makes the
    /// triangle lower, its other sides kept.
    #[test]
    fn a_triangles_sides_are_named_sizes() {
        let mut d = blank();
        let t = [(10.0, 10.0), (110.0, 10.0), (60.0, 90.0)];
        d.draw_shape_at(&t, &Plane::BENCH).expect("draws");
        d.make_solid(18.0).expect("pulls up");
        assert!((volume(&mut d) - 0.5 * 100.0 * 80.0 * 18.0).abs() < 1.0);
        let names: Vec<String> = d.sizes().into_iter().map(|s| s.name).collect();
        assert!(
            ["side1", "side2", "side3"]
                .iter()
                .all(|n| names.contains(&n.to_string())),
            "{names:?}"
        );
        d.set_sizes(&[("side1".into(), 120.0)])
            .expect("a longer base");
        // Sides 94.34 (sqrt 8900) over a 120 base: 72.80 (sqrt 5300) high.
        let area = 0.5 * 120.0 * 5300.0_f64.sqrt();
        assert!(
            (volume(&mut d) - area * 18.0).abs() < 1.0,
            "{}",
            volume(&mut d)
        );
        // A second shape's sides are its own.
        d.draw_shape_at(&[(200.0, 0.0), (300.0, 0.0), (250.0, 50.0)], &Plane::BENCH)
            .expect("a second");
        assert!(d
            .sizes()
            .iter()
            .any(|s| s.name == "shape2_side1" && s.note == "Side 1 of shape 2 (corner 1 to 2)"));
    }

    /// An outline drawn on the part's top, made solid, is added onto that part as one piece, or
    /// cut down into it as a pocket, exactly its size; each answer one undo step, the pocket's
    /// depth a named size of its own.
    #[test]
    fn an_outline_on_the_part_adds_onto_it_or_cuts_a_pocket() {
        let board_mm3 = 300.0 * 200.0 * 18.0;
        let block = 100.0 * 50.0 * 6.0;

        let mut d = board();
        let steps = d.session.undo.len();
        d.draw_outline_at((0.0, 0.0), 100.0, 50.0, &Plane::level(18.0))
            .expect("draws on the top");
        assert!(d.drawn_on_part());
        d.make_solid_as(6.0, Pull::AddOn).expect("adds on");
        assert_eq!(d.session.undo.len(), steps + 2, "one step each");
        assert!(
            (volume(&mut d) - (board_mm3 + block)).abs() < 1.0,
            "{}",
            volume(&mut d)
        );
        let top = d.top().expect("a part");
        assert!(
            (top.z - 24.0).abs() < 1e-6,
            "one piece, 24 mm high: {top:?}"
        );

        let mut d = board();
        d.draw_outline_at((0.0, 0.0), 100.0, 50.0, &Plane::level(18.0))
            .expect("draws on the top");
        d.make_solid_as(6.0, Pull::CutIn).expect("cuts a pocket");
        assert!(
            (volume(&mut d) - (board_mm3 - block)).abs() < 1.0,
            "{}",
            volume(&mut d)
        );
        assert!(d.sizes().iter().any(|s| s.name == "pocket"));
        d.set_sizes(&[("pocket".into(), 10.0)]).expect("deeper");
        assert!(
            (volume(&mut d) - (board_mm3 - 100.0 * 50.0 * 10.0)).abs() < 1.0,
            "{}",
            volume(&mut d)
        );
    }

    /// A side's plane is measured from the middle of that side, across it as a person facing it
    /// sees it and up; a ray from the view lands on it in those terms.
    #[test]
    fn a_ray_meets_a_side_in_its_own_terms() {
        let top = Top {
            body: "Block".into(),
            min: (-150.0, -100.0),
            max: (150.0, 100.0),
            z: 100.0,
            base: 0.0,
        };
        let front = top.plane(Side::Front);
        assert_eq!(front.normal(), [0.0, -1.0, 0.0], "out toward the viewer");
        assert_eq!(
            front.at((0.0, 0.0)),
            (0.0, -100.0, 50.0),
            "the middle of the front"
        );
        assert_eq!(top.side_size(Side::Front), (300.0, 100.0));
        assert_eq!(top.side_size(Side::Left), (200.0, 100.0));
        // From in front, looking straight back, 30 right of the middle and 10 up.
        let o = [30.0, -500.0, 60.0];
        assert_eq!(front.hit(o, [0.0, 1.0, 0.0]), Some((30.0, 10.0)));
        assert_eq!(front.hit(o, [0.0, -1.0, 0.0]), None, "behind the eye");
        assert_eq!(front.hit(o, [1.0, 0.0, 0.0]), None, "along the side");
        // Seen from behind, left to right runs toward -x.
        let back = top.plane(Side::Back);
        assert_eq!(
            back.hit([30.0, 500.0, 50.0], [0.0, -1.0, 0.0]),
            Some((-30.0, 0.0))
        );
        // Every side faces out, and the top is the level plane at its height.
        for side in [Side::Front, Side::Right, Side::Back, Side::Left] {
            let plane = top.plane(side);
            let (out, (x, y, _)) = (plane.normal(), plane.at((0.0, 0.0)));
            assert!(out[0] * x + out[1] * y > 0.0, "{side:?} faces out");
            assert!(!plane.is_level());
        }
        assert_eq!(top.plane(Side::Top), Plane::level(100.0));
        assert_eq!(
            Plane::level(18.0).hit([5.0, 6.0, 100.0], [0.0, 0.0, -1.0]),
            Some((5.0, 6.0))
        );
    }

    /// Drawing on a part's side (Fusion's sketch on a face): an outline on the front cuts in
    /// toward the back or adds on toward the viewer, its second size how tall it is; a circle on
    /// the right side cuts a round pocket.
    #[test]
    fn an_outline_on_a_side_cuts_into_it_or_adds_onto_it() {
        let block = || {
            let mut d = blank();
            d.draw_outline((0.0, 0.0), 300.0, 200.0).expect("draws");
            d.make_solid(100.0).expect("pulls up");
            d
        };
        let whole = 300.0 * 200.0 * 100.0;
        let near = |got: f64, want: f64| (got - want).abs() < 1.0;

        let mut d = block();
        let front = d.top().expect("a part").plane(Side::Front);
        d.draw_outline_at((0.0, 0.0), 100.0, 40.0, &front)
            .expect("draws on the front");
        assert!(d.drawn_on_part());
        let tall = d.sizes().into_iter().find(|s| s.name == "tall");
        assert_eq!(tall.map(|s| s.mm), Some(40.0), "how tall, up the side");
        d.make_solid_as(10.0, Pull::CutIn).expect("cuts in");
        let v = volume(&mut d);
        assert!(near(v, whole - 100.0 * 40.0 * 10.0), "{v}");

        let mut d = block();
        let front = d.top().expect("a part").plane(Side::Front);
        d.draw_outline_at((0.0, 0.0), 100.0, 40.0, &front)
            .expect("draws on the front");
        d.make_solid_as(10.0, Pull::AddOn).expect("adds on");
        let v = volume(&mut d);
        assert!(near(v, whole + 100.0 * 40.0 * 10.0), "{v}");
        let grown = d.top().expect("one piece");
        assert!(
            (grown.min.1 + 110.0).abs() < 1e-6,
            "10 mm out from the front: {grown:?}"
        );

        let mut d = block();
        let right = d.top().expect("a part").plane(Side::Right);
        d.draw_circle_at((0.0, 0.0), 40.0, &right).expect("draws");
        d.make_solid_as(10.0, Pull::CutIn).expect("cuts");
        let v = volume(&mut d);
        assert!(near(v, whole - std::f64::consts::PI * 400.0 * 10.0), "{v}");
    }

    /// A click on the part's top just inside its front edge picks that edge, as the kernel lists
    /// it; a click in the middle of the top, far from every edge, picks none; one off the part
    /// picks none. Rounding the one picked edge takes off its section along it, no more.
    #[test]
    fn a_click_near_an_edge_picks_it_and_only_it_is_rounded() {
        let board_mm3 = 300.0 * 200.0 * 18.0;
        let mut d = board();
        // Framed on the part, as a person picking its edges would have it: from the opening view,
        // which shows the bench and Sancho too, the board is a few dozen points across and every
        // point of it is near an edge.
        d.fit_view();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let top = d.top().expect("a part");
        // A point on the top 2 mm in from the front edge, at its middle.
        let near = d.on_screen(rect, (0.0, -98.0, 18.0)).expect("seen");
        let edge = d.edge_at(rect, near, &top.body).expect("an edge");
        assert!(
            edge.mid.0.abs() < 1e-6
                && (edge.mid.1 + 100.0).abs() < 1e-6
                && (edge.mid.2 - 18.0).abs() < 1e-6,
            "{edge:?}"
        );
        let middle = d.on_screen(rect, (0.0, 0.0, 18.0)).expect("seen");
        assert_eq!(
            d.edge_at(rect, middle, &top.body),
            None,
            "far from every edge"
        );
        assert_eq!(
            d.edge_at(rect, pos2(5.0, 5.0), &top.body),
            None,
            "off the part"
        );

        d.round_over(Edges::Picked, 5.0, &[edge])
            .expect("rounds the one edge");
        let taken = board_mm3 - volume(&mut d);
        let along = (1.0 - std::f64::consts::FRAC_PI_4) * 25.0 * 300.0;
        assert!((taken - along).abs() < 1.0, "{taken} vs {along}");
        assert!(
            d.round_over(Edges::Picked, 5.0, &[]).is_err(),
            "nothing picked, nothing rounded"
        );
    }

    /// Boxes that touch face to face: a shelf against the middle of a side is a dado, against its
    /// bottom edge a rabbet; parts apart or overlapping are refused.
    #[test]
    fn where_two_parts_touch_names_the_joint() {
        let b = |name: &str, lo: [f64; 3], hi: [f64; 3]| PartBox {
            name: name.into(),
            lo,
            hi,
        };
        let side = b("Side", [-9.0, -150.0, 0.0], [9.0, 150.0, 400.0]);
        let shelf = b("Shelf", [9.0, -150.0, 200.0], [409.0, 150.0, 218.0]);
        let c = contact(&shelf, &side).expect("touching");
        assert_eq!((c.axis, c.toward, c.kind), (0, -1.0, LetIn::Dado));
        assert_eq!(c.face, [9.0, 0.0, 209.0]);
        assert_eq!((c.lo, c.hi), ([9.0, -150.0, 200.0], [9.0, 150.0, 218.0]));
        assert!((c.thick - 18.0).abs() < 1e-9);
        let low = b("Shelf", [9.0, -150.0, 0.0], [409.0, 150.0, 18.0]);
        assert_eq!(contact(&low, &side).expect("touching").kind, LetIn::Rabbet);
        let apart = b("Shelf", [20.0, -150.0, 200.0], [420.0, 150.0, 218.0]);
        assert!(contact(&apart, &side)
            .unwrap_err()
            .contains("does not touch"));
        let into = b("Shelf", [0.0, -150.0, 200.0], [400.0, 150.0, 218.0]);
        assert!(contact(&into, &side).unwrap_err().contains("overlap"));
        let other_way = contact(&side, &shelf).unwrap_err();
        assert!(
            other_way.contains("let Shelf into Side instead"),
            "{other_way}"
        );
    }

    /// A shelf let into a side 6 mm: the side loses the groove (6 x 300 x 18 mm), the shelf grows
    /// by as much and is 6 mm longer on the cut list, one undo step "Dado" sized by "dado".
    #[test]
    fn a_shelf_let_into_a_side_is_a_dado_and_grows_by_its_depth() {
        let body_volume = |d: &mut Design, name: &str| -> f64 {
            let inspected = d
                .execute(
                    "document.inspect",
                    &serde_json::json!({"measure": true, "timeline": false}),
                )
                .expect("inspects");
            inspected["bodies"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|b| b["name"] == name)
                .and_then(|b| b["volume_mm3"].as_f64())
                .unwrap_or_else(|| panic!("{name}: {inspected}"))
        };
        let mut d = blank();
        d.draw_outline((0.0, 0.0), 18.0, 300.0)
            .expect("the side drawn");
        d.make_solid(400.0).expect("the side");
        d.draw_outline_at((209.0, 0.0), 400.0, 300.0, &Plane::level(200.0))
            .expect("the shelf drawn");
        d.make_solid_as(18.0, Pull::NewPart).expect("the shelf");
        let boxes = d.part_boxes();
        assert_eq!(boxes.len(), 2, "{boxes:?}");
        let (side, shelf) = (boxes[0].name.clone(), boxes[1].name.clone());
        assert_eq!(
            contact(&boxes[1], &boxes[0]).expect("touching").kind,
            LetIn::Dado
        );
        let through = d.let_in(&shelf, &side, 18.0).unwrap_err();
        assert!(through.contains("would go through"), "{through}");
        let whole = 18.0 * 300.0 * 400.0;
        d.let_in(&shelf, &side, 6.0).expect("let in");
        let groove = 6.0 * 300.0 * 18.0;
        let near = |a: f64, b: f64| (a - b).abs() < 1.0;
        let v = body_volume(&mut d, &side);
        assert!(near(v, whole - groove), "side {v}");
        let v = body_volume(&mut d, &shelf);
        assert!(near(v, 400.0 * 300.0 * 18.0 + groove), "shelf {v}");
        assert_eq!(d.undo_label(), Some("Dado"));
        assert!(d
            .sizes()
            .iter()
            .any(|s| s.name == "dado" && (s.mm - 6.0).abs() < 1e-9));
        let parts = d.parts();
        let long = parts.iter().find(|p| p.name == shelf).expect("the shelf");
        assert!((long.size[2] - 406.0).abs() < 1e-6, "{:?}", long.size);
    }

    /// Dowels between a shelf and a side: along the 300 mm the shelf meets the side, three, 125 mm
    /// apart and 25 mm in, centred on the shelf's thickness; each 8 mm dowel 30 mm long goes 12 mm
    /// into the 18 mm side (two thirds of it) and 18 mm into the shelf, and the parts lose exactly
    /// those holes. One undo step, "Dowels", sized by "dowel".
    #[test]
    fn dowels_are_drilled_into_both_parts_where_they_meet() {
        let body_volume = |d: &mut Design, name: &str| -> f64 {
            let inspected = d
                .execute(
                    "document.inspect",
                    &serde_json::json!({"measure": true, "timeline": false}),
                )
                .expect("inspects");
            inspected["bodies"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|b| b["name"] == name)
                .and_then(|b| b["volume_mm3"].as_f64())
                .unwrap_or_else(|| panic!("{name}: {inspected}"))
        };
        let mut d = blank();
        d.draw_outline((0.0, 0.0), 18.0, 300.0)
            .expect("the side drawn");
        d.make_solid(400.0).expect("the side");
        d.draw_outline_at((209.0, 0.0), 400.0, 300.0, &Plane::level(200.0))
            .expect("the shelf drawn");
        d.make_solid_as(18.0, Pull::NewPart).expect("the shelf");
        let boxes = d.part_boxes();
        let (side, shelf) = (boxes[0].name.clone(), boxes[1].name.clone());
        let c = contact(&boxes[1], &boxes[0]).expect("touching");
        let places = joint_places(&c);
        assert_eq!(
            places,
            [[9.0, -125.0, 209.0], [9.0, 0.0, 209.0], [9.0, 125.0, 209.0]]
        );
        assert_eq!(dowel_depths(&c, 30.0), (12.0, 18.0));
        let before = d.timeline().len();
        assert!(d.hardware().is_empty());
        d.dowels(&shelf, &side, 8.0, 30.0).expect("dowels");
        let hole = |deep: f64| 3.0 * std::f64::consts::PI * 16.0 * deep;
        let near = |a: f64, b: f64| (a - b).abs() < 1.0;
        let v = body_volume(&mut d, &side);
        assert!(near(v, 18.0 * 300.0 * 400.0 - hole(12.0)), "side {v}");
        let v = body_volume(&mut d, &shelf);
        assert!(near(v, 400.0 * 300.0 * 18.0 - hole(18.0)), "shelf {v}");
        assert_eq!(d.undo_label(), Some(DOWELS_LABEL));
        assert!(d
            .sizes()
            .iter()
            .any(|s| s.name == "dowel" && (s.mm - 8.0).abs() < 1e-9));
        // The design says what to buy, from its steps' names; rolled back, they are not built.
        assert_eq!(d.hardware(), [("Dowel (8 \u{d7} 30 mm)".to_string(), 3)]);
        let named: Vec<String> = d.timeline().iter().map(|s| s.name.clone()).collect();
        assert!(
            named.contains(&"Dowel (8 \u{d7} 30 mm) 3".to_string()),
            "{named:?}"
        );
        assert!(named.contains(&"Dowel hole 2".to_string()), "{named:?}");
        // On the timeline, each of the six holes says what it is, with the joint's icon.
        let holes = d.timeline()[before..]
            .iter()
            .filter(|s| s.what == "a hole for a dowel" && s.icon == "make.join")
            .count();
        assert_eq!(holes, 6, "{:?}", d.timeline());
        assert_eq!(
            joint_step("Pilot hole 3"),
            Some(("a pilot hole for a screw", "join.screw"))
        );
        assert_eq!(
            joint_step("Cam lock (15 mm) 2").map(|s| s.1),
            Some("join.cam")
        );
        assert_eq!(joint_step("Sketch 1"), None);
        let joints = d.joints();
        assert_eq!(joints.len(), 1, "the joint's instructions are kept");
        assert_eq!(
            joints[0].step, "Dowel (8 \u{d7} 30 mm)",
            "by its first step"
        );
        d.roll_to(Some(before)).expect("rolls back");
        assert!(d.hardware().is_empty(), "{:?}", d.hardware());
        assert!(d.joints().is_empty(), "rolled back: no instructions for it");
    }

    /// Doc 14 P3's exit: "a 60-part dresser meter updates in < 300 ms on the potato". What the
    /// person waits for after a change: SolidCraft rebuilds the design, measures the parts, and
    /// the cuts are laid out on the rack. Every one of the 60 parts comes from the rack and
    /// nothing is bought. The times are printed (`--nocapture`); on the reference PC (i5-6600,
    /// 2026-12-03) a change took 31 ms (18 to rebuild, 12.5 for the meter), held under 300 ms.
    /// The first meter after a design opens measures every part from cold (266 ms there, 359
    /// with a build running alongside): held under a second.
    #[test]
    fn a_sixty_part_dresser_meter_updates_in_under_300_ms() {
        use crate::stock_cut;
        use mk_units::system::System;
        let mut d = Design::from_script("Dresser", &stock_cut::dresser_script()).expect("builds");
        let rack = stock_cut::dresser_rack();
        let rules = stock_cut::Rules::for_system(System::Imperial);
        let started = Instant::now();
        let parts = d.parts();
        let measured = started.elapsed();
        let plan = stock_cut::plan(parts, &rack, &Default::default(), &rules);
        let meter = plan.meter(&rack);
        let took = started.elapsed();
        eprintln!("60-part dresser, first meter: {took:?} (measuring {measured:?}); {meter:?}");
        // A size changed, as "Change a size" does: the top made thicker.
        let changed = Instant::now();
        d.set_sizes(&[("top".to_string(), 22.0)]).expect("changes");
        let rebuilt = changed.elapsed();
        let updated = Instant::now();
        let parts = d.parts();
        let measured_again = updated.elapsed();
        let replanned = stock_cut::plan(parts, &rack, &Default::default(), &rules);
        let update = updated.elapsed();
        eprintln!(
            "after a change: rebuilt in {rebuilt:?}; meter {update:?} (measuring {measured_again:?})"
        );
        let top = replanned
            .parts
            .iter()
            .find(|p| p.name == "Top")
            .expect("top");
        assert!((top.size[0] - 22.0).abs() < 1e-6, "{:?}", top.size);
        assert_eq!(plan.parts.len(), 60);
        assert_eq!(stock_cut::dresser_parts().len(), 60);
        assert!(
            plan.from.iter().all(Option::is_some) && plan.buy.is_empty(),
            "{:?}",
            plan.buy
        );
        assert_eq!(meter.len(), 5, "every line of the rack is used: {meter:?}");
        assert!(
            (rebuilt + update).as_millis() < 300,
            "{rebuilt:?} + {update:?}"
        );
        assert!(took.as_millis() < 1000, "first meter {took:?}");
    }

    /// Three 4 mm screws 45 mm long through an 18 mm side into the end of a shelf: each a 4.5 mm
    /// hole right through the side, countersunk 8 mm across at 90 degrees (a cone 1.75 mm deep),
    /// and a 2.5 mm pilot 27 mm into the shelf. One undo step, "Screws", the pilots following the
    /// "screw" size. A screw no longer than the side is thick is refused.
    #[test]
    fn screws_go_through_one_part_into_the_end_of_the_other() {
        let body_volume = |d: &mut Design, name: &str| -> f64 {
            let inspected = d
                .execute(
                    "document.inspect",
                    &serde_json::json!({"measure": true, "timeline": false}),
                )
                .expect("inspects");
            inspected["bodies"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|b| b["name"] == name)
                .and_then(|b| b["volume_mm3"].as_f64())
                .unwrap_or_else(|| panic!("{name}: {inspected}"))
        };
        let mut d = blank();
        d.draw_outline((0.0, 0.0), 18.0, 300.0)
            .expect("the side drawn");
        d.make_solid(400.0).expect("the side");
        d.draw_outline_at((209.0, 0.0), 400.0, 300.0, &Plane::level(200.0))
            .expect("the shelf drawn");
        d.make_solid_as(18.0, Pull::NewPart).expect("the shelf");
        let boxes = d.part_boxes();
        let (side, shelf) = (boxes[0].name.clone(), boxes[1].name.clone());
        let four = WOOD_SCREWS[1];
        assert_eq!(four.name, "4 mm");
        let short = d.screws(&shelf, &side, &four, 18.0).unwrap_err();
        assert!(short.contains("would not reach"), "{short}");
        d.screws(&shelf, &side, &four, 45.0).expect("screws");
        let pi = std::f64::consts::PI;
        let (r, big, sink) = (2.25, 4.0, 1.75);
        let cone = pi / 3.0 * sink * (big * big + big * r + r * r);
        let through = 3.0 * (pi * r * r * (18.0 - sink) + cone);
        let pilots = 3.0 * pi * 1.25 * 1.25 * 27.0;
        let near = |a: f64, b: f64| (a - b).abs() < 1.0;
        let v = body_volume(&mut d, &side);
        assert!(near(v, 18.0 * 300.0 * 400.0 - through), "side {v}");
        let v = body_volume(&mut d, &shelf);
        assert!(near(v, 400.0 * 300.0 * 18.0 - pilots), "shelf {v}");
        assert_eq!(d.undo_label(), Some(SCREWS_LABEL));
        assert!(d
            .sizes()
            .iter()
            .any(|s| s.name == "screw" && (s.mm - 45.0).abs() < 1e-9));
        assert_eq!(
            wood_screws(mk_units::system::System::Imperial)[1].name,
            "#8"
        );
        assert_eq!(
            d.hardware(),
            [("Wood screw (4 \u{d7} 45 mm)".to_string(), 3)]
        );
    }

    /// Three pocket screws 32 mm long from under an 18 mm shelf into the side: each pocket opens
    /// on the shelf's underside 9 / tan 15° = 33.6 mm back from its end and comes out at the
    /// middle of the end; the screw goes 15 / cos 15° on into the side, 3 mm short of its far
    /// face. The side is not drilled. The shelf loses, for each, the 9.5 mm pocket to its floor
    /// (the wedge of it past the mouth below the underside is the wedge behind the mouth that the
    /// bit takes, 2/3 r³ cot 15° each, so they cancel) and the 3.5 mm pilot from the floor to the
    /// end. One undo step, "Pocket screws".
    #[test]
    fn pocket_screws_go_up_through_the_shelf_and_out_of_its_end() {
        let body_volume = |d: &mut Design, name: &str| -> f64 {
            let inspected = d
                .execute(
                    "document.inspect",
                    &serde_json::json!({"measure": true, "timeline": false}),
                )
                .expect("inspects");
            inspected["bodies"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|b| b["name"] == name)
                .and_then(|b| b["volume_mm3"].as_f64())
                .unwrap_or_else(|| panic!("{name}: {inspected}"))
        };
        let mut d = blank();
        d.draw_outline((0.0, 0.0), 18.0, 300.0)
            .expect("the side drawn");
        d.make_solid(400.0).expect("the side");
        d.draw_outline_at((209.0, 0.0), 400.0, 300.0, &Plane::level(200.0))
            .expect("the shelf drawn");
        d.make_solid_as(18.0, Pull::NewPart).expect("the shelf");
        let boxes = d.part_boxes();
        let (side, shelf) = (boxes[0].name.clone(), boxes[1].name.clone());
        let c = contact(&boxes[1], &boxes[0]).expect("touching");
        let p = pockets(&c, 32.0).expect("pockets");
        let (sin, cos) = POCKET_ANGLE_DEG.to_radians().sin_cos();
        assert_eq!(p.mouths.len(), 3);
        let m = p.mouths[1];
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(
            close(m[2], 200.0) && close(m[0], 9.0 + 9.0 * cos / sin) && close(m[1], 0.0),
            "{m:?}"
        );
        let out: Vec<f64> = (0..3).map(|k| m[k] + p.way[k] * p.reach).collect();
        assert!(close(out[0], 9.0) && close(out[2], 209.0), "{out:?}");
        assert!(close(p.into_outer, 15.0 / cos), "{}", p.into_outer);
        assert_eq!(
            pockets(&c, 63.0),
            Err(NoPocket::TooLong {
                length: 63.0,
                thick: 18.0
            })
        );
        d.pocket_screws(&shelf, &side, 32.0).expect("pocket screws");
        let v = body_volume(&mut d, &side);
        assert!((v - 18.0 * 300.0 * 400.0).abs() < 1.0, "side drilled: {v}");
        let pi = std::f64::consts::PI;
        let (r, pilot) = (POCKET_BORE / 2.0, POCKET_PILOT / 2.0);
        let each = pi * r * r * p.bore + pi * pilot * pilot * (p.reach - p.bore);
        let v = body_volume(&mut d, &shelf);
        let want = 400.0 * 300.0 * 18.0 - 3.0 * each;
        assert!((v - want).abs() < 1.0, "shelf {v}, worked out {want}");
        assert_eq!(d.undo_label(), Some(POCKETS_LABEL));
        assert_eq!(d.hardware(), [("Pocket screw (32 mm)".to_string(), 3)]);
    }

    /// Three cam locks between an 18 mm shelf and the side, each cam 34 mm from the shelf's end:
    /// a 15 mm housing 13.5 mm up into the shelf's underside, an 8 mm way for the bolt from the
    /// shelf's end to the cam's middle, and a 5 mm hole 11 mm into the side for the bolt. The
    /// side loses the bolt holes exactly; the shelf loses the housings and the ways less where
    /// each way runs into its housing (worked out across the way: its chord 2·√(4² − y²) times
    /// the housing's half-chord √(7.5² − y²)). Too near the end, past the far end, or in a part
    /// too thin for the cam, is refused. One undo step, "Cam locks".
    #[test]
    fn cam_locks_are_a_housing_a_bolts_way_and_a_bolts_hole() {
        let body_volume = |d: &mut Design, name: &str| -> f64 {
            let inspected = d
                .execute(
                    "document.inspect",
                    &serde_json::json!({"measure": true, "timeline": false}),
                )
                .expect("inspects");
            inspected["bodies"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|b| b["name"] == name)
                .and_then(|b| b["volume_mm3"].as_f64())
                .unwrap_or_else(|| panic!("{name}: {inspected}"))
        };
        let mut d = blank();
        d.draw_outline((0.0, 0.0), 18.0, 300.0)
            .expect("the side drawn");
        d.make_solid(400.0).expect("the side");
        d.draw_outline_at((209.0, 0.0), 400.0, 300.0, &Plane::level(200.0))
            .expect("the shelf drawn");
        d.make_solid_as(18.0, Pull::NewPart).expect("the shelf");
        let boxes = d.part_boxes();
        let (side, shelf) = (boxes[0].name.clone(), boxes[1].name.clone());
        let c = contact(&boxes[1], &boxes[0]).expect("touching");
        let k = cams(&c, &boxes[1], CAM_FROM_END).expect("cams");
        assert_eq!(k.housings[1], [43.0, 0.0, 200.0]);
        assert_eq!(k.housing_depth, 13.5);
        assert_eq!(
            cams(&c, &boxes[1], 5.0),
            Err(NoCam::TooNear { from_end: 5.0 })
        );
        assert_eq!(
            cams(&c, &boxes[1], 395.0),
            Err(NoCam::TooFar {
                from_end: 395.0,
                room: 400.0
            })
        );
        let mut thin = boxes[1].clone();
        thin.hi[2] = 212.0;
        let thin_c = contact(&thin, &boxes[0]).expect("touching");
        assert_eq!(
            cams(&thin_c, &thin, CAM_FROM_END),
            Err(NoCam::Thickness { thick: 12.0 })
        );
        d.cam_locks(&shelf, &side, CAM_FROM_END).expect("cam locks");
        let pi = std::f64::consts::PI;
        let v = body_volume(&mut d, &side);
        let bolts = 3.0 * pi * 2.5 * 2.5 * 11.0;
        assert!((v - (18.0 * 300.0 * 400.0 - bolts)).abs() < 1.0, "side {v}");
        // Where each way runs into its housing, by Simpson's rule across the way's width.
        let n = 20_000;
        let h = 8.0 / n as f64;
        let f = |y: f64| 2.0 * (16.0 - y * y).max(0.0).sqrt() * (56.25 - y * y).sqrt();
        let overlap = (0..=n)
            .map(|i| {
                let w = if i == 0 || i == n {
                    1.0
                } else if i % 2 == 1 {
                    4.0
                } else {
                    2.0
                };
                w * f(-4.0 + h * i as f64)
            })
            .sum::<f64>()
            * h
            / 3.0;
        let each = pi * 7.5 * 7.5 * 13.5 + pi * 16.0 * 34.0 - overlap;
        let v = body_volume(&mut d, &shelf);
        let want = 400.0 * 300.0 * 18.0 - 3.0 * each;
        assert!((v - want).abs() < 1.0, "shelf {v}, worked out {want}");
        assert_eq!(d.undo_label(), Some(CAMS_LABEL));
        assert_eq!(d.hardware(), [("Cam lock (15 mm)".to_string(), 3)]);
    }

    /// A click finds the part under it with the engine's exact pick, as a joint's panel takes
    /// it: the shelf's top, the side's face above the shelf, and nothing off the model.
    #[test]
    fn a_click_finds_the_part_under_it() {
        let mut d = blank();
        d.draw_outline((0.0, 0.0), 18.0, 300.0)
            .expect("the side drawn");
        d.make_solid(400.0).expect("the side");
        d.draw_outline_at((209.0, 0.0), 400.0, 300.0, &Plane::level(200.0))
            .expect("the shelf drawn");
        d.make_solid_as(18.0, Pull::NewPart).expect("the shelf");
        d.fit_view();
        let boxes = d.part_boxes();
        let (side, shelf) = (boxes[0].name.clone(), boxes[1].name.clone());
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let on_shelf = d.on_screen(rect, (300.0, 0.0, 218.0)).expect("seen");
        assert_eq!(d.body_at(rect, on_shelf), Some(shelf));
        let on_side = d.on_screen(rect, (9.0, 0.0, 320.0)).expect("seen");
        assert_eq!(d.body_at(rect, on_side), Some(side));
        assert_eq!(d.body_at(rect, pos2(5.0, 5.0)), None);
    }

    /// A joint's instructions in a maker's words, worked out by hand for the 400 x 300 x 18 mm
    /// shelf against the 18 mm side, 200 mm up: every distance from an edge a rule can be put to.
    #[test]
    fn a_joint_is_said_in_a_makers_words_with_its_measurements() {
        use mk_units::system::System;
        let side = PartBox {
            name: "Side".into(),
            lo: [-9.0, -150.0, 0.0],
            hi: [9.0, 150.0, 400.0],
        };
        let shelf = PartBox {
            name: "Shelf".into(),
            lo: [9.0, -150.0, 200.0],
            hi: [409.0, 150.0, 218.0],
        };
        let c = contact(&shelf, &side).expect("touching");
        let dado = joint_words(
            Made::LetIn { depth: 6.0 },
            &c,
            &shelf,
            &side,
            System::Metric,
        );
        assert_eq!(dado.title, "Dado in Side for Shelf");
        assert_eq!(
            dado.words,
            [
                "Cut a dado in Side for Shelf: 18 mm wide, 6 mm deep and 300 mm long.",
                "Its near edge is 200 mm from Side's bottom.",
                "It runs right across Side.",
                "Shelf is 6 mm longer to sit in it: 406 mm from end to end."
            ]
        );
        let made = Made::Dowels {
            diameter: 8.0,
            length: 30.0,
        };
        let dowels = joint_words(made, &c, &shelf, &side, System::Metric);
        assert_eq!(
            dowels.words,
            [
                "Mark 3 places on Shelf's end, centred on its 18 mm thickness, at 25 mm, 150 mm \
                 and 275 mm from its front.",
                "Drill each 8 mm across and 18 mm deep into Shelf's end.",
                "Drill Side's face 12 mm deep at the same places: 209 mm from its bottom, at \
                 25 mm, 150 mm and 275 mm from its front.",
                "Glue 3 dowels 8 \u{d7} 30 mm into Shelf, then bring the parts together."
            ]
        );
        let made = Made::Screws {
            screw: WOOD_SCREWS[5],
            length: 44.45,
        };
        let inches = joint_words(made, &c, &shelf, &side, System::Imperial);
        assert!(
            inches.words[1].starts_with("Drill each 11/64\" right through Side"),
            "{:?}",
            inches.words
        );
        let back = read_joints(&joints_json(&[dado.clone(), dowels.clone()]));
        assert_eq!(back, [dado, dowels], "kept in the project and read back");
        assert!(read_joints(b"not json").is_empty());
    }

    /// A bevel 2 mm back round the board's top takes off what a 45-degree chamfer does, exactly:
    /// the top layer 2 mm deep less the prismatoid left (its faces 300 x 200, 298 x 198 halfway
    /// up and 296 x 196 on top). It is one undo step, "Bevel", sized by "bevel"; one clicked edge
    /// takes off only that edge's triangle along it.
    #[test]
    fn a_bevel_takes_the_edges_off_at_45_degrees() {
        let board_mm3 = 300.0 * 200.0 * 18.0;
        let mut d = board();
        d.bevel(Edges::Top, 2.0, &[]).expect("bevels");
        let layer = 300.0 * 200.0 * 2.0;
        let left = 2.0 / 6.0 * (300.0 * 200.0 + 4.0 * 298.0 * 198.0 + 296.0 * 196.0);
        let taken = board_mm3 - volume(&mut d);
        assert!(
            (taken - (layer - left)).abs() < 1.0,
            "{taken} vs {}",
            layer - left
        );
        assert_eq!(d.undo_label(), Some(BEVEL_LABEL));
        assert!(d
            .sizes()
            .iter()
            .any(|s| s.name == "bevel" && (s.mm - 2.0).abs() < 1e-9));
        assert_eq!(d.timeline().last().map(|s| s.what), Some("bevelled"));

        let mut d = board();
        d.fit_view();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let body = d.top().expect("a part").body;
        let near = d.on_screen(rect, (0.0, -98.0, 18.0)).expect("seen");
        let edge = d.edge_at(rect, near, &body).expect("an edge");
        d.bevel(Edges::Picked, 2.0, &[edge])
            .expect("bevels one edge");
        let taken = board_mm3 - volume(&mut d);
        assert!((taken - 2.0 * 300.0).abs() < 1.0, "{taken}");
    }

    /// The timeline rolled back (Fusion's history marker): the board with a hole rolled back to
    /// before the hole is the board alone, the hole's step rolled back; a round-over added then
    /// goes in at the marker, before the hole, which stays rolled back; "Play to the end" drills
    /// the hole again, through the rounded board. Each move is one undo step in maker words.
    #[test]
    fn the_timeline_rolls_back_and_plays_to_the_end() {
        let board_mm3 = 300.0 * 200.0 * 18.0;
        let hole_mm3 = std::f64::consts::PI * 25.0 * 18.0;
        // The engine's exact volumes, to a cubic millimetre.
        let near = |a: f64, b: f64| (a - b).abs() < 1.0;
        let mut d = board();
        d.drill((0.0, 0.0, 18.0), 10.0, None).expect("drills");
        let n = d.timeline().len();
        assert_eq!(d.rolled_back_to(), None);
        assert!(near(volume(&mut d), board_mm3 - hole_mm3));

        d.roll_to(Some(n - 1)).expect("rolls back");
        assert_eq!(d.rolled_back_to(), Some(n - 1));
        assert_eq!(d.undo_label(), Some("Roll back"));
        let steps = d.timeline();
        assert!(steps[..n - 1].iter().all(|s| !s.off && !s.later));
        assert!(steps[n - 1].later && steps[n - 1].off, "{:?}", steps[n - 1]);
        assert!(near(volume(&mut d), board_mm3), "the hole is not drilled");

        d.round_over(Edges::Top, 3.0, &[]).expect("rounds");
        let steps = d.timeline();
        assert_eq!(steps.len(), n + 1);
        assert_eq!(steps[n - 1].what, "rounded over", "in at the marker");
        assert!(steps[n].later, "the hole is still rolled back");
        assert_eq!(d.rolled_back_to(), Some(n));
        let rounded = volume(&mut d);
        assert!(rounded < board_mm3);

        d.roll_to(None).expect("plays to the end");
        assert_eq!(d.rolled_back_to(), None);
        assert_eq!(d.undo_label(), Some("Play to the end"));
        assert!(near(volume(&mut d), rounded - hole_mm3));
        d.roll_to(None).expect("already at the end");
        assert_eq!(d.undo_label(), Some("Play to the end"), "no second step");

        d.undo().expect("undo");
        assert_eq!(d.rolled_back_to(), Some(n), "undo rolls it back again");
        d.roll_to(Some(n - 1)).expect("rolls back");
        d.roll_to(Some(n)).expect("rolls forward");
        assert_eq!(d.undo_label(), Some("Roll forward"));
    }

    /// A right-click finds what it is on (S6.3): near the board's front edge, that edge, 300 mm
    /// and straight; near its front right corner, that corner, where three edges meet; in the
    /// middle of the top, the face; off the board, empty space. The three edges at the corner
    /// round over together.
    #[test]
    fn a_right_click_is_on_a_corner_an_edge_a_face_or_nothing() {
        let board_mm3 = 300.0 * 200.0 * 18.0;
        let mut d = board();
        d.fit_view();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let near = d.on_screen(rect, (0.0, -98.0, 18.0)).expect("seen");
        let Under::Edge(edge) = d.under(rect, near) else {
            panic!("not an edge: {:?}", d.under(rect, near));
        };
        assert!((edge.mid.1 + 100.0).abs() < 1e-6, "{edge:?}");
        assert!(edge.is_straight());
        assert!((edge.length() - 300.0).abs() < 1e-6, "{}", edge.length());

        let corner = d.on_screen(rect, (149.0, -99.0, 18.0)).expect("seen");
        assert_eq!(
            d.under(rect, corner),
            Under::Corner {
                at: (150.0, -100.0, 18.0),
                edges: 3
            }
        );
        let middle = d.on_screen(rect, (0.0, 0.0, 18.0)).expect("seen");
        assert_eq!(d.under(rect, middle), Under::Face);
        assert_eq!(d.under(rect, pos2(5.0, 5.0)), Under::Space);

        let body = d.top().expect("a part").body;
        let meeting = d.edges_meeting(&body, (150.0, -100.0, 18.0));
        assert_eq!(meeting.len(), 3);
        d.round_over(Edges::Picked, 3.0, &meeting)
            .expect("rounds the corner's three edges");
        let taken = board_mm3 - volume(&mut d);
        // At least the three edges' sections along them, less what two of them share.
        let along = (1.0 - std::f64::consts::FRAC_PI_4) * 9.0 * (300.0 + 200.0 + 18.0);
        assert!(
            taken > along * 0.9 && taken < along * 1.1,
            "{taken} vs {along}"
        );
    }

    #[test]
    fn an_outline_drawn_away_from_the_origin_stays_there() {
        let mut d = blank();
        d.draw_outline((200.0, -50.0), 100.0, 60.0).expect("draws");
        d.make_solid(10.0).expect("pulls up");
        let (min, max) = design_box(&d.session).expect("a body");
        assert!(
            (min.x - 150.0).abs() < 1e-6 && (max.x - 250.0).abs() < 1e-6,
            "{min:?} {max:?}"
        );
        assert!(
            (min.y + 80.0).abs() < 1e-6 && (max.y + 20.0).abs() < 1e-6,
            "{min:?} {max:?}"
        );
    }

    #[test]
    fn a_second_outline_gets_its_own_names() {
        let mut d = blank();
        d.draw_outline((0.0, 0.0), 100.0, 50.0).expect("draws");
        d.draw_outline((200.0, 0.0), 40.0, 30.0)
            .expect("draws again");
        let names: Vec<String> = d.sizes().into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["width", "depth", "width2", "depth2"]);
        assert_eq!(free_name(&["a".into(), "a2".into()], "a"), "a3");
        assert_eq!(free_name(&[], "a"), "a");
    }

    #[test]
    fn a_failing_group_leaves_the_design_and_its_history_as_they_were() {
        let mut d = blank();
        d.draw_outline((0.0, 0.0), 120.0, 80.0).expect("draws");
        let (undo, features) = (d.session.undo.len(), d.session.doc.features.len());
        let refused = d.run_group(
            "Broken",
            &[
                ("sketch.create", serde_json::json!({"plane": "XY"})),
                ("no.such.command", serde_json::json!({})),
            ],
        );
        assert!(refused.unwrap_err().starts_with("no.such.command: "));
        assert_eq!(d.session.undo.len(), undo);
        assert_eq!(d.session.doc.features.len(), features);
        assert_eq!(d.undo_label(), Some(crate::journey::OUTLINE_VERB));
    }

    #[test]
    fn every_example_in_the_project_menu_builds() {
        let all = examples();
        assert_eq!(all.len(), 6, "SolidCraft's six samples: {all:?}");
        for (i, (name, _)) in all.iter().enumerate() {
            let d = Design::example(i).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(d.name, *name);
            assert!(d.about.is_some(), "{name} says what it is");
        }
    }

    #[test]
    fn a_design_saved_and_opened_again_builds_the_same_part() {
        let d = Design::sample().expect("the sample builds");
        let bytes = d.design_bytes().expect("SolidCraft writes the design");
        assert!(solidcraft_io::is_design_container(&bytes));
        let again = Design::from_design_bytes("Plate", &bytes).expect("and reads it back");
        assert_eq!(again.name, "Plate");
        let (a, b) = (
            design_box(&d.session).expect("the sample has a part"),
            design_box(&again.session).expect("so does the reopened design"),
        );
        assert!(
            distance(a.0, b.0) < 1e-6 && distance(a.1, b.1) < 1e-6,
            "{a:?} vs {b:?}"
        );
        assert_eq!(
            d.session.doc.features.len(),
            again.session.doc.features.len(),
            "every step of the timeline comes back"
        );
    }

    #[test]
    fn junk_is_not_a_design() {
        assert!(Design::from_design_bytes("x", b"not a design").is_err());
    }
}
