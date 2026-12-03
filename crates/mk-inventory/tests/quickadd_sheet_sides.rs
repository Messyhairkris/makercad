//! Quick-add rule 5, v2 (2026-12-03): a sheet's sides written in any unit are read as its sides
//! (`sheet_sides::find_sides`) before the thickness is read. Before, only a word `AxB` in whole
//! feet was, so `3 sheets 18mm birch ply 2440 x 1220` lost its thickness ("could not read the
//! thickness: 18mm 2440 1220") and Stock & Cut could not cut from it. The v1 examples are
//! unchanged (the contract's own tests, `quickadd_contract.rs`, still pass).

use mk_inventory::quickadd::{quick_add, Kind};

fn near(a: Option<f64>, b: f64) -> bool {
    a.is_some_and(|a| (a - b).abs() < 1e-9)
}

fn sides(item: &mk_inventory::quickadd::Item) -> (f64, f64) {
    item.sheet_mm.unwrap_or((0.0, 0.0))
}

#[test]
fn a_metric_sheet_line_keeps_its_thickness_and_its_sides() {
    let item = quick_add("3 sheets 18mm birch ply 2440 x 1220");
    assert_eq!(item.qty, 3);
    assert_eq!(item.kind, Kind::Sheet);
    assert_eq!(item.material, "birch plywood");
    assert!(near(item.thickness_mm, 18.0), "{item:?}");
    assert_eq!(sides(&item), (1220.0, 2440.0));
    assert_eq!(
        item.notes,
        ["plywood is often thinner than its name: caliper it"],
        "no full sheet assumed, nothing unread"
    );
    for said in [
        "1 sheet 18mm birch ply 1220x2440mm",
        "1 sheet 18 mm birch ply 1.22 x 2.44 m",
    ] {
        let item = quick_add(said);
        let (a, b) = sides(&item);
        assert!(
            (a - 1220.0).abs() < 1e-9 && (b - 2440.0).abs() < 1e-9,
            "{said}: {a} x {b}"
        );
        assert!(near(item.thickness_mm, 18.0), "{said}: {item:?}");
    }
}

#[test]
fn a_part_sheet_in_inches_and_an_offcut_are_read_as_written() {
    let item = quick_add("1 sheet 3/4\" ply 24 x 48 in");
    assert!(near(item.thickness_mm, 19.05), "{item:?}");
    let (a, b) = sides(&item);
    assert!(
        (a - 609.6).abs() < 1e-9 && (b - 1219.2).abs() < 1e-9,
        "{a} x {b}"
    );
    // The words Stock & Cut writes a sheet's offcut in.
    let item = quick_add("1 sheet 18mm birch plywood 280 x 1876 mm");
    assert_eq!(item.material, "birch plywood");
    assert!(near(item.thickness_mm, 18.0));
    assert_eq!(sides(&item), (280.0, 1876.0));
    let item = quick_add("1 sheet 3/4\" birch plywood 11 x 73 7/8 in");
    let (a, b) = sides(&item);
    assert!(
        (a - 279.4).abs() < 1e-9 && (b - 1876.425).abs() < 1e-9,
        "{a} x {b}"
    );
}

#[test]
fn the_feet_words_and_the_full_sheet_read_as_before() {
    assert_eq!(sides(&quick_add("3 sheets osb 8x4")), (1219.2, 2438.4));
    let item = quick_add("2 sheets 1/2\" mdf");
    assert_eq!(sides(&item), (1219.2, 2438.4));
    assert!(item.notes.contains(&"a full sheet is 4' x 8'".to_string()));
    assert_eq!(sides(&quick_add("half sheet 3/4 ply")), (1219.2, 1219.2));
    // Bare sides that could be inches or feet are not guessed: the line says it could not read them.
    let item = quick_add("1 sheet 18mm ply 24 x 48");
    assert_eq!(sides(&item), (1219.2, 2438.4));
    assert_eq!(item.thickness_mm, None);
}
