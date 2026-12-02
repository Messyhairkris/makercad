//! Hatching is the material language (doc 19 S3.13): a part or a material is drawn in its kind's
//! colour with the hatch a draftsman would use for it, never with a photograph and never with a
//! saturated fill. Wood has grain lines along its length; plywood a cross-hatch, its plies' grain
//! both ways; MDF, cardboard and foam dots; metal lines at 45 degrees; plastics and glass are left
//! plain. The hatch is thin and faint, so the kind reads before the colour does and words written
//! over it stay legible, and it survives printing.

use egui::{pos2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke};

use crate::materials::{Family, Kind};
use crate::theme;

/// The hatch a material is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hatch {
    /// Wood: grain lines along its length.
    Grain,
    /// Plywood: a cross-hatch.
    Ply,
    /// MDF, cardboard, foam: dots.
    Dots,
    /// Metal: lines at 45 degrees.
    Metal,
    /// Plastic, glass, or a kind not known: no hatch.
    Plain,
}

/// The space between two grain lines, in points.
const GRAIN_GAP: f32 = 4.0;
/// How far a grain line wanders either side of straight.
const GRAIN_WANDER: f32 = 0.8;
/// The space between two lines of a cross-hatch or a metal hatch, across them.
const DIAGONAL_GAP: f32 = 5.0;
/// The space between two dots, and their size.
const DOT_GAP: f32 = 5.0;
const DOT: f32 = 0.7;
/// How strongly the hatch is drawn over its colour.
const FAINT: f32 = 0.35;

/// The hatch for `kind`; a kind not known is drawn plain.
pub fn of(kind: Option<&Kind>) -> Hatch {
    let Some(kind) = kind else {
        return Hatch::Plain;
    };
    match kind.family {
        Family::Wood => Hatch::Grain,
        Family::Sheet if kind.name.to_lowercase().contains("ply") => Hatch::Ply,
        Family::Sheet => Hatch::Dots,
        Family::Metal => Hatch::Metal,
        Family::Plastic | Family::Other => Hatch::Plain,
    }
}

/// The lines of `hatch` over `rect`, each a polyline inside it. Grain runs along the rect's
/// longer side, as it runs along a board.
pub fn strokes(rect: Rect, hatch: Hatch) -> Vec<Vec<Pos2>> {
    match hatch {
        Hatch::Plain | Hatch::Dots => Vec::new(),
        Hatch::Grain => grain(rect),
        Hatch::Metal => diagonals(rect, true),
        Hatch::Ply => {
            let mut lines = diagonals(rect, true);
            lines.extend(diagonals(rect, false));
            lines
        }
    }
}

/// The dots of a [`Hatch::Dots`] over `rect`, in staggered rows; none for another hatch.
pub fn dots(rect: Rect, hatch: Hatch) -> Vec<Pos2> {
    let mut out = Vec::new();
    if hatch != Hatch::Dots {
        return out;
    }
    let mut row = 0;
    let mut y = rect.top() + DOT_GAP / 2.0;
    while y < rect.bottom() {
        let mut x = rect.left() + if row % 2 == 0 { DOT_GAP / 2.0 } else { DOT_GAP };
        while x < rect.right() {
            out.push(pos2(x, y));
            x += DOT_GAP;
        }
        y += DOT_GAP;
        row += 1;
    }
    out
}

/// Fills `rect` with `fill` (its corners rounded by `round`) and draws `hatch` over it, faint,
/// in `ink`, kept clear of the rounded corners.
pub fn paint(
    painter: &Painter,
    rect: Rect,
    round: CornerRadius,
    fill: Color32,
    hatch: Hatch,
    ink: Color32,
) {
    painter.rect_filled(rect, round, fill);
    let inside = rect.shrink(f32::from(round.nw) * 0.3);
    let faint = ink.gamma_multiply(FAINT);
    let line = Stroke::new(theme::line::HAIR, faint);
    for points in strokes(inside, hatch) {
        painter.add(Shape::line(points, line));
    }
    for at in dots(inside, hatch) {
        painter.circle_filled(at, DOT, faint);
    }
}

/// Grain lines along the longer side, each wandering a little, kept inside the rect.
fn grain(rect: Rect) -> Vec<Vec<Pos2>> {
    let along_x = rect.width() >= rect.height();
    let (length, across) = if along_x {
        (rect.width(), rect.height())
    } else {
        (rect.height(), rect.width())
    };
    let mut lines = Vec::new();
    let mut k = 0;
    let mut off = GRAIN_GAP / 2.0;
    while off < across {
        let lo = (off - GRAIN_WANDER).max(0.5);
        let hi = (off + GRAIN_WANDER).min(across - 0.5);
        let mut line = Vec::new();
        let mut t = 0.0_f32;
        loop {
            let wander = GRAIN_WANDER * (t * 0.07 + k as f32 * 1.7).sin();
            let o = (off + wander).clamp(lo.min(hi), hi.max(lo));
            line.push(if along_x {
                pos2(rect.left() + t, rect.top() + o)
            } else {
                pos2(rect.left() + o, rect.top() + t)
            });
            if t >= length {
                break;
            }
            t = (t + 6.0).min(length);
        }
        lines.push(line);
        off += GRAIN_GAP;
        k += 1;
    }
    lines
}

/// Lines at 45 degrees across `rect`, rising to the right (`up`) or falling, clipped to it.
fn diagonals(rect: Rect, up: bool) -> Vec<Vec<Pos2>> {
    let step = DIAGONAL_GAP * std::f32::consts::SQRT_2;
    let span = rect.width() + rect.height();
    let mut lines = Vec::new();
    let mut c = step / 2.0;
    while c < span {
        // Each line crosses the top edge's line (rising) or the bottom edge's (falling) `c` from
        // the left, and runs down or up to the left from there, far enough to cross the rect.
        let (a, b) = if up {
            let a = pos2(rect.left() + c, rect.top());
            (a, a + egui::vec2(-span, span))
        } else {
            let a = pos2(rect.left() + c, rect.bottom());
            (a, a + egui::vec2(-span, -span))
        };
        if let Some(seg) = clip(a, b, rect) {
            lines.push(seg.to_vec());
        }
        c += step;
    }
    lines
}

/// The part of the segment from `a` to `b` inside `rect` (Liang and Barsky's clipping).
fn clip(a: Pos2, b: Pos2, rect: Rect) -> Option<[Pos2; 2]> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0_f32, 1.0_f32);
    for (p, q) in [
        (-d.x, a.x - rect.left()),
        (d.x, rect.right() - a.x),
        (-d.y, a.y - rect.top()),
        (d.y, rect.bottom() - a.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
        }
    }
    if t0 < t1 {
        Some([a + d * t0, a + d * t1])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials;

    fn inside(rect: Rect, p: Pos2) -> bool {
        rect.expand(1e-3).contains(p)
    }

    #[test]
    fn each_family_has_its_draftsmans_hatch() {
        let hatch = |name: &str| of(materials::kind(name));
        assert_eq!(hatch("Pine"), Hatch::Grain);
        assert_eq!(hatch("Walnut"), Hatch::Grain);
        assert_eq!(hatch("Birch plywood"), Hatch::Ply);
        assert_eq!(hatch("MDF"), Hatch::Dots);
        assert_eq!(hatch("Cardboard"), Hatch::Dots);
        assert_eq!(hatch("Steel"), Hatch::Metal);
        assert_eq!(hatch("PLA"), Hatch::Plain);
        assert_eq!(hatch("Glass"), Hatch::Plain);
        assert_eq!(of(None), Hatch::Plain);
    }

    #[test]
    fn grain_runs_along_a_board_and_stays_on_it() {
        // A board 300 long and 18 high: lines along it, 4 apart.
        let board = Rect::from_min_size(pos2(10.0, 20.0), egui::vec2(300.0, 18.0));
        let lines = strokes(board, Hatch::Grain);
        assert_eq!(lines.len(), 4);
        for line in &lines {
            let (first, last) = (line[0], line[line.len() - 1]);
            assert!((first.x - 10.0).abs() < 1e-3 && (last.x - 310.0).abs() < 1e-3);
            assert!(line.iter().all(|&p| inside(board, p)), "{line:?}");
        }
        // Stood on end, the grain turns with it.
        let post = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(18.0, 300.0));
        let lines = strokes(post, Hatch::Grain);
        assert!(lines
            .iter()
            .all(|l| (l[l.len() - 1].y - 300.0).abs() < 1e-3));
    }

    #[test]
    fn diagonal_hatches_are_clipped_to_the_part() {
        let part = Rect::from_min_size(pos2(5.0, 5.0), egui::vec2(60.0, 40.0));
        let metal = strokes(part, Hatch::Metal);
        assert!(!metal.is_empty());
        for line in &metal {
            assert_eq!(line.len(), 2);
            assert!(line.iter().all(|&p| inside(part, p)), "{line:?}");
            let d = line[1] - line[0];
            assert!((d.x.abs() - d.y.abs()).abs() < 1e-3, "45 degrees: {d:?}");
        }
        // Metal rises to the right (on the screen, y grows downward); plywood is both ways.
        let rises = |l: &Vec<Pos2>| (l[1] - l[0]).x * (l[1] - l[0]).y < 0.0;
        assert!(metal.iter().all(rises));
        let ply = strokes(part, Hatch::Ply);
        assert_eq!(ply.len(), 2 * metal.len());
        assert_eq!(ply.iter().filter(|l| rises(l)).count(), metal.len());
    }

    #[test]
    fn dots_are_staggered_inside_and_only_for_dots() {
        let part = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(20.0, 20.0));
        let d = dots(part, Hatch::Dots);
        assert!(d.iter().all(|&p| inside(part, p)));
        assert_eq!(d.len(), 4 + 3 + 4 + 3);
        assert!(dots(part, Hatch::Grain).is_empty());
        assert!(strokes(part, Hatch::Dots).is_empty() && strokes(part, Hatch::Plain).is_empty());
    }

    #[test]
    fn a_segment_outside_is_clipped_away() {
        let r = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(10.0, 10.0));
        assert_eq!(clip(pos2(20.0, 0.0), pos2(30.0, 10.0), r), None);
        assert_eq!(
            clip(pos2(-5.0, 5.0), pos2(15.0, 5.0), r),
            Some([pos2(0.0, 5.0), pos2(10.0, 5.0)])
        );
    }
}
