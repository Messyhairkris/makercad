//! The view cube (doc 19 section 3): a small cube in the canvas's top right corner that turns with
//! the view, the way Fusion's does. A click on a face looks straight at that side; a click near an
//! edge or a corner looks from between the sides it joins, 26 directions in all. Dragging on it
//! turns the view like a drag anywhere else on the canvas.
//!
//! The camera maths is SolidCraft's (`solidcraft_viewport::Camera`, MIT OR Apache-2.0). The cube
//! itself is drawn here, in MakerCAD's own paper and ink: SolidCraft's view compass is brand
//! material (docs/p0-brand-map.md) and is neither linked nor copied.

use egui::{pos2, vec2, Align2, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui};
use solidcraft_viewport::Camera;

use crate::theme::{self, Palette};

/// The cube's square on the canvas, in points.
pub const SIZE: f32 = 96.0;
/// Half an edge of the cube on screen, in points: its corners stay inside [`SIZE`] at any angle.
const HALF: f64 = 24.0;
/// How far in from an edge, as a share of the half edge, a pick still counts as the edge.
const EDGE_BAND: f64 = 0.4;

/// A direction from the design toward the eye, one step on each world axis (x right, y back,
/// z up): a face has one non-zero step, an edge two, a corner three.
pub type Dir = [i8; 3];

/// The six faces: outward normal and the two axes across it.
const FACES: [(Dir, Dir, Dir); 6] = [
    ([0, -1, 0], [1, 0, 0], [0, 0, 1]),
    ([0, 1, 0], [1, 0, 0], [0, 0, 1]),
    ([1, 0, 0], [0, 1, 0], [0, 0, 1]),
    ([-1, 0, 0], [0, 1, 0], [0, 0, 1]),
    ([0, 0, 1], [1, 0, 0], [0, 1, 0]),
    ([0, 0, -1], [1, 0, 0], [0, 1, 0]),
];

/// The cube's square in `canvas`: its top right corner, 12 points in.
pub fn rect(canvas: Rect) -> Rect {
    Rect::from_min_size(
        pos2(canvas.right() - SIZE - 12.0, canvas.top() + 12.0),
        vec2(SIZE, SIZE),
    )
}

/// The side's name as a person says it: "Top", "Front right", "Top front right".
pub fn name(dir: Dir) -> String {
    let mut words = Vec::new();
    match dir[2] {
        1 => words.push("top"),
        -1 => words.push("bottom"),
        _ => {}
    }
    match dir[1] {
        -1 => words.push("front"),
        1 => words.push("back"),
        _ => {}
    }
    match dir[0] {
        1 => words.push("right"),
        -1 => words.push("left"),
        _ => {}
    }
    let mut s = words.join(" ");
    if let Some(first) = s.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    s
}

/// The direction as a world vector (from the design toward the eye), for `Camera::looking_from`.
pub fn vector(dir: Dir) -> (f64, f64, f64) {
    (f64::from(dir[0]), f64::from(dir[1]), f64::from(dir[2]))
}

fn dot(a: (f64, f64, f64), b: (f64, f64, f64)) -> f64 {
    a.0 * b.0 + a.1 * b.1 + a.2 * b.2
}

/// The camera's right, up and back axes as plain tuples.
fn axes(camera: &Camera) -> [(f64, f64, f64); 3] {
    let (r, u, b) = camera.basis();
    [(r.x, r.y, r.z), (u.x, u.y, u.z), (b.x, b.y, b.z)]
}

/// Where a point of the unit cube shows, around `centre`.
fn project(ax: &[(f64, f64, f64); 3], centre: Pos2, p: (f64, f64, f64)) -> Pos2 {
    pos2(
        centre.x + (dot(p, ax[0]) * HALF) as f32,
        centre.y - (dot(p, ax[1]) * HALF) as f32,
    )
}

/// The point on a face at (s, t) across its two axes, each in [-1, 1].
fn on_face(face: &(Dir, Dir, Dir), s: f64, t: f64) -> (f64, f64, f64) {
    let (n, a, b) = (vector(face.0), vector(face.1), vector(face.2));
    (
        n.0 + a.0 * s + b.0 * t,
        n.1 + a.1 * s + b.1 * t,
        n.2 + a.2 * s + b.2 * t,
    )
}

/// Which third of a face's axis `s` falls in: -1, 0 or 1.
fn band(s: f64) -> i8 {
    if s > 1.0 - EDGE_BAND {
        1
    } else if s < -(1.0 - EDGE_BAND) {
        -1
    } else {
        0
    }
}

/// The direction a pick at (s, t) on a face means: the face, or the edge or corner it is near.
fn region(face: &(Dir, Dir, Dir), s: f64, t: f64) -> Dir {
    let (bs, bt) = (band(s), band(t));
    let (n, a, b) = face;
    [0, 1, 2].map(|i| n[i] + a[i] * bs + b[i] * bt)
}

/// The faces turned toward the viewer, nearest last.
fn visible(ax: &[(f64, f64, f64); 3]) -> Vec<&'static (Dir, Dir, Dir)> {
    let mut faces: Vec<_> = FACES
        .iter()
        .filter(|f| dot(vector(f.0), ax[2]) > 1e-3)
        .collect();
    faces.sort_by(|a, b| dot(vector(a.0), ax[2]).total_cmp(&dot(vector(b.0), ax[2])));
    faces
}

/// The direction under `at` on the cube drawn around `centre`, if it is on the cube.
pub fn pick(camera: &Camera, centre: Pos2, at: Pos2) -> Option<Dir> {
    let ax = axes(camera);
    let q = (
        f64::from(at.x - centre.x) / HALF,
        -f64::from(at.y - centre.y) / HALF,
    );
    // Nearest face first: in a parallel view the visible faces of a box never overlap anyway.
    for face in visible(&ax).into_iter().rev() {
        let screen = |v: (f64, f64, f64)| (dot(v, ax[0]), dot(v, ax[1]));
        let (n, a, b) = (
            screen(vector(face.0)),
            screen(vector(face.1)),
            screen(vector(face.2)),
        );
        // q = n + s a + t b, solved for s and t.
        let det = a.0 * b.1 - a.1 * b.0;
        if det.abs() < 1e-9 {
            continue;
        }
        let (x, y) = (q.0 - n.0, q.1 - n.1);
        let s = (x * b.1 - y * b.0) / det;
        let t = (a.0 * y - a.1 * x) / det;
        if s.abs() <= 1.0 + 1e-9 && t.abs() <= 1.0 + 1e-9 {
            return Some(region(face, s, t));
        }
    }
    None
}

/// Draws the cube over `canvas` for `camera` and returns the direction clicked, if any.
pub fn show(ui: &mut Ui, camera: &Camera, canvas: Rect, palette: &Palette) -> Option<Dir> {
    let area = rect(canvas);
    let centre = area.center();
    let response = ui.interact(area, ui.scope_id().with("view-cube"), Sense::click());
    let hovered = response.hover_pos().and_then(|at| pick(camera, centre, at));
    let painter = ui.painter_at(canvas);
    let ax = axes(camera);
    let cuts = [-1.0, -(1.0 - EDGE_BAND), 1.0 - EDGE_BAND, 1.0];
    for face in visible(&ax) {
        let corners: Vec<Pos2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|&(s, t)| project(&ax, centre, on_face(face, s, t)))
            .collect();
        painter.add(Shape::convex_polygon(
            corners.clone(),
            palette.panel,
            Stroke::NONE,
        ));
        // The part of the face under the pointer, in the selected state's paper (S3: the one
        // accent is kept for the screen's main action).
        if let Some(h) = hovered {
            for i in 0..3 {
                for j in 0..3 {
                    let (s, t) = ((cuts[i] + cuts[i + 1]) / 2.0, (cuts[j] + cuts[j + 1]) / 2.0);
                    if region(face, s, t) == h {
                        let quad = [
                            (cuts[i], cuts[j]),
                            (cuts[i + 1], cuts[j]),
                            (cuts[i + 1], cuts[j + 1]),
                            (cuts[i], cuts[j + 1]),
                        ]
                        .iter()
                        .map(|&(s, t)| project(&ax, centre, on_face(face, s, t)))
                        .collect();
                        painter.add(Shape::convex_polygon(quad, palette.chip, Stroke::NONE));
                    }
                }
            }
        }
        painter.add(Shape::closed_line(
            corners,
            Stroke::new(theme::line::EDGE, palette.ink),
        ));
        // A face seen nearly edge-on is too thin to label.
        if dot(vector(face.0), ax[2]) > 0.35 {
            painter.text(
                project(&ax, centre, vector(face.0)),
                Align2::CENTER_CENTER,
                name(face.0),
                FontId::proportional(theme::size::LABEL),
                palette.ink,
            );
        }
    }
    let response = match hovered {
        Some(h) => response.on_hover_text(format!("Look from the {}", name(h).to_lowercase())),
        None => response,
    };
    if response.clicked() {
        return response
            .interact_pointer_pos()
            .and_then(|at| pick(camera, centre, at));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_viewport::StandardView;

    fn camera(view: StandardView) -> Camera {
        let mut c = Camera::default();
        c.set_view(view);
        c
    }

    #[test]
    fn the_sides_are_named_the_way_a_person_says_them() {
        assert_eq!(name([0, 0, 1]), "Top");
        assert_eq!(name([1, -1, 0]), "Front right");
        assert_eq!(name([-1, 1, 1]), "Top back left");
        assert_eq!(name([0, -1, -1]), "Bottom front");
    }

    #[test]
    fn looking_from_the_front_the_middle_of_the_cube_is_the_front() {
        let c = camera(StandardView::Front);
        let centre = pos2(100.0, 100.0);
        assert_eq!(pick(&c, centre, centre), Some([0, -1, 0]));
        // Near the top of the front face is the edge between front and top.
        let near_top = pos2(100.0, 100.0 - (HALF as f32) * 0.9);
        assert_eq!(pick(&c, centre, near_top), Some([0, -1, 1]));
        // Its top right corner is the top front right corner.
        let corner = pos2(100.0 + HALF as f32 * 0.9, 100.0 - HALF as f32 * 0.9);
        assert_eq!(pick(&c, centre, corner), Some([1, -1, 1]));
        // Off the cube is nothing.
        assert_eq!(
            pick(&c, centre, pos2(100.0 + HALF as f32 * 1.5, 100.0)),
            None
        );
    }

    #[test]
    fn from_the_corner_view_the_three_near_faces_can_be_picked() {
        let c = camera(StandardView::Iso);
        let centre = pos2(0.0, 0.0);
        let ax = axes(&c);
        for face in [[0, -1, 0], [1, 0, 0], [0, 0, 1]] {
            let at = project(&ax, centre, vector(face));
            assert_eq!(pick(&c, centre, at), Some(face), "{}", name(face));
        }
        // The corner the iso view looks from sits in the middle of the cube.
        assert_eq!(pick(&c, centre, centre), Some([1, -1, 1]));
    }

    #[test]
    fn every_direction_a_pick_gives_turns_the_camera_to_look_from_there() {
        let c = camera(StandardView::Iso);
        for face in &FACES {
            for (s, t) in [(0.0, 0.0), (0.9, 0.0), (0.9, 0.9), (-0.9, -0.9)] {
                let d = region(face, s, t);
                let v = vector(d);
                let len = dot(v, v).sqrt();
                let turned = c.looking_from(solidcore_record::Vec3::new(v.0, v.1, v.2));
                let b = turned.back();
                let along = (b.x * v.0 + b.y * v.1 + b.z * v.2) / len;
                assert!(along > 0.999, "{}: {along}", name(d));
            }
        }
    }
}
