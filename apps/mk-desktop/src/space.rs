//! "Where it fits": the space the thing has to go in (an alcove, a shelf, a spot on the bench),
//! asked over the canvas at the journey's second stage (doc 19 S10.1, S10.6; the Quest's "Where
//! it fits"). Its answer shows at once (S10.3): the space is drawn on the stage as a dashed box
//! around the part, and whether the part fits it, and by how much, is said in the panel and on
//! the status bar. The facts live on the plan and the panel, never with Sancho (D32).
//!
//! The project keeps it as `project/space.json`.

use mk_units::system::{self, System};
use serde_json::{json, Value};

/// Where the project keeps its space.
pub const SPACE_ENTRY: &str = "project/space.json";

/// The panel's heading and the undo step's name: the rail's words for the stage.
pub const HEADING: &str = "Where it goes";

/// The space the thing has to fit in (mm): across it (left to right), its depth (front to back)
/// and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
}

/// How the part sits in the space.
#[derive(Clone, Debug, PartialEq)]
pub enum Fit {
    /// It fits as it stands, with this much to spare across, deep and above (mm).
    Fits { spare: [f64; 3] },
    /// It fits only turned a quarter on the bench (its width along the space's depth).
    Turned { spare: [f64; 3] },
    /// It is too big: by how much across, deep and tall (mm; 0 where it fits).
    TooBig { over: [f64; 3] },
}

/// How a part `size` (mm: width, depth, height) sits in `space`. A part that fits as it stands
/// is never said to fit turned.
pub fn fit(size: [f64; 3], space: &Space) -> Fit {
    let room = [space.width, space.depth, space.height];
    let spare = |s: [f64; 3]| [room[0] - s[0], room[1] - s[1], room[2] - s[2]];
    let fits = |s: [f64; 3]| spare(s).iter().all(|v| *v >= -1e-6);
    if fits(size) {
        return Fit::Fits { spare: spare(size) };
    }
    let turned = [size[1], size[0], size[2]];
    if fits(turned) {
        return Fit::Turned {
            spare: spare(turned),
        };
    }
    let s = spare(size);
    Fit::TooBig {
        over: s.map(|v| if v < 0.0 { -v } else { 0.0 }),
    }
}

/// What `fit` comes to, as a person says it, in `system`: "It fits, with 40 mm to spare across,
/// 10 mm deep and 200 mm above." or "It is 20 mm too wide and 5 mm too tall for the space."
pub fn fit_words(fit: &Fit, system: System) -> String {
    let say = |mm: f64| system::show(mm, system);
    match fit {
        Fit::Fits { spare } | Fit::Turned { spare } => {
            let turned = if matches!(fit, Fit::Turned { .. }) {
                " turned a quarter"
            } else {
                ""
            };
            format!(
                "It fits{turned}, with {} to spare across, {} deep and {} above.",
                say(spare[0].max(0.0)),
                say(spare[1].max(0.0)),
                say(spare[2].max(0.0))
            )
        }
        Fit::TooBig { over } => {
            let parts: Vec<String> = [("wide", over[0]), ("deep", over[1]), ("tall", over[2])]
                .iter()
                .filter(|(_, mm)| *mm > 1e-6)
                .map(|(word, mm)| format!("{} too {word}", say(*mm)))
                .collect();
            format!("It is {} for the space.", and_list(&parts))
        }
    }
}

/// The status bar's few words: "fits the space", "fits the space turned", "too wide for the
/// space".
pub fn fit_short(fit: &Fit) -> String {
    match fit {
        Fit::Fits { .. } => "fits the space".into(),
        Fit::Turned { .. } => "fits the space turned".into(),
        Fit::TooBig { over } => {
            let words: Vec<&str> = [("wide", over[0]), ("deep", over[1]), ("tall", over[2])]
                .iter()
                .filter(|(_, mm)| *mm > 1e-6)
                .map(|(word, _)| *word)
                .collect();
            format!("too {} for the space", and_list(&words))
        }
    }
}

fn and_list<S: AsRef<str>>(items: &[S]) -> String {
    match items {
        [] => String::new(),
        [one] => one.as_ref().to_string(),
        [first @ .., last] => {
            let head: Vec<&str> = first.iter().map(AsRef::as_ref).collect();
            format!("{} and {}", head.join(", "), last.as_ref())
        }
    }
}

/// The space a panel starts with: the part's box with room around it, rounded up to 5 squares of
/// the grid (`step` mm); with no part, a shelf's alcove (600 x 300 x 400 mm, or 24 x 12 x 16 in).
pub fn default_for(part: Option<[f64; 3]>, step: f64, system: System) -> Space {
    match part {
        Some(size) => {
            let round_up = |mm: f64| ((mm * 1.1) / (5.0 * step)).ceil() * 5.0 * step;
            Space {
                width: round_up(size[0]),
                depth: round_up(size[1]),
                height: round_up(size[2]),
            }
        }
        None => match system {
            System::Metric => Space {
                width: 600.0,
                depth: 300.0,
                height: 400.0,
            },
            System::Imperial => Space {
                width: 609.6,
                depth: 304.8,
                height: 406.4,
            },
        },
    }
}

/// The space as the project file keeps it.
pub fn space_json(space: &Space) -> Vec<u8> {
    let value = json!({
        "version": 1,
        "width_mm": space.width,
        "depth_mm": space.depth,
        "height_mm": space.height,
    });
    serde_json::to_vec_pretty(&value).unwrap_or_default()
}

/// Reads a kept space (none from bytes that are not one, or sizes that are not lengths).
pub fn read_space(bytes: &[u8]) -> Option<Space> {
    let v: Value = serde_json::from_slice(bytes).ok()?;
    let mm = |key: &str| v[key].as_f64().filter(|mm| mm.is_finite() && *mm > 0.0);
    Some(Space {
        width: mm("width_mm")?,
        depth: mm("depth_mm")?,
        height: mm("height_mm")?,
    })
}

/// The twelve edges of the space's box as drawn on the stage: standing on the level `floor`
/// (mm), centred on `(cx, cy)` (the part's middle, or the origin).
pub fn box_edges(space: &Space, (cx, cy): (f64, f64), floor: f64) -> Vec<[(f64, f64, f64); 2]> {
    let (hw, hd) = (space.width / 2.0, space.depth / 2.0);
    let (z0, z1) = (floor, floor + space.height);
    let corner = |i: usize, z: f64| {
        let (sx, sy) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][i];
        (cx + sx * hw, cy + sy * hd, z)
    };
    let mut edges = Vec::with_capacity(12);
    for i in 0..4 {
        let j = (i + 1) % 4;
        edges.push([corner(i, z0), corner(j, z0)]);
        edges.push([corner(i, z1), corner(j, z1)]);
        edges.push([corner(i, z0), corner(i, z1)]);
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALCOVE: Space = Space {
        width: 600.0,
        depth: 300.0,
        height: 400.0,
    };

    #[test]
    fn a_part_fits_as_it_stands_or_turned_or_is_too_big_by_so_much() {
        assert_eq!(
            fit([560.0, 290.0, 200.0], &ALCOVE),
            Fit::Fits {
                spare: [40.0, 10.0, 200.0]
            }
        );
        // 280 wide and 590 deep fits only turned.
        assert_eq!(
            fit([280.0, 590.0, 100.0], &ALCOVE),
            Fit::Turned {
                spare: [10.0, 20.0, 300.0]
            }
        );
        assert_eq!(
            fit([620.0, 300.0, 405.0], &ALCOVE),
            Fit::TooBig {
                over: [20.0, 0.0, 5.0]
            }
        );
    }

    #[test]
    fn the_fit_is_said_in_the_projects_units() {
        let m = System::Metric;
        let fits = fit([560.0, 290.0, 200.0], &ALCOVE);
        assert_eq!(
            fit_words(&fits, m),
            "It fits, with 40 mm to spare across, 10 mm deep and 200 mm above."
        );
        assert_eq!(fit_short(&fits), "fits the space");
        let big = fit([620.0, 300.0, 405.0], &ALCOVE);
        assert_eq!(
            fit_words(&big, m),
            "It is 20 mm too wide and 5 mm too tall for the space."
        );
        assert_eq!(fit_short(&big), "too wide and tall for the space");
        let turned = fit([280.0, 590.0, 100.0], &ALCOVE);
        assert!(fit_words(&turned, m).starts_with("It fits turned a quarter, with 10 mm"));
        // In inches: a 25.4 mm spare is an inch.
        let inch = fit([574.6, 300.0, 400.0], &ALCOVE);
        assert!(fit_words(&inch, System::Imperial).contains("1\" to spare across"));
        assert_eq!(and_list(&["a", "b", "c"]), "a, b and c");
    }

    #[test]
    fn a_space_starts_round_and_roomy_and_is_kept_in_the_project() {
        // A 300 x 200 x 18 board: 10% more, up to 50 mm steps.
        let s = default_for(Some([300.0, 200.0, 18.0]), 10.0, System::Metric);
        assert_eq!(
            s,
            Space {
                width: 350.0,
                depth: 250.0,
                height: 50.0
            }
        );
        assert_eq!(default_for(None, 10.0, System::Metric), ALCOVE);
        assert_eq!(read_space(&space_json(&ALCOVE)), Some(ALCOVE));
        assert_eq!(read_space(b"{\"width_mm\": 600}"), None, "all three sizes");
        assert_eq!(read_space(b"not json"), None);
    }

    #[test]
    fn the_box_stands_on_the_floor_round_the_part() {
        let edges = box_edges(&ALCOVE, (10.0, 0.0), 0.0);
        assert_eq!(edges.len(), 12);
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for p in edges.iter().flatten() {
            for (k, v) in [p.0, p.1, p.2].into_iter().enumerate() {
                lo[k] = lo[k].min(v);
                hi[k] = hi[k].max(v);
            }
        }
        assert_eq!(lo, [-290.0, -150.0, 0.0]);
        assert_eq!(hi, [310.0, 150.0, 400.0]);
    }
}
