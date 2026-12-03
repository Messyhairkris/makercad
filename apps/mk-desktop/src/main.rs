//! `makercad`: starts the desktop app.
//!
//! ```text
//! makercad [--backend dx12|vulkan|gl] [--retest] [--demo] [--sample [--fit] [--spin SECONDS]
//!          [--tab design|stock|plan|build|space|share]] [--quest STEP]
//!          [--findings dresser|sound] [--workshop STEP] [--finish] [--when] [--typed] [--search TEXT]
//!          [--direct] [--blank [--journey 0|1|2 [--high MM]] [--shelf [--joint dowels|screws|pockets|cams]] [--menu sketch|create|modify|join|choose] [--tool outline|circle|solid|sizes|hole|round|bevel|dado [--on top|front|right|back|left]] [--fit]]
//!          [--frame [--copies N] [--saw NAME] [--cutting]] [--inches] [--marking edge|corner|face|space] [--roll N]
//!          [--msaa 1|2|4] [--windowed] [--screenshot PATH]
//!          [--look daydream|pastel|night-workshop] [--size WxH]
//! ```
//!
//! `--backend` picks the graphics backend for this start only; `--retest` forgets the backend
//! that worked last time (see `graphics.rs`); `--demo` shows the design canvas's sample
//! projects; `--sample` opens SolidCraft's sample plate in the Design workspace (`--fit`: framed
//! on the plate alone, not the plate and Sancho; `--spin`: turn the view for SECONDS, print the
//! frame times and close; `--tab`: start on that environment's tab); `--quest N` opens "Start
//! something new" at step N (1 to 9) with a sample dresser's answers filled in before it, for
//! screenshots and reviews; `--findings dresser` opens the Design workspace with Sancho's Findings
//! panel showing the golden dresser's five seeded faults (`sound`: the same chest without them);
//! `--workshop N` opens "My workshop" (the walkthrough for the global tools and materials) at step
//! N (1 to 3); `--finish` opens a sample project's end-of-project offer of leftover materials and
//! tools; `--when` (with `--workshop` or `--quest`) also opens the "when can you use it?" form on a
//! tool; `--typed` (with `--quest`) types a size in feet and inches on the sizes step, to show it
//! being turned into the project's measuring system; `--direct` starts in Direct mode (no Project
//! rail or step strip, doc 19 S4) whatever was saved; `--blank` opens an empty design, a new
//! project's first moment (`--journey N` takes the first N steps with their default answers: 1
//! draws the outline, 2 also makes it solid, `--high MM` that high; `--tool` opens that tool's task panel,
//! `--on` drawing on that side of the part; `--fit` frames
//! the design alone, as with `--sample`); `--frame` opens doc 08's dresser frame (18 pine parts)
//! on the Stock & Cut tab, its cuts laid out on the workshop's boards; `--inches` (with `--blank`)
//! makes the empty design an unsaved project measured in inches; `--search` opens command
//! search with TEXT typed; `--msaa` sets the view's anti-aliasing samples per pixel (by default 1
//! while the view moves, and a still view is drawn once supersampled); `--windowed` does not
//! maximize. `--screenshot` draws the window,
//! writes it as a PNG and closes (for agents and reviews: AGENTS.md rule 10); it implies
//! `--windowed`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use mk_desktop::environments::Env;
use mk_desktop::theme::Look;
use mk_desktop::{graphics, Launch, MakerApp};

struct Args {
    backend: Option<String>,
    retest: bool,
    demo: bool,
    sample: bool,
    fit: bool,
    spin: Option<f64>,
    tab: Option<Env>,
    quest: Option<usize>,
    findings: Option<bool>,
    workshop: Option<usize>,
    finish: bool,
    when: bool,
    typed: bool,
    direct: bool,
    blank: bool,
    frame: bool,
    inches: bool,
    shelf: bool,
    joint: Option<String>,
    menu: Option<String>,
    journey: usize,
    tool: Option<mk_desktop::tools::Tool>,
    on: Option<mk_desktop::design::Side>,
    high: Option<f64>,
    copies: Option<u32>,
    saw: Option<String>,
    cutting: bool,
    marking: Option<String>,
    roll: Option<usize>,
    browser: bool,
    sizes: bool,
    search: Option<String>,
    msaa: Option<u32>,
    windowed: bool,
    screenshot: Option<PathBuf>,
    look: Option<Look>,
    size: [f32; 2],
}

const USAGE: &str = "usage: makercad [--backend dx12|vulkan|gl] [--retest] [--demo] [--sample [--fit] [--spin SECONDS] \
                     [--tab design|stock|plan|build|space|share]] [--quest STEP] [--findings dresser|sound] [--workshop STEP] [--finish] [--when] [--typed] [--frame] [--inches] [--search TEXT] [--msaa 1|2|4] [--windowed] \
                     [--screenshot PATH] [--look daydream|pastel|night-workshop] [--size WxH]";

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        backend: None,
        retest: false,
        demo: false,
        sample: false,
        fit: false,
        spin: None,
        tab: None,
        quest: None,
        findings: None,
        workshop: None,
        finish: false,
        when: false,
        typed: false,
        direct: false,
        blank: false,
        frame: false,
        inches: false,
        shelf: false,
        joint: None,
        menu: None,
        journey: 0,
        tool: None,
        on: None,
        high: None,
        copies: None,
        saw: None,
        cutting: false,
        marking: None,
        roll: None,
        browser: false,
        sizes: false,
        search: None,
        msaa: None,
        windowed: false,
        screenshot: None,
        look: None,
        size: [1280.0, 800.0],
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || {
            it.next()
                .ok_or_else(|| format!("{arg} needs a value; {USAGE}"))
        };
        match arg.as_str() {
            "--backend" => a.backend = Some(value()?),
            "--retest" => a.retest = true,
            "--demo" => a.demo = true,
            "--sample" => a.sample = true,
            "--fit" => a.fit = true,
            "--tab" => {
                let v = value()?;
                a.tab = Some(Env::from_key(&v).ok_or_else(|| format!("unknown tab {v}; {USAGE}"))?);
            }
            "--quest" => {
                let v = value()?;
                let step: usize = v.parse().map_err(|_| format!("--quest STEP, not {v}"))?;
                if !(1..=9).contains(&step) {
                    return Err(format!("--quest {v} is out of range (step 1 to 9)"));
                }
                a.quest = Some(step);
            }
            "--findings" => {
                let v = value()?;
                a.findings = Some(match v.as_str() {
                    "dresser" => true,
                    "sound" => false,
                    _ => return Err(format!("--findings dresser or sound, not {v}")),
                });
            }
            "--workshop" => {
                let v = value()?;
                let step: usize = v.parse().map_err(|_| format!("--workshop STEP, not {v}"))?;
                if !(1..=3).contains(&step) {
                    return Err(format!("--workshop {v} is out of range (step 1 to 3)"));
                }
                a.workshop = Some(step);
            }
            "--finish" => a.finish = true,
            "--when" => a.when = true,
            "--typed" => a.typed = true,
            "--direct" => a.direct = true,
            "--blank" => a.blank = true,
            "--frame" => a.frame = true,
            "--inches" => a.inches = true,
            "--shelf" => a.shelf = true,
            "--joint" => a.joint = Some(value()?),
            "--menu" => a.menu = Some(value()?),
            "--journey" => {
                let v = value()?;
                let n: usize = v.parse().map_err(|_| format!("--journey STEPS, not {v}"))?;
                if n > 2 {
                    return Err(format!("--journey {v} is out of range (0 to 2 steps)"));
                }
                a.journey = n;
            }
            "--tool" => {
                let v = value()?;
                a.tool = Some(match v.as_str() {
                    "outline" => mk_desktop::tools::Tool::Outline,
                    "solid" => mk_desktop::tools::Tool::Solid,
                    "sizes" => mk_desktop::tools::Tool::Sizes,
                    "hole" => mk_desktop::tools::Tool::Hole,
                    "round" => mk_desktop::tools::Tool::Round,
                    "bevel" => mk_desktop::tools::Tool::Bevel,
                    "dado" | "rabbet" => mk_desktop::tools::Tool::LetIn,
                    "dowel" | "dowels" => mk_desktop::tools::Tool::Dowels,
                    "screw" | "screws" | "butt" => mk_desktop::tools::Tool::Screws,
                    "pocket" | "pockets" => mk_desktop::tools::Tool::Pockets,
                    "cam" | "cams" => mk_desktop::tools::Tool::Cams,
                    "circle" => mk_desktop::tools::Tool::Circle,
                    "shape" => mk_desktop::tools::Tool::Shape,
                    "intent" => mk_desktop::tools::Tool::Intent,
                    "material" => mk_desktop::tools::Tool::Material,
                    "space" => mk_desktop::tools::Tool::Space,
                    _ => {
                        return Err(format!(
                            "--tool intent, space, outline, circle, shape, solid, material, sizes, \
                             hole, round, bevel, dado, dowels, screws, pockets or cams, not {v}"
                        ))
                    }
                });
            }
            "--on" => {
                let v = value()?;
                a.on = Some(match v.as_str() {
                    "top" => mk_desktop::design::Side::Top,
                    "front" => mk_desktop::design::Side::Front,
                    "right" => mk_desktop::design::Side::Right,
                    "back" => mk_desktop::design::Side::Back,
                    "left" => mk_desktop::design::Side::Left,
                    _ => return Err(format!("--on top, front, right, back or left, not {v}")),
                });
            }
            "--high" => {
                let v = value()?;
                let mm: f64 = v.parse().map_err(|_| format!("--high MM, not {v}"))?;
                if !(1.0..=1000.0).contains(&mm) {
                    return Err(format!("--high {v} is out of range (1 to 1000 mm)"));
                }
                a.high = Some(mm);
            }
            "--copies" => {
                let v = value()?;
                a.copies = Some(mk_desktop::stock_cut::copies_from(&v)?);
            }
            "--saw" => a.saw = Some(value()?),
            "--cutting" => a.cutting = true,
            "--roll" => {
                let v = value()?;
                a.roll = Some(
                    v.parse()
                        .map_err(|_| format!("--roll takes how many steps to keep, not {v}"))?,
                );
            }
            "--marking" => {
                let v = value()?;
                if !["edge", "corner", "face", "space"].contains(&v.as_str()) {
                    return Err(format!(
                        "--marking takes edge, corner, face or space, not {v}"
                    ));
                }
                a.marking = Some(v);
            }
            "--browser" => a.browser = true,
            "--sizes" => a.sizes = true,
            "--search" => a.search = Some(value()?),
            "--msaa" => {
                let v = value()?;
                a.msaa = Some(match v.as_str() {
                    "1" => 1,
                    "2" => 2,
                    "4" => 4,
                    _ => return Err(format!("--msaa 1, 2 or 4, not {v}")),
                });
            }
            "--spin" => {
                let v = value()?;
                let s: f64 = v.parse().map_err(|_| format!("--spin SECONDS, not {v}"))?;
                if !(0.5..=120.0).contains(&s) {
                    return Err(format!("--spin {v} is out of range (0.5 to 120 seconds)"));
                }
                a.spin = Some(s);
            }
            "--windowed" => a.windowed = true,
            "--screenshot" => a.screenshot = Some(PathBuf::from(value()?)),
            "--look" => {
                let v = value()?;
                a.look =
                    Some(Look::from_key(&v).ok_or_else(|| format!("unknown look {v}; {USAGE}"))?);
            }
            "--size" => {
                let v = value()?;
                let (w, h) = v
                    .split_once('x')
                    .ok_or_else(|| format!("--size WxH, not {v}"))?;
                let w: f32 = w.parse().map_err(|_| format!("bad width in {v}"))?;
                let h: f32 = h.parse().map_err(|_| format!("bad height in {v}"))?;
                if !(320.0..=8192.0).contains(&w) || !(240.0..=8192.0).contains(&h) {
                    return Err(format!("--size {v} is out of range"));
                }
                a.size = [w, h];
            }
            "-h" | "--help" => return Err(USAGE.into()),
            other => return Err(format!("unknown argument {other}; {USAGE}")),
        }
    }
    if a.screenshot.is_some() {
        a.windowed = true;
    }
    Ok(a)
}

fn main() {
    let started = Instant::now();
    // The capability probe's child (`--probe-backend dx12|gl`): try one backend and exit. A
    // driver that crashes here takes only this child process.
    let raw: Vec<String> = std::env::args().collect();
    if raw.get(1).map(String::as_str) == Some(mk_desktop::probe::CHILD_ARG) {
        std::process::exit(mk_desktop::probe::child(
            raw.get(2).map_or("", String::as_str),
        ));
    }
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    if let Some(samples) = args.msaa {
        mk_desktop::design::set_msaa(samples);
    }
    let choice = graphics::choose(args.backend.as_deref(), args.retest);
    eprintln!("makercad: graphics backend {}", choice.describe());
    // First start without a hardware profile: probe in the background (never blocks startup).
    // Measuring runs (`--screenshot`, `--spin`) leave the machine alone.
    if args.screenshot.is_none() && args.spin.is_none() && mk_desktop::probe::start_if_needed() {
        eprintln!("makercad: probing the graphics backends in the background");
    }

    // OpenGL resizes badly while the window is being created (Idea Animator's finding), so on
    // OpenGL the window opens normal-sized and is maximized a moment after the first frame.
    let gl = choice.backend == "gl";
    let maximize_now = !args.windowed && !gl;
    let maximize_after = (!args.windowed && gl).then(|| Duration::from_millis(1000));

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MakerCAD")
            .with_app_id("makercad")
            .with_inner_size(args.size)
            .with_min_inner_size([900.0, 600.0])
            .with_maximized(maximize_now),
        // A screenshot run must not move the saved window size or look.
        persist_window: args.screenshot.is_none(),
        wgpu_options: graphics::wgpu_configuration(),
        ..Default::default()
    };
    let launch = Launch {
        started,
        graphics: Some(choice),
        demo: args.demo,
        maximize_after,
        screenshot: args.screenshot,
        look: args.look,
        sample: args.sample,
        fit: args.fit,
        spin: args.spin,
        search: args.search,
        tab: args.tab,
        quest: args.quest,
        findings: args.findings,
        workshop: args.workshop,
        finish: args.finish,
        when: args.when,
        typed: args.typed,
        direct: args.direct,
        blank: args.blank,
        frame: args.frame,
        inches: args.inches,
        shelf: args.shelf,
        joint: args.joint,
        menu: args.menu,
        journey: args.journey,
        tool: args.tool,
        on: args.on,
        high: args.high,
        copies: args.copies,
        saw: args.saw,
        cutting: args.cutting,
        marking: args.marking,
        roll: args.roll,
        browser: args.browser,
        sizes: args.sizes,
    };
    let result = eframe::run_native(
        "MakerCAD",
        options,
        Box::new(move |cc| Ok(Box::new(MakerApp::new(cc, launch)))),
    );
    if let Err(e) = result {
        eprintln!("makercad: the window could not start: {e}");
        eprintln!(
            "makercad: start again and the next graphics backend is tried, or pass --backend gl"
        );
        std::process::exit(1);
    }
}
