//! Contract tests for mk_inventory::sheet_sides, written by Gordon as a PA (the Crew) from
//! crew/contracts/mk_sheet_sides.md. They were the hidden tests of campaign mk-core-37.

//! Hidden tests for MakerCAD's sheet_sides.rs, judged against the contract.

// Crew-written tests: a helper that builds a whole `Finding` takes one argument per
// field, and worked rows print constants to the contract's digits; neither matters in a
// test.
#![allow(clippy::too_many_arguments, clippy::approx_constant)]

use mk_inventory::sheet_sides::{find_sides, read_sides, write_sides, Sides};

fn sides(short_mm: f64, long_mm: f64) -> Sides {
    Sides { short_mm, long_mm }
}

fn close(actual: Sides, short_mm: f64, long_mm: f64) {
    let got_short = actual.short_mm;
    let got_long = actual.long_mm;
    assert!(
        (got_short - short_mm).abs() <= 1e-9,
        "short: got {got_short}, want {short_mm}"
    );
    assert!(
        (got_long - long_mm).abs() <= 1e-9,
        "long: got {got_long}, want {long_mm}"
    );
}

fn assert_read(text: &str, short_mm: f64, long_mm: f64) {
    match read_sides(text) {
        Some(actual) => close(actual, short_mm, long_mm),
        None => panic!("read_sides({text:?}) returned None"),
    }
}

fn assert_none(text: &str) {
    assert!(read_sides(text).is_none(), "read_sides({text:?}) was Some");
}

#[test]
fn a1_unicode_times_and_asterisk_become_x() {
    assert_read("2440 × 1220", 1220.0, 2440.0);
    assert_read("4*8", 1219.2, 2438.4);
}

#[test]
fn a1_prime_and_double_prime_become_foot_and_inch() {
    assert_read("24″ x 48″", 609.6, 1219.2);
    assert_read("2′ x 4′", 609.6, 1219.2);
}

#[test]
fn a1_ascii_lowercase() {
    assert_read("2440 X 1220 MM", 1220.0, 2440.0);
}

#[test]
fn a2_exactly_one_x() {
    assert_none("1220 x 2440 x 18");
    assert_none("4xx8");
    assert_none("3/4");
}

#[test]
fn a2_halves_must_not_be_empty() {
    assert_none("x 1220");
    assert_none("1220 x");
    assert_none("x");
    assert_none("");
}

#[test]
fn a3_plain_decimal() {
    assert_read("1.22 x 2.44 m", 1220.0, 2440.0);
    assert_read(".5 x 200 mm", 0.5, 200.0);
    assert_read("5. x 200 mm", 5.0, 200.0);
}

#[test]
fn a3_fraction() {
    assert_read("1/2 x 3/4 in", 12.7, 19.05);
}

#[test]
fn a3_mixed_number() {
    assert_read("1 1/2 x 3 1/2 in", 38.1, 88.9);
}

#[test]
fn a3_invalid_quantities_are_refused() {
    assert_none("1/0 x 2");
    assert_none("1/2/3 x 4");
    assert_none("-1 x 2");
    assert_none("1e3 x 2");
    assert_none("1.2.3 x 4");
}

#[test]
fn a4_unit_spellings_and_factors() {
    assert_read("1 x 2 inches", 25.4, 50.8);
    assert_read("1 x 2 inch", 25.4, 50.8);
    assert_read("1 x 2 in", 25.4, 50.8);
    assert_read("1 x 2\"", 25.4, 50.8);
    assert_read("1 x 2 feet", 304.8, 609.6);
    assert_read("1 x 2 foot", 304.8, 609.6);
    assert_read("1 x 2 ft", 304.8, 609.6);
    assert_read("1 x 2'", 304.8, 609.6);
    assert_read("1 x 200 cm", 10.0, 2000.0);
    assert_read("1 x 2 m", 1000.0, 2000.0);
    assert_read("1 x 2 mm", 1.0, 2.0);
}

#[test]
fn a4_unit_may_be_attached_or_spaced() {
    assert_read("1220x2440mm", 1220.0, 2440.0);
    assert_read("1.22x2.44m", 1220.0, 2440.0);
    assert_read("1x2in", 25.4, 50.8);
    assert_read("1x2'", 304.8, 609.6);
}

#[test]
fn a5_both_units_use_their_own() {
    assert_read("2500mm x 8ft", 2438.4, 2500.0);
}

#[test]
fn a5_one_unit_applies_to_both() {
    assert_read("2440 x 1220 mm", 1220.0, 2440.0);
    assert_read("4' x 8", 1219.2, 2438.4);
    assert_read("1/2\" x 12", 12.7, 304.8);
}

#[test]
fn a5_bare_whole_one_to_twelve_is_feet() {
    assert_read("4x8", 1219.2, 2438.4);
    assert_read("8x4", 1219.2, 2438.4);
    assert_read("1 x 12", 304.8, 3657.6);
}

#[test]
fn a5_bare_100_or_more_is_millimetres() {
    assert_read("2440 x 1220", 1220.0, 2440.0);
    assert_read("100 x 200", 100.0, 200.0);
}

#[test]
fn a5_bare_ambiguous_is_refused() {
    assert_none("24 x 48");
    assert_none("13 x 4");
    assert_none("99 x 100");
    assert_none("4.0 x 8");
}

#[test]
fn a6_shorter_side_first() {
    assert_read("2440 x 1220", 1220.0, 2440.0);
    assert_read("8x4", 1219.2, 2438.4);
}

#[test]
fn a6_zero_or_non_finite_is_refused() {
    assert_none("0 x 1220");
    assert_none("0 x 200 mm");
    assert_none("0.0 x 200 mm");
    let huge = "9".repeat(400);
    let text = format!("{huge} x {huge}");
    assert!(read_sides(&text).is_none());
}

#[test]
fn a7_finds_window_after_thickness_word() {
    let words = ["18mm", "birch", "ply", "2440", "x", "1220"];
    match find_sides(&words) {
        Some((found, range)) => {
            close(found, 1220.0, 2440.0);
            assert_eq!(range, 3..6);
        }
        None => panic!("find_sides missed the birch ply line"),
    }
}

#[test]
fn a7_ignores_a_lone_fraction() {
    let words = ["1/2\"", "mdf"];
    assert!(find_sides(&words).is_none());
}

#[test]
fn a7_finds_first_word_window() {
    let words = ["8x4", "osb"];
    match find_sides(&words) {
        Some((found, range)) => {
            close(found, 1219.2, 2438.4);
            assert_eq!(range, 0..1);
        }
        None => panic!("find_sides missed 8x4 osb"),
    }
}

#[test]
fn a7_longest_window_wins() {
    let words = ["1", "x", "2", "in"];
    match find_sides(&words) {
        Some((found, range)) => {
            close(found, 25.4, 50.8);
            assert_eq!(range, 0..4);
        }
        None => panic!("find_sides missed 1 x 2 in"),
    }
}

#[test]
fn a7_empty_words_find_nothing() {
    let empty: [&str; 0] = [];
    assert!(find_sides(&empty).is_none());
}

#[test]
fn a8_metric_rounds_down_to_whole_millimetres() {
    assert_eq!(write_sides(sides(280.0, 1876.8), true), "280 x 1876 mm");
    assert_eq!(write_sides(sides(280.9, 1876.1), true), "280 x 1876 mm");
}

#[test]
fn a9_inches_write_whole_fraction_and_mixed() {
    assert_eq!(write_sides(sides(280.0, 1876.8), false), "11 x 73 7/8 in");
    assert_eq!(write_sides(sides(20.0, 280.0), false), "3/4 x 11 in");
    assert_eq!(
        write_sides(sides(281.5, 302.0), false),
        "11 1/16 x 11 7/8 in"
    );
}

#[test]
fn a9_inches_round_down_to_sixteenths() {
    assert_eq!(write_sides(sides(280.0, 280.0), false), "11 x 11 in");
    assert_eq!(write_sides(sides(280.9, 280.9), false), "11 x 11 in");
    assert_eq!(
        write_sides(sides(281.0, 281.0), false),
        "11 1/16 x 11 1/16 in"
    );
}

#[test]
fn a10_metric_round_trip() {
    let written = write_sides(sides(280.0, 1876.8), true);
    match read_sides(&written) {
        Some(found) => close(found, 280.0, 1876.0),
        None => panic!("metric round trip failed for {written}"),
    }
}

#[test]
fn a10_inches_round_trip() {
    let written = write_sides(sides(280.0, 1876.8), false);
    match read_sides(&written) {
        Some(found) => close(found, 11.0 * 25.4, 73.875 * 25.4),
        None => panic!("inches round trip failed for {written}"),
    }
}

#[test]
fn a11_never_panics_on_odd_reads() {
    for text in [
        "",
        "x",
        "xx",
        "1 x",
        "x 1",
        "é x ü",
        "1 x 2 x 3",
        "NaN x 1",
        "inf x inf",
    ] {
        let _ = read_sides(text);
    }
    assert!(read_sides("").is_none());
    assert!(read_sides("é x ü").is_none());
}

#[test]
fn a11_never_panics_on_odd_writes() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -1.0, 1e300] {
        let metric = write_sides(sides(value, value), true);
        let inches = write_sides(sides(value, value), false);
        assert!(!metric.is_empty());
        assert!(!inches.is_empty());
    }
    assert_eq!(write_sides(sides(f64::NAN, f64::NAN), true), "0 x 0 mm");
}

#[test]
fn a11_never_panics_on_odd_finds() {
    let empty: [&str; 0] = [];
    assert!(find_sides(&empty).is_none());
    assert!(find_sides(&["", "x", ""]).is_none());
    assert!(find_sides(&["x", "x", "x", "x", "x", "x"]).is_none());
}

#[test]
fn worked_read_metric_and_imperial() {
    // Row 1: 2440 x 1220 (bare, millimetres).
    assert_read("2440 x 1220", 1220.0, 2440.0);
    // Row 2: 1220x2440mm.
    assert_read("1220x2440mm", 1220.0, 2440.0);
    // Row 3: 600 x 1200 mm.
    assert_read("600 x 1200 mm", 600.0, 1200.0);
    // Row 4: 1.22 x 2.44 m.
    assert_read("1.22 x 2.44 m", 1220.0, 2440.0);
    // Row 5: 24 x 48 in.
    assert_read("24 x 48 in", 609.6, 1219.2);
    // Row 6: 24" x 48".
    assert_read("24\" x 48\"", 609.6, 1219.2);
    // Row 7: 2' x 4'.
    assert_read("2' x 4'", 609.6, 1219.2);
    // Rows 8 and 9: 4x8 and 8x4 (feet).
    assert_read("4x8", 1219.2, 2438.4);
    assert_read("8x4", 1219.2, 2438.4);
    // Row 10: 4 x 8 ft.
    assert_read("4 x 8 ft", 1219.2, 2438.4);
    // Row 11: 1 1/2 x 3 1/2 in.
    assert_read("1 1/2 x 3 1/2 in", 38.1, 88.9);
}

#[test]
fn worked_read_unicode_and_none() {
    // Row 12: 2440 × 1220.
    assert_read("2440 × 1220", 1220.0, 2440.0);
    // Row 13: 4*8.
    assert_read("4*8", 1219.2, 2438.4);
    // Row 14: 24 x 48 is ambiguous.
    assert_none("24 x 48");
    // Row 15: 3/4 has no x.
    assert_none("3/4");
    // Row 16: 1220 x 2440 x 18 has two x.
    assert_none("1220 x 2440 x 18");
    // Row 17: 0 x 1220 has a zero side.
    assert_none("0 x 1220");
    // Row 18: x 1220 has an empty half.
    assert_none("x 1220");
    // Row 19: 2440 x 1220 furlongs has an unknown unit.
    assert_none("2440 x 1220 furlongs");
    // Row 20: 1/0 x 2 has a zero denominator.
    assert_none("1/0 x 2");
    // Row 21: 24.0 x 48 is neither bare feet nor millimetres.
    assert_none("24.0 x 48");
}

#[test]
fn worked_find_sides() {
    // Row 22.
    let thickness_first = ["18mm", "birch", "ply", "2440", "x", "1220"];
    match find_sides(&thickness_first) {
        Some((found, range)) => {
            close(found, 1220.0, 2440.0);
            assert_eq!(range, 3..6);
        }
        None => panic!("find_sides missed the birch ply line"),
    }
    // Row 23.
    let mdf = ["1/2\"", "mdf"];
    assert!(find_sides(&mdf).is_none());
    // Row 24.
    let osb = ["8x4", "osb"];
    match find_sides(&osb) {
        Some((found, range)) => {
            close(found, 1219.2, 2438.4);
            assert_eq!(range, 0..1);
        }
        None => panic!("find_sides missed 8x4 osb"),
    }
}

#[test]
fn worked_write_sides() {
    // Row 25.
    assert_eq!(write_sides(sides(280.0, 1876.8), true), "280 x 1876 mm");
    // Row 26.
    assert_eq!(write_sides(sides(280.0, 1876.8), false), "11 x 73 7/8 in");
    // Row 27.
    assert_eq!(
        write_sides(sides(281.5, 302.0), false),
        "11 1/16 x 11 7/8 in"
    );
    // Row 28.
    assert_eq!(write_sides(sides(20.0, 280.0), false), "3/4 x 11 in");
}

#[test]
fn worked_round_trips() {
    // Row 29.
    let metric = write_sides(sides(280.0, 1876.8), true);
    match read_sides(&metric) {
        Some(found) => close(found, 280.0, 1876.0),
        None => panic!("metric round trip failed for {metric}"),
    }
    // Row 30.
    let inches = write_sides(sides(280.0, 1876.8), false);
    match read_sides(&inches) {
        Some(found) => close(found, 11.0 * 25.4, 73.875 * 25.4),
        None => panic!("inches round trip failed for {inches}"),
    }
}
