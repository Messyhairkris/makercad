//! A test the mutation run asked for (2026-12-03, `SURVIVED line 87: && -> ||`): with no unit, a
//! pair with a point or a fraction in it is millimetres only when BOTH sides are 100 or more
//! (contract A5); no test had one side under 100. The other survivor (`<= 1 -> <= 2` on the points
//! in a number) is equivalent: a number with two points fails to parse either way.

use mk_inventory::sheet_sides::{find_sides, read_sides};

#[test]
fn a_bare_pair_is_millimetres_only_when_both_sides_are_100_or_more() {
    assert_eq!(read_sides("1220.5 x 24"), None);
    assert_eq!(read_sides("24 x 1220.5"), None);
    assert_eq!(read_sides("99.9 x 2440"), None);
    let s = read_sides("1220.5 x 2440").expect("both large: millimetres");
    assert!((s.short_mm - 1220.5).abs() < 1e-9 && (s.long_mm - 2440.0).abs() < 1e-9);
    // In a quick-add line, such a pair is not taken for the sheet's sides.
    assert_eq!(find_sides(&["1220.5", "x", "24", "ply"]), None);
}

/// The longest sides `write_sides` writes are six words, and they are found again (the window was
/// five words until 2026-12-03: an offcut written `13 1/8 x 96 1/16 in` was not read back).
#[test]
fn the_longest_sides_written_are_found_again() {
    use mk_inventory::sheet_sides::{write_sides, Sides};
    let sides = Sides {
        short_mm: 333.6,
        long_mm: 2440.0,
    };
    let written = write_sides(sides, false);
    assert_eq!(written, "13 1/8 x 96 1/16 in");
    let words: Vec<&str> = ["3/4\"", "birch", "plywood"]
        .into_iter()
        .chain(written.split(' '))
        .collect();
    let (found, at) = find_sides(&words).expect("found");
    assert_eq!(at, 3..9);
    assert!((found.short_mm - 13.125 * 25.4).abs() < 1e-9);
    assert!((found.long_mm - 96.0625 * 25.4).abs() < 1e-9);
}
