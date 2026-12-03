//! Tests the mutation run asked for (2026-12-03): two seeded defects in `stock_csv` survived the
//! hidden tests and the Crew's. `SURVIVED line 237: false -> true`: a `"` in the middle of a field
//! must stay an ordinary character (contract rule A3); the tests had one only at a field's end
//! (`3/4"`), where it changes nothing. `SURVIVED line 295: false -> true`: a number is a plain
//! decimal, with no sign and no exponent (A11, A12); nothing tried one.

use mk_inventory::stock_csv::{read_csv, Problem, Unit};

#[test]
fn an_inch_mark_inside_a_field_does_not_open_a_quote() {
    let text = "what,thickness,width\nC,3/4\",100\nD,18,200\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0].what, "C");
    assert!((rows[0].thickness_mm.unwrap_or(0.0) - 19.05).abs() < 1e-9);
    assert_eq!(rows[0].width_mm, Some(100.0));
    assert_eq!(rows[1].what, "D");
    // The mark in a name, mid-field, is kept as it is written.
    let (rows, problems) = read_csv("what,qty\nPly 3/4\" thick,2\n", Unit::Mm);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(rows[0].what, "Ply 3/4\" thick");
    assert_eq!(rows[0].qty, 2);
}

#[test]
fn a_size_or_a_price_with_a_sign_or_an_exponent_is_refused() {
    let text = "what,length,price\nA,1e3,2\nB,+5,1\nC,10,1e2\nD,-5,1\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(rows.is_empty(), "{rows:?}");
    let said = |line: usize, why: &str| Problem {
        line,
        why: why.to_string(),
    };
    assert_eq!(
        problems,
        [
            said(2, "Length \"1e3\" is not a size."),
            said(3, "Length \"+5\" is not a size."),
            said(4, "Price \"1e2\" is not a number."),
            said(5, "Length \"-5\" is not a size."),
        ]
    );
}
