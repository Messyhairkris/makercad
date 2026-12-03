//! Tests for mk_inventory::sheet_sides written by Deepak (the Crew, campaign mk-core-37) from the
//! contract alone, without seeing the module.

//! Integration tests for `mk_inventory::sheet_sides` (contract v1, A1-A11).

// Crew-written tests: a helper that builds a whole `Finding` takes one argument per
// field, and worked rows print constants to the contract's digits; neither matters in a
// test.
#![allow(clippy::too_many_arguments, clippy::approx_constant)]

use mk_inventory::sheet_sides::{find_sides, read_sides, write_sides, Sides};

fn sides(short_mm: f64, long_mm: f64) -> Sides {
    Sides { short_mm, long_mm }
}

fn assert_sides(got: Option<Sides>, want: Sides) {
    let g = got.expect("got None");
    assert!(
        (g.short_mm - want.short_mm).abs() < 1e-9,
        "short {}",
        g.short_mm
    );
    assert!(
        (g.long_mm - want.long_mm).abs() < 1e-9,
        "long {}",
        g.long_mm
    );
}

#[test]
fn rule_a1_normalise() {
    assert_sides(read_sides("2440 \u{d7} 1220"), sides(1220.0, 2440.0));
    assert_sides(read_sides("4*8"), sides(1219.2, 2438.4));
    assert_sides(read_sides("24\" x 48\""), sides(609.6, 1219.2));
    assert_sides(read_sides("2' x 4'"), sides(609.6, 1219.2));
    assert_sides(read_sides("  600 x 1200 MM  "), sides(600.0, 1200.0));
}

#[test]
fn rule_a2_exactly_one_x_two_halves() {
    assert_eq!(read_sides("3/4"), None);
    assert_eq!(read_sides("1220 x 2440 x 18"), None);
    assert_eq!(read_sides("x 1220"), None);
    assert_eq!(read_sides("1220 x"), None);
    assert_eq!(read_sides("1220 x    "), None);
    assert_eq!(read_sides(""), None);
}

#[test]
fn rule_a3_quantity_forms() {
    assert_sides(read_sides(".5 x 5. in"), sides(12.7, 127.0));
    assert_sides(read_sides("1/2 x 3/4 in"), sides(12.7, 19.05));
    assert_sides(read_sides("1 1/2 x 3 1/2 in"), sides(38.1, 88.9));
    assert_eq!(read_sides("1/0 x 2"), None);
    assert_eq!(read_sides("-5 x 10 in"), None);
    assert_eq!(read_sides("1e2 x 2e2 in"), None);
}

#[test]
fn rule_a4_unit_words_longest_first() {
    assert_sides(read_sides("1220x2440mm"), sides(1220.0, 2440.0));
    assert_sides(read_sides("24 x 48 inches"), sides(609.6, 1219.2));
    assert_sides(read_sides("24 x 48 inch"), sides(609.6, 1219.2));
    assert_sides(read_sides("4 x 8 feet"), sides(1219.2, 2438.4));
    assert_sides(read_sides("4 x 8 foot"), sides(1219.2, 2438.4));
    assert_sides(read_sides("1.22 x 2.44 m"), sides(1220.0, 2440.0));
    assert_sides(read_sides("24 x 48 cm"), sides(240.0, 480.0));
    assert_eq!(read_sides("2440 x 1220 furlongs"), None);
}

#[test]
fn rule_a5_both_units_each_own() {
    assert_sides(read_sides("600 x 1200 mm"), sides(600.0, 1200.0));
    assert_sides(read_sides("24 in x 1 m"), sides(609.6, 1000.0));
    assert_sides(read_sides("1 ft x 20 cm"), sides(200.0, 304.8));
}

#[test]
fn rule_a5_one_unit_applies_to_both() {
    assert_sides(read_sides("600 x 1200mm"), sides(600.0, 1200.0));
    assert_sides(read_sides("1.22 x 2.44 m"), sides(1220.0, 2440.0));
    assert_sides(read_sides("24 x 48\""), sides(609.6, 1219.2));
    assert_sides(read_sides("2 x 4'"), sides(609.6, 1219.2));
}

#[test]
fn rule_a5_bare_whole_numbers_are_feet() {
    assert_sides(read_sides("4x8"), sides(1219.2, 2438.4));
    assert_sides(read_sides("8x4"), sides(1219.2, 2438.4));
    assert_sides(read_sides("1x12"), sides(304.8, 3657.6));
    assert_eq!(read_sides("13x4"), None);
}

#[test]
fn rule_a5_bare_values_at_least_100_are_mm() {
    assert_sides(read_sides("2440 x 1220"), sides(1220.0, 2440.0));
    assert_sides(read_sides("100 x 100"), sides(100.0, 100.0));
    assert_eq!(read_sides("99 x 200"), None);
}

#[test]
fn rule_a5_ambiguous_bare_sides_refused() {
    assert_eq!(read_sides("24 x 48"), None);
    assert_eq!(read_sides("24.0 x 48"), None);
    assert_eq!(read_sides("1/2 x 3/4"), None);
}

#[test]
fn rule_a6_shorter_first_equal_both() {
    assert_sides(read_sides("8x4"), sides(1219.2, 2438.4));
    assert_sides(read_sides("4x4"), sides(1219.2, 1219.2));
    assert_sides(read_sides("2440 x 1220"), sides(1220.0, 2440.0));
}

#[test]
fn rule_a6_zero_side_refused() {
    assert_eq!(read_sides("0 x 1220"), None);
    assert_eq!(read_sides("0mm x 1220mm"), None);
}

#[test]
fn rule_a7_first_window_that_reads() {
    let words = ["18mm", "birch", "ply", "2440", "x", "1220"];
    let (got, range) = find_sides(&words).expect("a window reads");
    assert_sides(Some(got), sides(1220.0, 2440.0));
    assert_eq!(range, 3..6);
}

#[test]
fn rule_a7_longest_window_first() {
    let (got, range) = find_sides(&["4", "x", "8"]).expect("a window reads");
    assert_sides(Some(got), sides(1219.2, 2438.4));
    assert_eq!(range, 0..3);
}

#[test]
fn rule_a7_single_word_window() {
    let (got, range) = find_sides(&["8x4", "osb"]).expect("a window reads");
    assert_sides(Some(got), sides(1219.2, 2438.4));
    assert_eq!(range, 0..1);
}

#[test]
fn rule_a7_no_window_and_empty_words() {
    assert_eq!(find_sides(&["1/2\"", "mdf"]), None);
    assert_eq!(find_sides(&[]), None);
}

#[test]
fn rule_a8_metric_rounds_down() {
    assert_eq!(write_sides(sides(280.0, 1876.8), true), "280 x 1876 mm");
    assert_eq!(write_sides(sides(280.9, 1876.9), true), "280 x 1876 mm");
    assert_eq!(write_sides(sides(1220.0, 2440.0), true), "1220 x 2440 mm");
}

#[test]
fn rule_a9_inches_whole_number() {
    assert_eq!(write_sides(sides(1219.2, 2438.4), false), "48 x 96 in");
}

#[test]
fn rule_a9_inches_reduced_fraction() {
    assert_eq!(write_sides(sides(20.0, 280.0), false), "3/4 x 11 in");
}

#[test]
fn rule_a9_inches_mixed_number() {
    assert_eq!(
        write_sides(sides(281.5, 302.0), false),
        "11 1/16 x 11 7/8 in"
    );
}

#[test]
fn rule_a9_inches_rounds_down_to_sixteenths() {
    assert_eq!(write_sides(sides(280.0, 1876.8), false), "11 x 73 7/8 in");
}

#[test]
fn rule_a10_round_trip_metric() {
    let s = sides(280.0, 1876.8);
    assert_sides(read_sides(&write_sides(s, true)), sides(280.0, 1876.0));
}

#[test]
fn rule_a10_round_trip_inches() {
    let s = sides(280.0, 1876.8);
    assert_sides(read_sides(&write_sides(s, false)), sides(279.4, 1876.425));
}

#[test]
fn rule_a11_no_panic_on_odd_text() {
    assert_eq!(read_sides(""), None);
    assert_eq!(read_sides("   "), None);
    assert_eq!(read_sides("x"), None);
    assert_eq!(read_sides("x x x"), None);
    assert_eq!(read_sides("h\u{e9}llo x 1220"), None);
    assert_eq!(read_sides("1220 x 2440 x 18 x 4"), None);
}

#[test]
fn rule_a11_no_panic_on_huge_numbers() {
    let huge = "1".to_string() + &"0".repeat(400);
    assert_eq!(read_sides(&format!("{} x {}", huge, huge)), None);
    assert!(read_sides("999999999999999999999999 x 1220").is_some());
}

#[test]
fn rule_a11_non_finite_sides_write_as_zero() {
    assert_eq!(write_sides(sides(f64::NAN, f64::NAN), true), "0 x 0 mm");
    assert_eq!(write_sides(sides(f64::NAN, f64::NAN), false), "0 x 0 in");
    assert_eq!(
        write_sides(sides(f64::INFINITY, f64::INFINITY), true),
        "0 x 0 mm"
    );
    assert_eq!(write_sides(sides(-5.0, 100.0), true), "0 x 100 mm");
    assert_eq!(write_sides(sides(0.0, 25.4), false), "0 x 1 in");
}

#[test]
fn worked_examples_read_rows_1_to_13() {
    assert_sides(read_sides("2440 x 1220"), sides(1220.0, 2440.0));
    assert_sides(read_sides("1220x2440mm"), sides(1220.0, 2440.0));
    assert_sides(read_sides("600 x 1200 mm"), sides(600.0, 1200.0));
    assert_sides(read_sides("1.22 x 2.44 m"), sides(1220.0, 2440.0));
    assert_sides(read_sides("24 x 48 in"), sides(609.6, 1219.2));
    assert_sides(read_sides("24\" x 48\""), sides(609.6, 1219.2));
    assert_sides(read_sides("2' x 4'"), sides(609.6, 1219.2));
    assert_sides(read_sides("4x8"), sides(1219.2, 2438.4));
    assert_sides(read_sides("8x4"), sides(1219.2, 2438.4));
    assert_sides(read_sides("4 x 8 ft"), sides(1219.2, 2438.4));
    assert_sides(read_sides("1 1/2 x 3 1/2 in"), sides(38.1, 88.9));
    assert_sides(read_sides("2440 \u{d7} 1220"), sides(1220.0, 2440.0));
    assert_sides(read_sides("4*8"), sides(1219.2, 2438.4));
}

#[test]
fn worked_examples_read_rows_14_to_21() {
    assert_eq!(read_sides("24 x 48"), None);
    assert_eq!(read_sides("3/4"), None);
    assert_eq!(read_sides("1220 x 2440 x 18"), None);
    assert_eq!(read_sides("0 x 1220"), None);
    assert_eq!(read_sides("x 1220"), None);
    assert_eq!(read_sides("2440 x 1220 furlongs"), None);
    assert_eq!(read_sides("1/0 x 2"), None);
    assert_eq!(read_sides("24.0 x 48"), None);
}

#[test]
fn worked_examples_find_rows_22_to_24() {
    let (got, range) = find_sides(&["18mm", "birch", "ply", "2440", "x", "1220"]).unwrap();
    assert_sides(Some(got), sides(1220.0, 2440.0));
    assert_eq!(range, 3..6);
    assert_eq!(find_sides(&["1/2\"", "mdf"]), None);
    let (got, range) = find_sides(&["8x4", "osb"]).unwrap();
    assert_sides(Some(got), sides(1219.2, 2438.4));
    assert_eq!(range, 0..1);
}

#[test]
fn worked_examples_write_rows_25_to_28() {
    assert_eq!(write_sides(sides(280.0, 1876.8), true), "280 x 1876 mm");
    assert_eq!(write_sides(sides(280.0, 1876.8), false), "11 x 73 7/8 in");
    assert_eq!(
        write_sides(sides(281.5, 302.0), false),
        "11 1/16 x 11 7/8 in"
    );
    assert_eq!(write_sides(sides(20.0, 280.0), false), "3/4 x 11 in");
}

#[test]
fn worked_examples_round_trip_rows_29_to_30() {
    let s = sides(280.0, 1876.8);
    assert_sides(read_sides(&write_sides(s, true)), sides(280.0, 1876.0));
    assert_sides(read_sides(&write_sides(s, false)), sides(279.4, 1876.425));
}

#[test]
fn worked_examples_no_panic_rows_31_to_32() {
    assert_eq!(read_sides(""), None);
    assert_eq!(write_sides(sides(f64::NAN, f64::NAN), true), "0 x 0 mm");
}
