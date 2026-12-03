//! The cut list on paper (doc 14 P3's cut diagrams; doc 08 §8.3): Stock & Cut's plan as a PDF to
//! print and take to the bench.
//!
//! - **The page** is A4 in a metric project and US Letter in an inch one, 15 mm margins, as many
//!   pages as it takes, each numbered at its foot.
//! - **What is on it**, in order: the project's name and the day; the saw and the keepers; the
//!   meter's lines; every board and sheet to scale, numbered as on the screen, each part named on
//!   it, an offcut worth keeping shaded and marked "keep" with its length, waste hatched; the parts
//!   with their sizes and what each is cut from; and what to buy, with about what it costs.
//! - **Words** are in the project's measuring system, set in the PDF's own Helvetica (numbers in
//!   Courier, S3.8), so nothing is embedded; a character those fonts cannot show is a "?".
//! - **The same plan gives the same bytes**: no dates in the file, its content unpacked, so a
//!   golden copy can be compared byte for byte.

use pdf_writer::{Content, Name, Pdf, Rect, Ref, Str, TextStr};

use crate::money;
use crate::stock_cut::{Piece, Shape, StockCut};
use mk_units::system::System;

/// Points a millimetre.
const MM: f32 = 72.0 / 25.4;
/// The page's margin (points).
const MARGIN: f32 = 15.0 * MM;
/// How far a board's number stands left of it (points).
const NUMBER: f32 = 16.0;
/// The tallest a board is drawn (points): a long cut list still fits a page.
const BOARD_HEIGHT: f32 = 24.0;
/// The tallest a sheet is drawn (points).
const SHEET_HEIGHT: f32 = 240.0;

const BODY: Name<'static> = Name(b"F1");
const BOLD: Name<'static> = Name(b"F2");
const MONO: Name<'static> = Name(b"F3");

/// The paper a project in `system` prints on (points): A4, or US Letter.
pub fn page_size(system: System) -> (f32, f32) {
    match system {
        System::Metric => (595.28, 841.89),
        System::Imperial => (612.0, 792.0),
    }
}

/// `text` in the base fonts' WinAnsi bytes; a character they cannot show is "?".
pub fn winansi(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| match c {
            ' '..='~' => c as u8,
            '\u{2033}' => b'"',
            '\u{2032}' => b'\'',
            '\u{2018}' => 0x91,
            '\u{2019}' => 0x92,
            '\u{201c}' => 0x93,
            '\u{201d}' => 0x94,
            '\u{2013}' => 0x96,
            '\u{2014}' => 0x97,
            '\u{2026}' => 0x85,
            '\u{a0}'..='\u{ff}' => c as u32 as u8,
            _ => b'?',
        })
        .collect()
}

/// Helvetica's widths for ' ' to '~' (thousandths of the size), from its standard metrics.
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// How wide `text` is set at `size` (points): Courier's every character 0.6 of the size,
/// Helvetica's from its widths (Bold is near enough the same for fitting a name).
pub fn width(text: &str, size: f32, font: Name) -> f32 {
    let thousandths: u32 = winansi(text)
        .iter()
        .map(|&b| {
            if font == MONO {
                600
            } else if (32..=126).contains(&b) {
                u32::from(HELVETICA[usize::from(b - 32)])
            } else {
                556
            }
        })
        .sum();
    thousandths as f32 / 1000.0 * size
}

/// The pages being written, top to bottom.
struct Paper {
    size: (f32, f32),
    pages: Vec<Content>,
    /// Where the next line goes, down from the top (points, PDF's y is up).
    y: f32,
}

impl Paper {
    fn new(size: (f32, f32)) -> Self {
        Self {
            size,
            pages: vec![Content::new()],
            y: size.1 - MARGIN,
        }
    }

    /// The page being written.
    fn page(&mut self) -> &mut Content {
        self.pages.last_mut().expect("a page")
    }

    /// The width between the margins.
    fn wide(&self) -> f32 {
        self.size.0 - 2.0 * MARGIN
    }

    /// Room for `need` points more on this page, else a new page.
    fn room(&mut self, need: f32) {
        if self.y - need < MARGIN + 14.0 {
            self.pages.push(Content::new());
            self.y = self.size.1 - MARGIN;
        }
    }

    /// `text` in `font` at `size` with its baseline at (x, y).
    fn text_at(&mut self, font: Name, size: f32, x: f32, y: f32, text: &str) {
        let bytes = winansi(text);
        let page = self.page();
        page.begin_text();
        page.set_font(font, size);
        page.next_line(x, y);
        page.show(Str(&bytes));
        page.end_text();
    }

    /// A line of `text` under the last, at the left margin.
    fn line(&mut self, font: Name, size: f32, text: &str) {
        self.room(size * 1.5);
        self.y -= size * 1.4;
        let y = self.y;
        self.text_at(font, size, MARGIN, y, text);
    }

    /// `text` at the left margin, broken at spaces into lines that fit between the margins.
    fn wrapped(&mut self, font: Name, size: f32, text: &str) {
        let wide = self.wide();
        let mut line = String::new();
        for word in text.split_whitespace() {
            let next = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && width(&next, size, font) > wide {
                self.line(font, size, &line);
                line = word.to_string();
            } else {
                line = next;
            }
        }
        if !line.is_empty() {
            self.line(font, size, &line);
        }
    }

    /// Space before the next thing.
    fn gap(&mut self, points: f32) {
        self.y -= points;
    }
}

/// A rectangle, filled light grey (`fill`) or not, outlined in a hairline.
fn boxed(page: &mut Content, (x, y, w, h): (f32, f32, f32, f32), fill: Option<f32>) {
    page.set_line_width(0.5);
    page.set_stroke_gray(0.0);
    page.rect(x, y, w, h);
    match fill {
        Some(gray) => {
            page.set_fill_gray(gray);
            page.fill_nonzero_and_stroke();
            page.set_fill_gray(0.0);
        }
        None => {
            page.stroke();
        }
    }
}

/// Waste: thin diagonal lines across the rectangle, kept inside it.
fn hatched(page: &mut Content, (x, y, w, h): (f32, f32, f32, f32)) {
    page.save_state();
    page.rect(x, y, w, h);
    page.clip_nonzero();
    page.end_path();
    page.set_line_width(0.3);
    let mut at = x - h;
    while at < x + w {
        page.move_to(at, y);
        page.line_to(at + h, y + h);
        at += 4.0;
    }
    page.stroke();
    page.restore_state();
}

/// A part's name, set in the middle of its rectangle when it fits there.
fn name_in(paper: &mut Paper, (x, y, w, h): (f32, f32, f32, f32), name: &str) {
    let size = 7.0;
    let wide = width(name, size, BODY);
    if wide + 4.0 <= w && h >= size + 2.0 {
        paper.text_at(
            BODY,
            size,
            x + (w - wide) / 2.0,
            y + (h - size) / 2.0 + 1.5,
            name,
        );
    }
}

/// One board to scale, numbered `n`: its parts, its kept offcut or its waste.
fn board(paper: &mut Paper, cut: &StockCut, n: usize, piece: &Piece, scale: f32) {
    let h = (piece.width as f32 * scale).clamp(12.0, BOARD_HEIGHT);
    paper.room(h + 8.0);
    let y = paper.y - h - 4.0;
    let x = MARGIN + NUMBER;
    paper.text_at(MONO, 8.0, MARGIN, y + h / 2.0 - 3.0, &n.to_string());
    let length = piece.length as f32 * scale;
    boxed(paper.page(), (x, y, length, h), None);
    let mut end = 0.0_f64;
    for c in &piece.cuts {
        let at = (x + c.at as f32 * scale, y, c.length as f32 * scale, h);
        boxed(paper.page(), at, Some(0.86));
        name_in(paper, at, &c.part);
        end = end.max(c.at + c.length);
    }
    let rest = (x + end as f32 * scale, y, length - end as f32 * scale, h);
    if rest.2 > 1.0 {
        if piece.kept {
            boxed(paper.page(), rest, Some(0.95));
            let said = format!("keep {}", cut.rules.len(piece.offcut));
            name_in(paper, rest, &said);
        } else {
            hatched(paper.page(), rest);
        }
    }
    paper.y = y - 4.0;
}

/// One sheet to scale, numbered `n`, its parts where they are cut from it, and each offcut worth
/// keeping shaded and marked "keep" with its sides.
fn sheet(paper: &mut Paper, cut: &StockCut, n: usize, piece: &Piece) {
    let scale = (paper.wide() - NUMBER) / piece.length as f32;
    let scale = scale.min(SHEET_HEIGHT / piece.width as f32);
    let h = piece.width as f32 * scale;
    paper.room(h + 10.0);
    let y = paper.y - h - 4.0;
    let x = MARGIN + NUMBER;
    paper.text_at(MONO, 8.0, MARGIN, y + h - 8.0, &n.to_string());
    boxed(paper.page(), (x, y, piece.length as f32 * scale, h), None);
    for k in &piece.spares {
        let top = y + h - k.across as f32 * scale;
        let at = (
            x + k.at as f32 * scale,
            top - k.width as f32 * scale,
            k.length as f32 * scale,
            k.width as f32 * scale,
        );
        boxed(paper.page(), at, Some(0.95));
        let said = format!("keep {}", cut.rules.sizes(&[k.width, k.length]));
        name_in(paper, at, &said);
    }
    for c in &piece.cuts {
        // Across the sheet runs down the page from its top edge.
        let top = y + h - c.across as f32 * scale;
        let at = (
            x + c.at as f32 * scale,
            top - c.width as f32 * scale,
            c.length as f32 * scale,
            c.width as f32 * scale,
        );
        boxed(paper.page(), at, Some(0.86));
        name_in(paper, at, &c.part);
    }
    paper.y = y - 6.0;
}

/// The cut list for `cut` as a PDF: `title` is the project's name, `day` the date it is printed.
pub fn cut_list_pdf(cut: &StockCut, title: &str, day: &str) -> Vec<u8> {
    let rules = &cut.rules;
    let mut paper = Paper::new(page_size(rules.system));
    paper.line(BOLD, 16.0, &format!("{title}: the cut list"));
    let saw = match &cut.saw {
        Some(saw) => format!(
            "cut with {}, about {} a cut",
            saw.label,
            rules.len(saw.kerf_mm)
        ),
        None => format!(
            "cut with a typical blade, {} a cut",
            rules.len(rules.kerf_mm)
        ),
    };
    paper.line(
        BODY,
        9.0,
        &format!(
            "{day} \u{b7} {saw} \u{b7} offcuts of {} or more are kept",
            rules.len(rules.usable_mm)
        ),
    );
    if cut.copies > 1 {
        paper.line(
            BODY,
            9.0,
            &format!("Making {}: every part is cut that many times.", cut.copies),
        );
    }
    for line in cut.plan.meter(&cut.sources) {
        paper.line(BODY, 9.0, &line);
    }
    paper.gap(6.0);
    for u in &cut.plan.uses {
        let Some(source) = cut.sources.get(u.source) else {
            continue;
        };
        if u.pieces.is_empty() {
            continue;
        }
        paper.gap(4.0);
        paper.line(
            BOLD,
            11.0,
            &format!("{}: {} of {}", source.one(rules), u.pieces.len(), u.of),
        );
        paper.gap(2.0);
        match source.shape {
            Shape::Board { length, .. } => {
                let scale = (paper.wide() - NUMBER) / length as f32;
                for (i, piece) in u.pieces.iter().enumerate() {
                    board(&mut paper, cut, i + 1, piece, scale);
                }
            }
            Shape::Sheet { .. } => {
                for (i, piece) in u.pieces.iter().enumerate() {
                    sheet(&mut paper, cut, i + 1, piece);
                }
            }
        }
    }
    paper.gap(8.0);
    paper.line(BOLD, 11.0, "The parts");
    let columns = [MARGIN, MARGIN + 150.0, MARGIN + 290.0];
    for (part, from) in cut.plan.parts.iter().zip(&cut.plan.from) {
        paper.room(13.0);
        paper.y -= 12.0;
        let y = paper.y;
        let whence = from
            .and_then(|i| cut.sources.get(i))
            .map_or("to buy".to_string(), |s| s.one(rules));
        paper.text_at(BODY, 9.0, columns[0], y, &part.name);
        paper.text_at(MONO, 8.0, columns[1], y, &rules.sizes(&part.size));
        paper.text_at(BODY, 9.0, columns[2], y, &whence);
    }
    if !cut.plan.buy.is_empty() {
        paper.gap(8.0);
        paper.line(BOLD, 11.0, "To buy");
        for b in &cut.plan.buy {
            let each = b
                .each
                .as_ref()
                .map(|m| format!(", about {} each", money::say(m.amount, &m.currency)))
                .unwrap_or_default();
            paper.line(
                BODY,
                9.0,
                &format!(
                    "{} \u{d7} {}{each}: for {}",
                    b.qty,
                    b.what,
                    b.parts.join(", ")
                ),
            );
        }
    }
    // The joints' hardware, and how it goes together (doc 21 §21.4), when there are joints.
    let hardware = crate::stock_cut::hardware_lines(&cut.hardware, cut.copies);
    if !hardware.is_empty() {
        paper.gap(8.0);
        paper.line(BOLD, 11.0, "For the joints");
        for line in &hardware {
            paper.line(BODY, 9.0, line);
        }
    }
    if !cut.joints.is_empty() {
        paper.gap(8.0);
        paper.line(BOLD, 11.0, "How it goes together");
        for joint in &cut.joints {
            paper.gap(4.0);
            paper.line(BOLD, 9.5, &joint.title);
            for (i, words) in joint.words.iter().enumerate() {
                paper.wrapped(BODY, 9.0, &format!("{}. {words}", i + 1));
            }
        }
    }
    write(paper, title)
}

/// The pages as one PDF document, each numbered at its foot.
fn write(mut paper: Paper, title: &str) -> Vec<u8> {
    let count = paper.pages.len();
    let (w, h) = paper.size;
    for i in 0..count {
        let foot = format!("{title} \u{b7} page {} of {count}", i + 1);
        let at = w - MARGIN - width(&foot, 7.0, BODY);
        let page = &mut paper.pages[i];
        let bytes = winansi(&foot);
        page.begin_text();
        page.set_font(BODY, 7.0);
        page.next_line(at, MARGIN - 4.0);
        page.show(Str(&bytes));
        page.end_text();
    }
    let mut pdf = Pdf::new();
    let catalog = Ref::new(1);
    let tree = Ref::new(2);
    let info = Ref::new(3);
    let fonts = [
        (BODY, Ref::new(4), Name(b"Helvetica")),
        (BOLD, Ref::new(5), Name(b"Helvetica-Bold")),
        (MONO, Ref::new(6), Name(b"Courier")),
    ];
    let first = 7;
    let pages: Vec<(Ref, Ref)> = (0..count)
        .map(|i| {
            let k = first + 2 * i as i32;
            (Ref::new(k), Ref::new(k + 1))
        })
        .collect();
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree)
        .kids(pages.iter().map(|(page, _)| *page))
        .count(count as i32);
    pdf.document_info(info)
        .title(TextStr(title))
        .producer(TextStr("MakerCAD"));
    for (_, id, base) in fonts {
        pdf.type1_font(id)
            .base_font(base)
            .encoding_predefined(Name(b"WinAnsiEncoding"));
    }
    for ((page_id, content_id), content) in pages.iter().zip(paper.pages) {
        let mut page = pdf.page(*page_id);
        page.media_box(Rect::new(0.0, 0.0, w, h));
        page.parent(tree);
        page.contents(*content_id);
        let mut resources = page.resources();
        let mut named = resources.fonts();
        for (name, id, _) in fonts {
            named.pair(name, id);
        }
        drop(named);
        drop(resources);
        drop(page);
        let data = content.finish();
        pdf.stream(*content_id, data.as_slice());
    }
    pdf.finish()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::stock_cut::{Part, Rules, Source, StockCut};

    const IN: f64 = 25.4;

    /// Doc 08 §8.4's frame: 4 posts 33 in, 8 rails 15 in, 6 side rails 12 in, all 2x4.
    fn frame() -> StockCut {
        let mut parts = Vec::new();
        for (name, n, inches) in [("Post", 4, 33.0), ("Rail", 8, 15.0), ("Side rail", 6, 12.0)] {
            for i in 1..=n {
                parts.push(Part {
                    name: format!("{name} {i}"),
                    size: [38.1, 88.9, inches * IN],
                    material: "Pine".into(),
                });
            }
        }
        let rack = vec![Source {
            key: "w1".into(),
            kind_name: "Pine".into(),
            material: "pine".into(),
            shape: Shape::Board {
                section: (38.1, 88.9),
                length: 36.0 * IN,
            },
            qty: 15,
            workshop: true,
            price: None,
        }];
        let rules = Rules::for_system(System::Imperial);
        StockCut::new(1, parts, rack, BTreeMap::new(), None, rules)
    }

    #[test]
    fn words_are_set_in_the_base_fonts_own_bytes() {
        assert_eq!(
            winansi("1 1/2\u{2033} \u{d7} 3\u{bd} \u{b7} \u{201c}ok\u{201d} \u{2192}"),
            b"1 1/2\" \xd7 3\xbd \xb7 \x93ok\x94 ?".to_vec()
        );
        assert!((width("Post 1", 10.0, BODY) - 28.35).abs() < 0.01);
        assert!((width("Post 1", 10.0, MONO) - 36.0).abs() < 0.01);
    }

    /// With a joint, the cut list prints its hardware and how it goes together, each step's
    /// words broken into lines that fit between the margins.
    #[test]
    fn the_cut_list_says_how_the_joints_go_together() {
        let mut cut = frame();
        cut.hardware = vec![("Dowel (3/8\" \u{d7} 1 1/4\")".to_string(), 3)];
        cut.joints = vec![crate::design::JointNote {
            step: "Dowel (3/8\" \u{d7} 1 1/4\")".into(),
            title: "Dowels from Rail 1 into Post 1".into(),
            words: vec![
                "Mark 3 places on Rail 1's end, centred on its 1 1/2\" thickness, at 1\", \
                 1 3/4\" and 2 1/2\" from its front, and then a good many more words so that \
                 this step cannot fit on one line of the page and has to be broken."
                    .into(),
                "Glue 3 dowels in.".into(),
            ],
        }];
        let pdf = cut_list_pdf(&cut, "Dresser frame", "2026-12-02");
        let text = String::from_utf8_lossy(&pdf);
        // A line is on the page as a string of its own: written as it is, or, when it holds a
        // byte past ASCII (the "×"), in hex.
        let upper = text.to_uppercase();
        let on_it = |line: &str| {
            let bytes = winansi(line);
            let plain = [&b"("[..], &bytes, &b")"[..]].concat();
            let hex: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
            pdf.windows(plain.len()).any(|w| w == plain.as_slice())
                || upper.contains(&format!("<{hex}>"))
        };
        for line in [
            "For the joints",
            "3 dowels, 3/8\" \u{d7} 1 1/4\"",
            "How it goes together",
            "Dowels from Rail 1 into Post 1",
            "2. Glue 3 dowels in.",
        ] {
            assert!(on_it(line), "{line} is not on it");
        }
        assert!(
            text.contains("(1. Mark 3 places"),
            "the first step starts a line"
        );
        let whole = winansi(&format!("(1. {})", cut.joints[0].words[0]));
        assert!(
            !pdf.windows(whole.len()).any(|w| w == whole.as_slice()),
            "the long step is broken into lines"
        );
        assert!(
            text.contains("be broken.)"),
            "and its last words end a line"
        );
    }

    /// The frame's cut list: one Letter page in an inch project, every board numbered with its
    /// parts named on it, the three 11 3/4 in offcuts marked "keep", the parts listed, nothing to
    /// buy, and the same bytes every time (no dates). The golden copy is
    /// `tests/golden/frame-cut-list.pdf`; `MAKERCAD_GOLDEN=write` writes it again.
    #[test]
    fn the_frames_cut_list_is_the_golden_one() {
        let cut = frame();
        let pdf = cut_list_pdf(&cut, "Dresser frame", "2026-12-02");
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-"), "{}", &text[..8]);
        assert!(text.contains("/MediaBox [0 0 612 792]"), "Letter");
        assert!(text.contains("/Count 1"), "one page");
        for word in [
            "(Dresser frame: the cut list)",
            "(pine: 11 of 15 boards, waste 9%)",
            "(Post 1)",
            "(Side rail 6)",
            "(keep 11 3/4\")",
            "(The parts)",
            "(11)",
        ] {
            assert!(text.contains(word), "{word} is not on it");
        }
        assert!(!text.contains("(To buy)"), "nothing to buy");
        assert_eq!(text.matches("(keep ").count(), 3, "three offcuts kept");
        assert_eq!(pdf, cut_list_pdf(&cut, "Dresser frame", "2026-12-02"));
        let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden/frame-cut-list.pdf");
        if std::env::var("MAKERCAD_GOLDEN").as_deref() == Ok("write") {
            std::fs::create_dir_all(golden.parent().expect("a folder")).expect("a folder");
            std::fs::write(&golden, &pdf).expect("written");
        }
        let kept = std::fs::read(&golden).expect("the golden copy");
        assert!(
            kept == pdf,
            "the cut list changed: look at it, then MAKERCAD_GOLDEN=write"
        );
    }
}
