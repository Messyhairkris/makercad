//! Drafting marks on the canvas (doc 19 S3.14: dimensions are drawn, not floated).
//!
//! A **dimension** is an extension line at each end, a dimension line with an arrowhead at each
//! end, and its number on the line in the mono face. A **note** about a part (a hole's size, a
//! round-over) hangs on a **leader**: an arrow touching what it is about, a leg, a short shoulder
//! and the words. Every mark is a hairline in `ink` (S3.6: 1 px is a dimension).
//!
//! The marks are laid out on the screen. The caller projects the design's points and says which
//! way the extension lines run there, so a dimension on a part seen at an angle has its extension
//! lines along the part's own sides, as in a pictorial drawing, and stands the same distance off
//! the part however far away it is. Numbers read across the screen, never turned with their line
//! (the unidirectional dimensioning of ASME drawings).
//!
//! Every mark over the model has a **halo** ([`halo_since`]): the same line a little wider in the
//! surface colour, under all the marks. The model is drawn the same in every look while the ink
//! is dark in a light look and light on Night Workshop, so a plain line could vanish into a pale
//! part or a dark stage; with its halo it reads on both. Numbers and notes have their own backing.

use egui::epaint::{ClippedShape, PathStroke};
use egui::layers::ShapeIdx;
use egui::{
    vec2, Color32, Context, CornerRadius, FontId, LayerId, Painter, Pos2, Rect, Shape, Stroke, Vec2,
};

use crate::theme::{self, Palette};

/// An arrowhead's length, in points.
pub const ARROW: f32 = 9.0;
/// Half an arrowhead's width: a drafted arrowhead is three times as long as it is wide.
pub const ARROW_HALF: f32 = 1.5;
/// The gap left between the part and an extension line, so the line is not read as an edge.
pub const GAP: f32 = 3.0;
/// How far an extension line runs past its dimension line.
pub const PAST: f32 = 4.0;
/// How far a dimension line stands off the part.
pub const OFF: f32 = 20.0;
/// How long a tail is, where the arrows are outside a short dimension line.
pub const TAIL: f32 = ARROW + 6.0;
/// The room kept round a number where it breaks the dimension line.
const PAD: f32 = 2.0;
/// A leader's leg (up and to the right, at 45 degrees) and its shoulder.
const LEG: f32 = 16.0;
const SHOULDER: f32 = 8.0;

/// Where each stroke of a dimension goes, on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Dimension {
    /// The extension lines, each from just off the part to just past the dimension line; none
    /// when the dimension line runs between the points themselves.
    pub extensions: Vec<[Pos2; 2]>,
    /// The dimension line, with a tail past each end when its arrows are outside it.
    pub line: [Pos2; 2],
    /// Each arrowhead: its tip, and the way it points.
    pub arrows: [(Pos2, Vec2); 2],
    /// The middle of the number.
    pub number: Pos2,
}

/// Lays out a dimension between `a` and `b`, two points on the part, its line standing `off`
/// points away from them, along `out_a` at `a` and `out_b` at `b` (unit directions: the way the
/// extension lines run). With `off` 0 the line runs between the points themselves, with no
/// extension lines: a circle's width across it, a hole's distance from an edge. `number` is the
/// size of the number's text.
///
/// The arrows point out to the extension lines when there is room for them, and in from outside
/// on tails when there is not. The number sits on the middle of the line, breaking it, when it
/// fits between the arrows, and just past the end of the line when it does not. `None` when the
/// two ends are less than a point apart on the screen.
pub fn lay_out(
    a: Pos2,
    b: Pos2,
    out_a: Vec2,
    out_b: Vec2,
    off: f32,
    number: Vec2,
) -> Option<Dimension> {
    let (from, to) = (a + out_a * off, b + out_b * off);
    let along = to - from;
    let length = along.length();
    if length.is_nan() || length < 1.0 {
        return None;
    }
    let dir = along / length;
    let extensions = if off > 0.0 {
        vec![
            [a + out_a * GAP, from + out_a * PAST],
            [b + out_b * GAP, to + out_b * PAST],
        ]
    } else {
        Vec::new()
    };
    // How far the number reaches along the line from its middle, read across the screen.
    let reach = (dir.x.abs() * number.x + dir.y.abs() * number.y) / 2.0 + PAD;
    let inside = length >= 2.0 * ARROW + 4.0;
    let (line, arrows) = if inside {
        ([from, to], [(from, -dir), (to, dir)])
    } else {
        (
            [from - dir * TAIL, to + dir * TAIL],
            [(from, dir), (to, -dir)],
        )
    };
    let number = if inside && length >= 2.0 * ARROW + 2.0 * reach {
        from + along / 2.0
    } else {
        line[1] + dir * (reach + PAD)
    };
    Some(Dimension {
        extensions,
        line,
        arrows,
        number,
    })
}

/// A unit direction square to the line from `a` to `b`, on the side away from `middle`: where a
/// dimension stands off a part when the part's own sides give no direction (seen edge on).
pub fn outward(a: Pos2, b: Pos2, middle: Pos2) -> Vec2 {
    let d = (b - a).normalized();
    let n = vec2(-d.y, d.x);
    if n.dot(a + (b - a) / 2.0 - middle) < 0.0 {
        -n
    } else {
        n
    }
}

/// Where each stroke of a leader goes, on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Leader {
    /// The leg, from the tip of the arrow up and to the right.
    pub leg: [Pos2; 2],
    /// The shoulder, level, from the top of the leg.
    pub shoulder: [Pos2; 2],
    /// The arrowhead: its tip, and the way it points.
    pub arrow: (Pos2, Vec2),
    /// The middle of the note's left side.
    pub note: Pos2,
}

/// Lays out a leader whose arrow touches `tip`.
pub fn lay_out_leader(tip: Pos2) -> Leader {
    let elbow = tip + vec2(LEG, -LEG);
    let end = elbow + vec2(SHOULDER, 0.0);
    Leader {
        leg: [tip, elbow],
        shoulder: [elbow, end],
        arrow: (tip, (tip - elbow).normalized()),
        note: end + vec2(2.0 * PAD, 0.0),
    }
}

/// Paints the dimension `text` between `a` and `b` (see [`lay_out`]), unless its number would
/// cover one already in `placed`: at a distance the sizes are in the panel anyway, and a pile of
/// numbers over a small part reads as nothing. Returns whether it was painted.
pub fn dimension(
    painter: &Painter,
    p: &Palette,
    (a, b): (Pos2, Pos2),
    (out_a, out_b): (Vec2, Vec2),
    off: f32,
    text: &str,
    placed: &mut Vec<Rect>,
) -> bool {
    let galley = painter.layout_no_wrap(text.to_owned(), mono(), p.ink);
    let Some(d) = lay_out(a, b, out_a, out_b, off, galley.size()) else {
        return false;
    };
    let at = Rect::from_center_size(d.number, galley.size());
    let backing = at.expand(PAD);
    if placed.iter().any(|r| r.intersects(backing)) {
        return false;
    }
    placed.push(backing);
    let ink = Stroke::new(theme::line::HAIR, p.ink);
    for line in &d.extensions {
        painter.line_segment(*line, ink);
    }
    painter.line_segment(d.line, ink);
    for (tip, way) in d.arrows {
        arrowhead(painter, p, tip, way);
    }
    painter.rect_filled(backing, CornerRadius::same(theme::radius::SMALL), p.panel);
    painter.galley(at.min, galley, p.ink);
    true
}

/// Paints the note `text` on a leader touching `tip`, unless the note would cover a mark already
/// in `placed`. Returns whether it was painted.
pub fn leader(
    painter: &Painter,
    p: &Palette,
    tip: Pos2,
    text: &str,
    placed: &mut Vec<Rect>,
) -> bool {
    let galley = painter.layout_no_wrap(text.to_owned(), mono(), p.ink);
    let l = lay_out_leader(tip);
    let at = Rect::from_min_size(l.note - vec2(0.0, galley.size().y / 2.0), galley.size());
    let backing = at.expand(PAD);
    if placed.iter().any(|r| r.intersects(backing)) {
        return false;
    }
    placed.push(backing);
    let ink = Stroke::new(theme::line::HAIR, p.ink);
    painter.line_segment(l.leg, ink);
    painter.line_segment(l.shoulder, ink);
    arrowhead(painter, p, l.arrow.0, l.arrow.1);
    painter.rect_filled(backing, CornerRadius::same(theme::radius::SMALL), p.panel);
    painter.galley(at.min, galley, p.ink);
    true
}

/// How far a mark's halo reaches past it on each side (points).
pub const HALO: f32 = 1.5;

/// The halo under `shape` in `colour`: a line or an outline [`HALO`] wider each side, a filled
/// mark (an arrowhead, a dot) grown by [`HALO`] all round. A backing, text or a picture has none.
pub fn halo_of(shape: &Shape, colour: Color32) -> Shape {
    match shape {
        Shape::LineSegment { points, stroke } => Shape::LineSegment {
            points: *points,
            stroke: Stroke::new(stroke.width + 2.0 * HALO, colour),
        },
        Shape::Path(path) => {
            let mut halo = path.clone();
            halo.stroke = PathStroke::new(path.stroke.width + 2.0 * HALO, colour);
            if path.fill != Color32::TRANSPARENT {
                halo.fill = colour;
            }
            Shape::Path(halo)
        }
        Shape::Circle(circle) => {
            let mut halo = *circle;
            halo.stroke = Stroke::new(circle.stroke.width + 2.0 * HALO, colour);
            if circle.fill != Color32::TRANSPARENT {
                halo.radius += HALO;
                halo.fill = colour;
            }
            Shape::Circle(halo)
        }
        Shape::Vec(shapes) => Shape::Vec(shapes.iter().map(|s| halo_of(s, colour)).collect()),
        _ => Shape::Noop,
    }
}

/// Gives every mark painted on `layer` from `from` on a halo ([`halo_of`]) in `colour`: each
/// mark's place takes its halo, and the marks are painted again after them in the same order, so
/// every halo lies under every mark.
pub fn halo_since(ctx: &Context, layer: LayerId, from: ShapeIdx, colour: Color32) {
    ctx.graphics_mut(|layers| {
        let list = layers.entry(layer);
        let marks: Vec<ClippedShape> = list.all_entries().skip(from.0).cloned().collect();
        for (i, mark) in marks.iter().enumerate() {
            list.set(
                ShapeIdx(from.0 + i),
                mark.clip_rect,
                halo_of(&mark.shape, colour),
            );
        }
        for mark in marks {
            list.add(mark.clip_rect, mark.shape);
        }
    });
}

/// Where the next mark on `layer` goes: what [`halo_since`] starts from.
pub fn next_mark(ctx: &Context, layer: LayerId) -> ShapeIdx {
    ctx.graphics_mut(|layers| layers.entry(layer).next_idx())
}

/// The face numbers in a drawing are set in (S3.8: a dimension is data, not prose).
fn mono() -> FontId {
    FontId::monospace(theme::size::LABEL)
}

/// A filled arrowhead with its tip at `tip`, pointing along `way`.
fn arrowhead(painter: &Painter, p: &Palette, tip: Pos2, way: Vec2) {
    let back = tip - way * ARROW;
    let side = vec2(-way.y, way.x) * ARROW_HALF;
    painter.add(Shape::convex_polygon(
        vec![tip, back + side, back - side],
        p.ink,
        Stroke::NONE,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn near(a: Pos2, b: Pos2) -> bool {
        (a - b).length() < 1e-4
    }

    /// A line's halo is the line wider in the halo colour; a filled arrowhead's is the arrowhead
    /// grown; text and a backing have none.
    #[test]
    fn a_mark_has_a_halo_and_a_backing_has_none() {
        let p = theme::Look::Daydream.palette();
        let (ink, halo) = (p.ink, p.panel);
        let hair = theme::line::HAIR;
        let line = Shape::line_segment([pos2(0.0, 0.0), pos2(10.0, 0.0)], Stroke::new(hair, ink));
        let Shape::LineSegment { stroke, .. } = halo_of(&line, halo) else {
            panic!("not a line");
        };
        assert_eq!(stroke, Stroke::new(hair + 2.0 * HALO, halo));
        let arrow = Shape::convex_polygon(
            vec![pos2(0.0, 0.0), pos2(9.0, 1.5), pos2(9.0, -1.5)],
            ink,
            Stroke::NONE,
        );
        let Shape::Path(grown) = halo_of(&arrow, halo) else {
            panic!("not a path");
        };
        assert_eq!(grown.fill, halo);
        assert_eq!(grown.stroke.width, 2.0 * HALO);
        let backing = Shape::rect_filled(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(4.0, 4.0)),
            CornerRadius::ZERO,
            halo,
        );
        assert!(matches!(halo_of(&backing, halo), Shape::Noop));
    }

    /// Two marks painted after the start get halos, and every halo comes before every mark; what
    /// was painted before the start is left as it was.
    #[test]
    fn halos_go_under_every_mark_painted_since() {
        let ctx = Context::default();
        let p = theme::Look::Daydream.palette();
        let (ink, halo) = (p.ink, p.panel);
        let (hair, edge, heavy) = (theme::line::HAIR, theme::line::EDGE, theme::line::STRUCTURE);
        let before = Stroke::new(heavy, p.muted);
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.painter();
            painter.line_segment([pos2(0.0, 50.0), pos2(9.0, 50.0)], before);
            let from = next_mark(ui.ctx(), ui.layer_id());
            painter.line_segment([pos2(0.0, 0.0), pos2(9.0, 0.0)], Stroke::new(hair, ink));
            painter.line_segment([pos2(0.0, 9.0), pos2(9.0, 9.0)], Stroke::new(edge, ink));
            halo_since(ui.ctx(), ui.layer_id(), from, halo);
        });
        let lines: Vec<Stroke> = output
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::LineSegment { stroke, .. } => Some(*stroke),
                _ => None,
            })
            .collect();
        output.drop_without_applying_deltas();
        assert_eq!(
            lines,
            [
                before,
                Stroke::new(hair + 2.0 * HALO, halo),
                Stroke::new(edge + 2.0 * HALO, halo),
                Stroke::new(hair, ink),
                Stroke::new(edge, ink),
            ]
        );
    }

    #[test]
    fn a_long_dimension_stands_off_the_part_with_its_arrows_pointing_out() {
        // A 200-point edge along the bottom of a part, the dimension below it.
        let (a, b) = (pos2(100.0, 300.0), pos2(300.0, 300.0));
        let down = vec2(0.0, 1.0);
        let d = lay_out(a, b, down, down, OFF, vec2(40.0, 12.0)).unwrap();
        assert_eq!(d.line, [pos2(100.0, 320.0), pos2(300.0, 320.0)]);
        // Each extension line leaves a gap at the part and runs a little past the line.
        assert_eq!(
            d.extensions,
            vec![
                [pos2(100.0, 303.0), pos2(100.0, 324.0)],
                [pos2(300.0, 303.0), pos2(300.0, 324.0)],
            ]
        );
        // The arrows touch the extension lines from inside, pointing out.
        assert!(
            near(d.arrows[0].0, pos2(100.0, 320.0))
                && near(d.arrows[0].1.to_pos2(), pos2(-1.0, 0.0))
        );
        assert!(
            near(d.arrows[1].0, pos2(300.0, 320.0))
                && near(d.arrows[1].1.to_pos2(), pos2(1.0, 0.0))
        );
        // The number sits on the middle of the line.
        assert!(near(d.number, pos2(200.0, 320.0)));
    }

    #[test]
    fn a_short_dimension_has_its_arrows_outside_and_its_number_past_the_end() {
        let (a, b) = (pos2(100.0, 100.0), pos2(110.0, 100.0));
        let up = vec2(0.0, -1.0);
        let d = lay_out(a, b, up, up, OFF, vec2(30.0, 12.0)).unwrap();
        // Tails run out past each end, and the arrows point in at the extension lines.
        assert!(near(d.line[0], pos2(100.0 - TAIL, 80.0)));
        assert!(near(d.line[1], pos2(110.0 + TAIL, 80.0)));
        assert!(near(d.arrows[0].1.to_pos2(), pos2(1.0, 0.0)));
        assert!(near(d.arrows[1].1.to_pos2(), pos2(-1.0, 0.0)));
        // The number is past the right-hand tail, clear of it.
        let reach = 30.0 / 2.0 + PAD;
        assert!(near(d.number, pos2(110.0 + TAIL + reach + PAD, 80.0)));
    }

    #[test]
    fn a_number_too_wide_for_its_line_goes_past_the_end() {
        // Room for both arrows, not for "1 1/16 in" between them.
        let (a, b) = (pos2(0.0, 0.0), pos2(40.0, 0.0));
        let d = lay_out(a, b, vec2(0.0, 1.0), vec2(0.0, 1.0), OFF, vec2(60.0, 12.0)).unwrap();
        assert_eq!(d.line, [pos2(0.0, 20.0), pos2(40.0, 20.0)]);
        assert!(d.number.x > 40.0 + 30.0, "{:?}", d.number);
    }

    #[test]
    fn a_dimension_between_the_points_has_no_extension_lines() {
        // A circle's width across it: the arrows touch the rim.
        let (a, b) = (pos2(50.0, 50.0), pos2(150.0, 50.0));
        let d = lay_out(a, b, Vec2::ZERO, Vec2::ZERO, 0.0, vec2(40.0, 12.0)).unwrap();
        assert!(d.extensions.is_empty());
        assert_eq!(d.line, [a, b]);
        assert_eq!((d.arrows[0].0, d.arrows[1].0), (a, b));
    }

    #[test]
    fn a_vertical_line_measures_its_number_by_height() {
        // Up the right side of a part: the number reads across the screen, so it needs only its
        // height along the line and fits on a line much shorter than its width.
        let (a, b) = (pos2(200.0, 300.0), pos2(200.0, 250.0));
        let right = vec2(1.0, 0.0);
        let d = lay_out(a, b, right, right, OFF, vec2(80.0, 12.0)).unwrap();
        assert!(near(d.number, pos2(220.0, 275.0)));
    }

    #[test]
    fn ends_on_top_of_each_other_are_no_dimension() {
        let a = pos2(10.0, 10.0);
        assert_eq!(
            lay_out(a, a, Vec2::ZERO, Vec2::ZERO, 0.0, vec2(10.0, 10.0)),
            None
        );
        let nan = pos2(f32::NAN, 0.0);
        assert_eq!(
            lay_out(a, nan, Vec2::ZERO, Vec2::ZERO, 0.0, vec2(10.0, 10.0)),
            None
        );
    }

    #[test]
    fn outward_is_away_from_the_middle() {
        let (a, b) = (pos2(0.0, 100.0), pos2(100.0, 100.0));
        assert!(near(
            outward(a, b, pos2(50.0, 50.0)).to_pos2(),
            pos2(0.0, 1.0)
        ));
        assert!(near(
            outward(a, b, pos2(50.0, 150.0)).to_pos2(),
            pos2(0.0, -1.0)
        ));
    }

    #[test]
    fn a_leader_touches_its_point_and_carries_the_note_to_the_right() {
        let tip = pos2(100.0, 100.0);
        let l = lay_out_leader(tip);
        assert_eq!(l.leg, [tip, pos2(116.0, 84.0)]);
        assert_eq!(l.shoulder, [pos2(116.0, 84.0), pos2(124.0, 84.0)]);
        // The arrow points down the leg at the point.
        assert_eq!(l.arrow.0, tip);
        let way = l.arrow.1;
        assert!((way.x + way.y.abs()).abs() < 1e-4 && way.y > 0.0, "{way:?}");
        assert!(l.note.x > 124.0 && (l.note.y - 84.0).abs() < 1e-4);
    }
}
