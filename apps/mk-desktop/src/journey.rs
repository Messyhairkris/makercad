//! The project's eight stages and its one next action (doc 19: S2.2, S4, S5 and S10).
//!
//! Steps are **derived, not scripted** (S5.3): a rule over the project's facts, first match wins,
//! so the step strip cannot drift from the design. A step names a real command when one exists;
//! when the command is not built yet the step says so plainly instead of pretending (S10.5: a
//! step that runs no real command is a tutorial, and tutorials get skipped).

use crate::commands::Act;
use crate::environments::Env;
use crate::tools::Tool;

/// A stage of a project, always in this order and always spelled the same way (S2.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    Intent,
    Space,
    Sketch,
    Model,
    Material,
    Plan,
    Build,
    Log,
}

impl Stage {
    /// The eight, in order. A stage with nothing in it is still shown, greyed (S2.2).
    pub const ALL: [Stage; 8] = [
        Stage::Intent,
        Stage::Space,
        Stage::Sketch,
        Stage::Model,
        Stage::Material,
        Stage::Plan,
        Stage::Build,
        Stage::Log,
    ];

    /// What a person sees: the maker's words (S10.8).
    pub fn shown(self) -> &'static str {
        match self {
            Stage::Intent => "What it is for",
            Stage::Space => "Where it goes",
            Stage::Sketch => "Draw it",
            Stage::Model => "Make it solid",
            Stage::Material => "What it's made of",
            Stage::Plan => "How to cut it",
            Stage::Build => "How it goes together",
            Stage::Log => "What happened",
        }
    }

    /// The program's word, on hover and in search (S10.8).
    pub fn word(self) -> &'static str {
        match self {
            Stage::Intent => "Intent",
            Stage::Space => "Space",
            Stage::Sketch => "Sketch",
            Stage::Model => "Model",
            Stage::Material => "Material",
            Stage::Plan => "Stock & Cut",
            Stage::Build => "Build",
            Stage::Log => "Log",
        }
    }

    /// The key a skip is logged under ("material").
    pub fn key(self) -> &'static str {
        match self {
            Stage::Intent => "intent",
            Stage::Space => "space",
            Stage::Sketch => "sketch",
            Stage::Model => "model",
            Stage::Material => "material",
            Stage::Plan => "plan",
            Stage::Build => "build",
            Stage::Log => "log",
        }
    }

    /// The stage a key names.
    pub fn from_key(key: &str) -> Option<Stage> {
        Stage::ALL.into_iter().find(|s| s.key() == key)
    }

    /// Whether its step can be skipped (S5.4): what it is for, what it's made of, the cuts, the
    /// build and the log. Not where it goes (it is worked out, never asked), nor drawing it or
    /// making it solid: those make the thing.
    pub fn skippable(self) -> bool {
        matches!(
            self,
            Stage::Intent | Stage::Material | Stage::Plan | Stage::Build | Stage::Log
        )
    }

    /// Where the stage's work happens today, if anywhere: the rail's click goes there.
    pub fn place(self) -> Option<Env> {
        match self {
            Stage::Intent => None,
            Stage::Space => Some(Env::Space),
            // What it's made of is chosen over the canvas; the cuts are laid out in Stock & Cut.
            Stage::Sketch | Stage::Model | Stage::Material => Some(Env::Design),
            Stage::Plan => Some(Env::Stock),
            Stage::Build => Some(Env::Build),
            Stage::Log => Some(Env::Share),
        }
    }
}

/// A set of stages: the ones skipped (S5.4), or the ones whose cost has been told (S10.11).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stages(u8);

impl Stages {
    fn bit(stage: Stage) -> u8 {
        1 << Stage::ALL.iter().position(|s| *s == stage).unwrap_or(0)
    }

    /// Whether `stage` is in the set.
    pub fn has(self, stage: Stage) -> bool {
        self.0 & Self::bit(stage) != 0
    }

    /// The set with `stage` in it.
    pub fn with(self, stage: Stage) -> Self {
        Self(self.0 | Self::bit(stage))
    }

    /// The set without `stage`.
    pub fn without(self, stage: Stage) -> Self {
        Self(self.0 & !Self::bit(stage))
    }
}

/// What the project knows, read from the project file and the design. Each is a plain fact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The project says what it is for (the Quest's goal, or an example's one line).
    pub intent: bool,
    /// The design has an outline: a finished sketch to make solid.
    pub outline: bool,
    /// The design has a body: something to stand on the stage.
    pub body: bool,
    /// Every part has its material (Stock & Cut, P3).
    pub material: bool,
    /// The parts are laid out on boards (Stock & Cut, P3).
    pub plan: bool,
    /// The build's steps are done (Build, P4).
    pub built: bool,
    /// The log is written up (Share, P5).
    pub logged: bool,
    /// The stages the person skipped (S5.4): the journey goes on past them, and never asks again.
    pub skipped: Stages,
}

/// Where a stage stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Done: the facts say so.
    Done,
    /// Skipped (S5.4): passed by, never shown as incomplete; it can still be done.
    Skipped,
    /// The stage of the one next action.
    Now,
    /// Not yet. Still shown, greyed.
    Later,
}

/// The one next action (S5.1, S5.2): a verb phrase, the object, one line of why, and the
/// command that does it.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The stage it belongs to.
    pub stage: Stage,
    /// The verb phrase, at most 12 words ("Draw the outline").
    pub verb: &'static str,
    /// The object: a thing in this project ("of the plate").
    pub object: String,
    /// One line of why.
    pub why: &'static str,
    /// The command that does it, when it exists.
    pub act: Option<Act>,
    /// When the command does not exist yet: which part of the roadmap brings it.
    pub comes_in: Option<&'static str>,
}

/// The step that runs the outline tool, in the tool's own words.
pub const OUTLINE_VERB: &str = "Draw the outline";
/// The step that runs the make-it-solid tool.
pub const SOLID_VERB: &str = "Make it solid";

/// Whether a stage is done, from the facts alone. Space is inferred, never asked (S10.6): a
/// design's size puts it on the bench or the floor, so it is settled as soon as there is an
/// outline to measure.
pub fn done(stage: Stage, f: &Facts) -> bool {
    match stage {
        Stage::Intent => f.intent,
        Stage::Space | Stage::Sketch => f.outline || f.body,
        Stage::Model => f.body,
        Stage::Material => f.material,
        Stage::Plan => f.plan,
        Stage::Build => f.built,
        Stage::Log => f.logged,
    }
}

/// The next action for a project called `name` with these facts, or `None` when every stage is
/// done. Rules in order; the first that matches wins (S5.3).
pub fn next_step(name: &str, f: &Facts) -> Option<Step> {
    let of = |what: &str| {
        if name.trim().is_empty() {
            format!("of {what}")
        } else {
            format!("of {}", name.trim())
        }
    };
    let step = |stage, verb, object, why, act, comes_in| Step {
        stage,
        verb,
        object,
        why,
        act,
        comes_in,
    };
    let open = |stage: Stage, is_done: bool| !is_done && !f.skipped.has(stage);
    if open(Stage::Intent, f.intent) {
        return Some(step(
            Stage::Intent,
            "Say what it is for",
            of("this project"),
            "so every later step, and Sancho, know what you are aiming at.",
            Some(Act::OpenTool(Tool::Intent)),
            None,
        ));
    }
    // The first two steps *are* the tools (S10.5): the button opens the real one.
    if !f.body && !f.outline {
        return Some(step(
            Stage::Sketch,
            OUTLINE_VERB,
            of("the part"),
            "so there is a shape to make solid.",
            Some(Act::OpenTool(Tool::Outline)),
            None,
        ));
    }
    if !f.body {
        return Some(step(
            Stage::Model,
            SOLID_VERB,
            of("the part"),
            "so the outline becomes a part you can measure, cut and build.",
            Some(Act::OpenTool(Tool::Solid)),
            None,
        ));
    }
    if open(Stage::Material, f.material) {
        return Some(step(
            Stage::Material,
            "Choose what it's made of",
            String::from("for each part"),
            "so the cut list, the cost and the strength checks know the boards.",
            Some(Act::OpenTool(Tool::Material)),
            None,
        ));
    }
    if open(Stage::Plan, f.plan) {
        return Some(step(
            Stage::Plan,
            "Lay out the cuts",
            String::from("on your boards"),
            "so you know what to buy and how little is left over.",
            Some(Act::Tab(Env::Stock)),
            None,
        ));
    }
    if open(Stage::Build, f.built) {
        return Some(step(
            Stage::Build,
            "Follow the build steps",
            of("the project"),
            "so each part goes on in an order that works.",
            None,
            Some("P4"),
        ));
    }
    if open(Stage::Log, f.logged) {
        return Some(step(
            Stage::Log,
            "Write down what happened",
            of("the project"),
            "so the next one starts from what you learned.",
            None,
            Some("P5"),
        ));
    }
    None
}

/// Where the project keeps its steps' log (S5.4): one JSON line per stage skipped, per skip
/// taken back by Undo, and per skip whose cost has been told (S10.11), so none is asked or said
/// again. The log is only ever added to: an undone skip is a line of its own.
pub const STEPS_ENTRY: &str = "log/steps.jsonl";

/// A stage skipped, in the steps' log.
pub const SKIPPED: &str = "skipped";
/// A skip taken back (Undo), in the steps' log.
pub const UNSKIPPED: &str = "unskipped";
/// A skip whose cost was said, in the steps' log.
pub const TOLD: &str = "told";

/// One line of the steps' log: `{"at":"2026-12-01","skipped":"material"}`.
pub fn step_line(what: &str, stage: Stage, day: &str) -> String {
    serde_json::json!({ "at": day, (what): stage.key() }).to_string() + "\n"
}

/// The stages the log says are skipped (a skip, unless a later line took it back), and the ones
/// whose cost was told. Lines it cannot read are passed over.
pub fn read_steps(log: &[u8]) -> (Stages, Stages) {
    let mut skipped = Stages::default();
    let mut told = Stages::default();
    for line in String::from_utf8_lossy(log).lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let stage = |k: &str| v[k].as_str().and_then(Stage::from_key);
        if let Some(st) = stage(SKIPPED) {
            skipped = skipped.with(st);
        }
        if let Some(st) = stage(UNSKIPPED) {
            skipped = skipped.without(st);
        }
        if let Some(st) = stage(TOLD) {
            told = told.with(st);
        }
    }
    (skipped, told)
}

/// What an earlier skip costs at the step of `stage`, in terms of the work (S10.11), said once:
/// what it's made of, skipped, when the cuts come to be laid out.
pub fn skip_cost(stage: Stage, f: &Facts) -> Option<&'static str> {
    match stage {
        Stage::Plan if f.skipped.has(Stage::Material) && !f.material => Some(
            "You haven't said what it's made of, so the cuts take any board or sheet that fits \
             and its weight is not known.",
        ),
        _ => None,
    }
}

/// Every stage with where it stands: done by the facts, the next action's stage is Now, the
/// rest Later.
pub fn states(name: &str, f: &Facts) -> [(Stage, State); 8] {
    let now = next_step(name, f).map(|s| s.stage);
    Stage::ALL.map(|stage| {
        let state = if Some(stage) == now {
            State::Now
        } else if done(stage, f) {
            State::Done
        } else if f.skipped.has(stage) {
            State::Skipped
        } else {
            State::Later
        };
        (stage, state)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(intent: bool, body: bool, material: bool) -> Facts {
        Facts {
            intent,
            body,
            material,
            ..Facts::default()
        }
    }

    #[test]
    fn the_stages_are_eight_in_the_fixed_order_with_the_makers_words() {
        let shown: Vec<&str> = Stage::ALL.iter().map(|s| s.shown()).collect();
        assert_eq!(
            shown,
            [
                "What it is for",
                "Where it goes",
                "Draw it",
                "Make it solid",
                "What it's made of",
                "How to cut it",
                "How it goes together",
                "What happened"
            ]
        );
        assert_eq!(Stage::Plan.word(), "Stock & Cut");
        assert_eq!(Stage::Intent.word(), "Intent");
    }

    /// The worked examples: facts in, the one next action out.
    #[test]
    fn the_next_step_is_the_first_rule_that_matches() {
        let outlined = |material| Facts {
            intent: true,
            outline: true,
            material,
            ..Facts::default()
        };
        let rows: [(Facts, Option<Stage>, &str); 9] = [
            (outlined(false), Some(Stage::Model), "Make it solid"),
            (outlined(true), Some(Stage::Model), "Make it solid"),
            (
                facts(false, false, false),
                Some(Stage::Intent),
                "Say what it is for",
            ),
            (
                facts(false, true, true),
                Some(Stage::Intent),
                "Say what it is for",
            ),
            (
                facts(true, false, false),
                Some(Stage::Sketch),
                "Draw the outline",
            ),
            (
                facts(true, false, true),
                Some(Stage::Sketch),
                "Draw the outline",
            ),
            (
                facts(true, true, false),
                Some(Stage::Material),
                "Choose what it's made of",
            ),
            (
                facts(true, true, true),
                Some(Stage::Plan),
                "Lay out the cuts",
            ),
            (
                Facts {
                    intent: true,
                    outline: true,
                    body: true,
                    material: true,
                    plan: true,
                    built: true,
                    logged: true,
                    skipped: Stages::default(),
                },
                None,
                "",
            ),
        ];
        for (f, stage, verb) in rows {
            let step = next_step("Shelf", &f);
            assert_eq!(step.as_ref().map(|s| s.stage), stage, "{f:?}");
            if let Some(s) = step {
                assert_eq!(s.verb, verb);
                assert!(s.verb.split_whitespace().count() <= 12, "S5.2");
                assert!(s.why.starts_with("so "), "one line of why");
            }
        }
    }

    #[test]
    fn the_object_names_the_project_not_the_selection() {
        let s = next_step("  Spice rack ", &facts(true, false, false)).unwrap();
        assert_eq!(s.object, "of Spice rack");
        let s = next_step("", &facts(true, false, false)).unwrap();
        assert_eq!(s.object, "of the part");
    }

    /// A skipped step is passed by and never asked again (S5.4); the rail shows it skipped, not
    /// incomplete; drawing and making it solid cannot be skipped.
    #[test]
    fn a_skipped_step_is_passed_by_and_never_shown_as_incomplete() {
        let f = Facts {
            skipped: Stages::default().with(Stage::Material),
            ..facts(true, true, false)
        };
        let s = next_step("x", &f).unwrap();
        assert_eq!(s.stage, Stage::Plan, "past what it's made of");
        let st = states("x", &f);
        assert_eq!(st[4], (Stage::Material, State::Skipped));
        assert_eq!(st[5], (Stage::Plan, State::Now));
        // Done after all, it is done, not skipped.
        let done = Facts {
            material: true,
            ..f
        };
        assert_eq!(states("x", &done)[4], (Stage::Material, State::Done));
        assert!(Stage::Material.skippable() && Stage::Plan.skippable());
        assert!(!Stage::Sketch.skippable() && !Stage::Model.skippable());
        assert!(!Stage::Space.skippable());
        for stage in Stage::ALL {
            assert_eq!(Stage::from_key(stage.key()), Some(stage));
        }
    }

    #[test]
    fn the_steps_log_is_lines_of_what_was_skipped_and_told() {
        let mut log = step_line("skipped", Stage::Material, "2026-12-01").into_bytes();
        log.extend(b"not json\n");
        log.extend(step_line("told", Stage::Plan, "2026-12-02").into_bytes());
        let (skipped, told) = read_steps(&log);
        assert!(skipped.has(Stage::Material) && !skipped.has(Stage::Plan));
        assert!(told.has(Stage::Plan) && !told.has(Stage::Material));
        assert_eq!(read_steps(b""), (Stages::default(), Stages::default()));
        assert!(step_line("skipped", Stage::Log, "d").ends_with("\"skipped\":\"log\"}\n"));
    }

    /// Undo takes a skip back with a line of its own; the log is only ever added to.
    #[test]
    fn an_unskipped_line_takes_a_skip_back_until_it_is_skipped_again() {
        let mut log = step_line(SKIPPED, Stage::Material, "d").into_bytes();
        log.extend(step_line(SKIPPED, Stage::Log, "d").into_bytes());
        log.extend(step_line(UNSKIPPED, Stage::Material, "d").into_bytes());
        let (skipped, _) = read_steps(&log);
        assert!(!skipped.has(Stage::Material) && skipped.has(Stage::Log));
        log.extend(step_line(SKIPPED, Stage::Material, "d").into_bytes());
        assert!(read_steps(&log).0.has(Stage::Material));
        let all = Stages::default().with(Stage::Plan).with(Stage::Build);
        assert_eq!(
            all.without(Stage::Plan),
            Stages::default().with(Stage::Build)
        );
        assert_eq!(all.without(Stage::Log), all);
    }

    /// The cost of a skip is said in terms of the work, at the step it matters to (S10.11).
    #[test]
    fn a_skip_says_what_it_costs_where_it_matters() {
        let f = Facts {
            skipped: Stages::default().with(Stage::Material),
            ..facts(true, true, false)
        };
        assert!(skip_cost(Stage::Plan, &f).is_some_and(|w| w.contains("any board")));
        assert_eq!(skip_cost(Stage::Build, &f), None);
        let not_skipped = facts(true, true, false);
        assert_eq!(skip_cost(Stage::Plan, &not_skipped), None);
    }

    #[test]
    fn a_step_without_its_command_says_when_it_comes() {
        let f = Facts {
            plan: true,
            ..facts(true, true, true)
        };
        let s = next_step("x", &f).unwrap();
        assert_eq!(s.stage, Stage::Build);
        assert!(s.act.is_none() && s.comes_in.is_some(), "{f:?}");
    }

    /// Laying out the cuts opens Stock & Cut (doc 08, doc 20 step 3).
    #[test]
    fn laying_out_the_cuts_opens_stock_and_cut() {
        let s = next_step("x", &facts(true, true, true)).unwrap();
        assert_eq!(s.stage, Stage::Plan);
        assert_eq!(s.act, Some(Act::Tab(Env::Stock)));
        assert!(s.comes_in.is_none());
    }

    /// What it's made of is asked over the canvas too (doc 20): its step opens its panel.
    #[test]
    fn choosing_the_material_opens_its_panel() {
        let s = next_step("x", &facts(true, true, false)).unwrap();
        assert_eq!(s.stage, Stage::Material);
        assert_eq!(s.act, Some(Act::OpenTool(Tool::Material)));
        assert!(s.comes_in.is_none());
    }

    /// The first question is asked over the canvas (S10.1): its step opens its panel.
    #[test]
    fn saying_what_it_is_for_opens_its_panel() {
        let s = next_step("x", &facts(false, false, false)).unwrap();
        assert_eq!(s.act, Some(Act::OpenTool(Tool::Intent)));
        assert!(s.comes_in.is_none());
    }

    /// The journey runs the tools (S10.5): the first two steps open them, and say no "comes in".
    #[test]
    fn the_outline_and_solid_steps_open_their_tools() {
        let s = next_step("x", &facts(true, false, false)).unwrap();
        assert_eq!(s.act, Some(Act::OpenTool(Tool::Outline)));
        assert!(s.comes_in.is_none());
        let outlined = Facts {
            intent: true,
            outline: true,
            ..Facts::default()
        };
        let s = next_step("x", &outlined).unwrap();
        assert_eq!(s.act, Some(Act::OpenTool(Tool::Solid)));
        assert_eq!(s.verb, SOLID_VERB);
        let st = states("x", &outlined);
        assert_eq!(
            st[1],
            (Stage::Space, State::Done),
            "the outline puts it on the bench"
        );
        assert_eq!(st[2], (Stage::Sketch, State::Done));
        assert_eq!(st[3], (Stage::Model, State::Now));
    }

    #[test]
    fn exactly_one_stage_is_now_and_space_follows_the_body() {
        let st = states("x", &facts(true, true, false));
        let now: Vec<Stage> = st
            .iter()
            .filter(|(_, s)| *s == State::Now)
            .map(|(st, _)| *st)
            .collect();
        assert_eq!(now, [Stage::Material]);
        assert_eq!(st[1], (Stage::Space, State::Done));
        assert_eq!(st[3], (Stage::Model, State::Done));
        assert_eq!(st[7], (Stage::Log, State::Later));

        let st = states("x", &facts(true, false, false));
        assert_eq!(st[0], (Stage::Intent, State::Done));
        assert_eq!(st[1], (Stage::Space, State::Later), "nothing to stand yet");
        assert_eq!(st[2], (Stage::Sketch, State::Now));
    }

    #[test]
    fn a_finished_project_has_no_now() {
        let all = Facts {
            intent: true,
            outline: true,
            body: true,
            material: true,
            plan: true,
            built: true,
            logged: true,
            skipped: Stages::default(),
        };
        assert!(states("x", &all).iter().all(|(_, s)| *s == State::Done));
    }

    #[test]
    fn every_stage_but_intent_has_a_place() {
        for s in Stage::ALL {
            assert_eq!(s.place().is_none(), s == Stage::Intent);
        }
    }
}
