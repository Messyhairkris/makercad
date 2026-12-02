//! Icons drawn by the Crew from doc 18, rendered at runtime from their SVG.
//!
//! Each icon is drawn in ink only (doc 19 S3.10), whatever colours the Crew drew it in (doc 18's
//! roles): every line is the look's ink, a paper fill is the look's surface, and a coloured fill
//! is a wash of ink, faint for a material or a tint, strong for the part the icon is about. So an
//! icon reads by its shape and its darkness, never its hue, and on the Night Workshop look the
//! ink turns light. The SVGs are kept as drawn. Icons are rasterised once per (id, look, size)
//! and kept as textures. An id with no SVG (or one that fails to render)
//! returns `None`, and the caller draws its painted stand-in, so the app never depends on an
//! icon being present.

use std::collections::HashMap;

use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};

use crate::icon_data::SVGS;
use crate::theme::Look;

/// The Crew's ink and paper (doc 18), drawn as the look's ink and surface.
const CREW_INK: &str = "2B2A4C";
const CREW_PAPER: &str = "FFFDF7";

/// How much ink a fill of the Crew's other colours becomes: a material (tan) and a tint (light
/// blue) are faint washes; any other colour marks the part the icon is about, a strong one.
const WASHES: &[(&str, &str)] = &[("E8C9A8", "0.18"), ("CFE3FA", "0.08")];
const STRONG: &str = "0.5";

/// Rendered icons.
#[derive(Default)]
pub struct Icons {
    cache: HashMap<(String, Look, u32), Option<TextureHandle>>,
}

impl Icons {
    /// Whether an SVG exists for `id`.
    pub fn has(id: &str) -> bool {
        SVGS.iter().any(|(i, _)| *i == id)
    }

    /// The icon `id` for `look` at `px` physical pixels, rendering it the first time.
    pub fn get(&mut self, ctx: &Context, id: &str, look: Look, px: u32) -> Option<TextureHandle> {
        let key = (id.to_string(), look, px);
        if let Some(t) = self.cache.get(&key) {
            return t.clone();
        }
        let texture = SVGS
            .iter()
            .find(|(i, _)| *i == id)
            .and_then(|(_, svg)| render(&recolour(svg, look), px))
            .map(|image| {
                ctx.load_texture(
                    format!("icon:{id}:{}:{px}", look.key()),
                    image,
                    TextureOptions::LINEAR,
                )
            });
        self.cache.insert(key, texture.clone());
        texture
    }
}

/// `svg` in `look`'s ink and surface only (S3.10).
pub fn recolour(svg: &str, look: Look) -> String {
    let p = look.palette();
    ink_only(svg, &hex(p.ink), &hex(p.panel))
}

/// A colour as `#RRGGBB`.
fn hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// `svg` with every `stroke="#…"` in `ink`, and every `fill="#…"` in `paper` (the Crew's paper),
/// `ink` (their ink) or a wash of `ink` ([`WASHES`], else [`STRONG`]). `fill="none"` is left alone.
pub fn ink_only(svg: &str, ink: &str, paper: &str) -> String {
    let mut out = String::with_capacity(svg.len() + 128);
    let mut rest = svg;
    loop {
        let next = ["fill=\"#", "stroke=\"#"]
            .into_iter()
            .filter_map(|key| rest.find(key).map(|i| (i, key)))
            .min_by_key(|&(i, _)| i);
        let Some((i, key)) = next else {
            out.push_str(rest);
            return out;
        };
        let start = i + key.len();
        let Some(len) = rest[start..].find('"') else {
            out.push_str(rest);
            return out;
        };
        let colour = rest[start..start + len].to_ascii_uppercase();
        out.push_str(&rest[..i]);
        if key.starts_with("stroke") {
            out.push_str(&format!("stroke=\"{ink}\""));
        } else if colour == CREW_PAPER {
            out.push_str(&format!("fill=\"{paper}\""));
        } else if colour == CREW_INK {
            out.push_str(&format!("fill=\"{ink}\""));
        } else {
            let wash = WASHES
                .iter()
                .find(|(c, _)| *c == colour)
                .map_or(STRONG, |(_, w)| *w);
            out.push_str(&format!("fill=\"{ink}\" fill-opacity=\"{wash}\""));
        }
        rest = &rest[start + len + 1..];
    }
}

/// Rasterises a 64 x 64 viewBox SVG to `px` x `px`.
pub fn render(svg: &str, px: u32) -> Option<ColorImage> {
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(svg.as_bytes(), &options).ok()?;
    let size = tree.size();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px.max(1), px.max(1))?;
    let transform = resvg::tiny_skia::Transform::from_scale(
        px as f32 / size.width().max(1.0),
        px as f32 / size.height().max(1.0),
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let side = usize::try_from(px.max(1)).ok()?;
    Some(ColorImage::from_rgba_premultiplied(
        [side, side],
        pixmap.data(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="8" y="8" width="48" height="48" fill="#FFFDF7" stroke="#2B2A4C" stroke-width="4"/></svg>"##;

    /// The look's ink and surface take the place of the Crew's: on paper in a light look, light
    /// on dark on Night Workshop.
    #[test]
    fn an_icon_is_drawn_in_the_looks_ink_and_surface() {
        let day = recolour(SVG, Look::Daydream);
        let p = Look::Daydream.palette();
        assert!(day.contains(&format!("fill=\"{}\"", hex(p.panel))), "{day}");
        assert!(day.contains(&format!("stroke=\"{}\"", hex(p.ink))), "{day}");
        let night = recolour(SVG, Look::NightWorkshop);
        let p = Look::NightWorkshop.palette();
        assert!(
            night.contains(&format!("fill=\"{}\"", hex(p.panel))),
            "{night}"
        );
        assert!(
            night.contains(&format!("stroke=\"{}\"", hex(p.ink))),
            "{night}"
        );
    }

    /// S3.10, no colour except ink: a coloured line is ink, a material's or a tint's fill a faint
    /// wash of ink, the coloured part an icon is about a strong one, and "none" stays none.
    #[test]
    fn colours_become_ink_and_washes_of_ink() {
        let svg = r##"<svg><line stroke="#FF8A7A"/><rect fill="#e8c9a8" stroke="#2B2A4C"/><rect fill="#CFE3FA"/><rect fill="#FF8A7A"/><path fill="none"/></svg>"##;
        assert_eq!(
            ink_only(svg, "#111111", "#EEEEEE"),
            r##"<svg><line stroke="#111111"/><rect fill="#111111" fill-opacity="0.18" stroke="#111111"/><rect fill="#111111" fill-opacity="0.08"/><rect fill="#111111" fill-opacity="0.5"/><path fill="none"/></svg>"##
        );
    }

    /// Every icon the app ships renders in every look with no colour but the look's ink and
    /// surface (S3.10).
    #[test]
    fn every_shipped_icon_is_ink_only_in_every_look() {
        for look in Look::ALL {
            let p = look.palette();
            let (ink, paper) = (hex(p.ink), hex(p.panel));
            for (id, svg) in SVGS {
                let drawn = recolour(svg, look);
                assert!(
                    render(&drawn, 24).is_some(),
                    "{id} does not render in {look:?}"
                );
                let mut rest = drawn.as_str();
                while let Some(i) = rest.find('#') {
                    let colour = &rest[i..(i + 7).min(rest.len())];
                    assert!(
                        colour == ink || colour == paper,
                        "{id} has {colour} in {look:?}"
                    );
                    rest = &rest[i + 1..];
                }
            }
        }
    }

    #[test]
    fn an_svg_renders_to_the_asked_size() {
        let image = render(SVG, 32).expect("renders");
        assert_eq!(image.size, [32, 32]);
        // The middle is paper, the edge of the square is ink.
        let at = |x: usize, y: usize| image.pixels[y * 32 + x];
        assert!(at(16, 16).r() > 200, "{:?}", at(16, 16));
        assert!(at(4, 16).r() < 100, "{:?}", at(4, 16));
    }

    #[test]
    fn junk_does_not_render_and_does_not_crash() {
        assert!(render("<svg", 16).is_none());
        assert!(render("", 16).is_none());
    }
}
