//! Tests for mk_inventory::stock_csv written by Deepak (the Crew, campaign mk-core-36) from the
//! contract alone, without seeing the module.

//! Integration tests for `mk_inventory::stock_csv`, written from the contract (A1-A21).

// Crew-written tests: a helper that builds a whole `Finding` takes one argument per
// field, and worked rows print constants to the contract's digits; neither matters in a
// test.
#![allow(clippy::too_many_arguments, clippy::approx_constant)]

use mk_inventory::stock_csv::{read_csv, unit_from, write_csv, Problem, Row, Unit};

fn row(what: &str, qty: u32) -> Row {
    Row {
        what: what.to_string(),
        qty,
        thickness_mm: None,
        width_mm: None,
        length_mm: None,
        price: None,
        currency: None,
        place: None,
    }
}

fn prob(line: usize, why: &str) -> Problem {
    Problem {
        line,
        why: why.to_string(),
    }
}

fn no_what_problem() -> Problem {
    prob(
        1,
        "No column says what each row is (what, name, description or item).",
    )
}

// Sizes come out of a multiplication, so compare them with a tolerance (A19's spirit).
fn close(got: Option<f64>, want: f64) -> bool {
    match got {
        Some(v) => (v - want).abs() < 1e-9,
        None => false,
    }
}

// A1: a leading U+FEFF is removed before anything else.
#[test]
fn a1_bom_removed() {
    let text = "\u{feff}what,qty\nA,1\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert_eq!(rows, vec![row("A", 1)]);
    assert_eq!(problems, vec![]);
}

// A2: CRLF is one break, a lone CR ends a record, and a break inside quotes stays in the field.
#[test]
fn a2_records_crlf_and_lone_cr() {
    let (rows, problems) = read_csv("what,qty\r\nA,1\rB,2\nC,3", Unit::Mm);
    assert_eq!(rows, vec![row("A", 1), row("B", 2), row("C", 3)]);
    assert_eq!(problems, vec![]);

    // The quoted break keeps the record together but still advances the line counter:
    // A starts on line 2, B on line 4.
    let (rows, problems) = read_csv("what,where\nA,\"x\ny\"\nB,z\n", Unit::Mm);
    let mut a = row("A", 1);
    a.place = Some("x\ny".to_string());
    let mut b = row("B", 1);
    b.place = Some("z".to_string());
    assert_eq!(rows, vec![a, b]);
    assert_eq!(problems, vec![]);
}

// A3: a quote at the start of a field opens a stretch; "" inside is one quote.
#[test]
fn a3_quotes_while_cutting() {
    let (rows, problems) = read_csv("what,where\nA,\"x,y\"\nB,\"say \"\"hi\"\"\"\n", Unit::Mm);
    let mut a = row("A", 1);
    a.place = Some("x,y".to_string());
    let mut b = row("B", 1);
    b.place = Some("say \"hi\"".to_string());
    assert_eq!(rows, vec![a, b]);
    assert_eq!(problems, vec![]);
}

// A4: a record of only spaces and tabs is skipped but its lines still count.
#[test]
fn a4_blank_records_skipped() {
    let (rows, problems) = read_csv("what,qty\n\n  \nA,1\n", Unit::Mm);
    assert_eq!(rows, vec![row("A", 1)]);
    assert_eq!(problems, vec![]);

    // The blank lines push the nameless record to line 5.
    let (rows, problems) = read_csv("what,qty\n\n  \nA,1\n,2\n", Unit::Mm);
    assert_eq!(rows, vec![row("A", 1)]);
    assert_eq!(problems, vec![prob(5, "No name.")]);
}

// A5: the first non-blank line picks the separator; a quoted stretch then trailing text is joined.
#[test]
fn a5_separator_and_field_values() {
    let (rows, problems) = read_csv("what;qty\nA;2\n", Unit::Mm);
    assert_eq!(rows, vec![row("A", 2)]);
    assert_eq!(problems, vec![]);

    // A header holding both a comma and a semicolon uses the comma, so its second
    // field is the word "qty;x", which names no column: qty falls back to 1.
    let (rows, problems) = read_csv("what,qty;x\nA,2;3\n", Unit::Mm);
    assert_eq!(rows, vec![row("A", 1)]);
    assert_eq!(problems, vec![]);

    // Quoted stretch "x", then the rest of the field appended: "xtail".
    let (rows, problems) = read_csv("what,where\nA,\"x\" tail\n", Unit::Mm);
    let mut a = row("A", 1);
    a.place = Some("xtail".to_string());
    assert_eq!(rows, vec![a]);
    assert_eq!(problems, vec![]);
}

// A6: header words are matched trimmed and lowercased; unknown words are ignored.
#[test]
fn a6_header_words_and_ignored() {
    let text = "Item,Pieces,T,W,L,Units,Cost,Currency,Location\nPly,2,18,100,200,mm,5,USD,rack\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    let mut want = row("Ply", 2);
    want.thickness_mm = Some(18.0);
    want.width_mm = Some(100.0);
    want.length_mm = Some(200.0);
    want.price = Some(5.0);
    want.currency = Some("USD".to_string());
    want.place = Some("rack".to_string());
    assert_eq!(rows, vec![want]);
    assert_eq!(problems, vec![]);
}

// A6: a header with no what column gives no rows and exactly one Problem at line 1.
#[test]
fn a6_no_what_column() {
    let (rows, problems) = read_csv("qty,width\n4,100\n", Unit::Mm);
    assert_eq!(rows, vec![]);
    assert_eq!(problems, vec![no_what_problem()]);
}

// A6: empty text (and all-blank text) is the same no-what Problem.
#[test]
fn a6_empty_text_is_no_what() {
    for text in ["", "\n\n  \n"] {
        let (rows, problems) = read_csv(text, Unit::Mm);
        assert_eq!(rows, vec![]);
        assert_eq!(problems, vec![no_what_problem()]);
    }
}

// A6: when a known column appears twice the first field wins.
#[test]
fn a6_repeated_column_takes_first() {
    let (rows, problems) = read_csv("what,name,qty,quantity\nPly,Birch,,3\n", Unit::Mm);
    assert_eq!(rows, vec![row("Ply", 1)]);
    assert_eq!(problems, vec![]);
}

// A7: bad records give one Problem each at their start line; good ones still make rows.
#[test]
fn a7_bad_qty_and_no_name_line_numbers() {
    let text = "what,qty\nGood,2\n\n,5\nBad qty,1.5\nAlso good,3\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert_eq!(rows, vec![row("Good", 2), row("Also good", 3)]);
    assert_eq!(
        problems,
        vec![
            prob(4, "No name."),
            prob(5, "Quantity \"1.5\" is not a whole number."),
        ]
    );
}

// A7: missing fields are empty, fields past the header are ignored.
#[test]
fn a7_fewer_fields_and_extra_fields() {
    let (rows, problems) = read_csv("what,qty\nPly,2,extra,more\nMDF\n", Unit::Mm);
    assert_eq!(rows, vec![row("Ply", 2), row("MDF", 1)]);
    assert_eq!(problems, vec![]);
}

// A8: an empty what field is the Problem `No name.`
#[test]
fn a8_no_name() {
    let (rows, problems) = read_csv("what,qty\n,5\n", Unit::Mm);
    assert_eq!(rows, vec![]);
    assert_eq!(problems, vec![prob(2, "No name.")]);
}

// A9: qty empty is 1; otherwise ASCII digits only, at least 1, fitting u32.
#[test]
fn a9_quantity() {
    let (rows, problems) = read_csv("what,qty\nA,\nB, 3 \nC,0\nD,+3\nE,4294967296\n", Unit::Mm);
    assert_eq!(rows, vec![row("A", 1), row("B", 3)]);
    assert_eq!(
        problems,
        vec![
            prob(4, "Quantity \"0\" is not a whole number."),
            prob(5, "Quantity \"+3\" is not a whole number."),
            prob(6, "Quantity \"4294967296\" is not a whole number."),
        ]
    );
}

// A10: an unknown unit cell is a Problem even when no size cell needs the unit.
#[test]
fn a10_unknown_unit_cell() {
    let (rows, problems) = read_csv("what,thickness,unit\nPly,18,furlong\n", Unit::Mm);
    assert_eq!(rows, vec![]);
    assert_eq!(
        problems,
        vec![prob(2, "Unit \"furlong\" is not one MakerCAD knows.")]
    );

    let (rows, problems) = read_csv("what,unit\nPly,furlong\n", Unit::Mm);
    assert_eq!(rows, vec![]);
    assert_eq!(
        problems,
        vec![prob(2, "Unit \"furlong\" is not one MakerCAD knows.")]
    );
}

// A11: the first bad size cell names its own column.
#[test]
fn a11_bad_size_names_the_column() {
    let text = "what,thickness,width,length\nA,18mm,100,wide\nB,18mm,bad,100\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert_eq!(rows, vec![]);
    assert_eq!(
        problems,
        vec![
            prob(2, "Length \"wide\" is not a size."),
            prob(3, "Width \"bad\" is not a size."),
        ]
    );
}

// A11: fractions, inch/foot marks and inline unit words.
#[test]
fn a11_fraction_and_inline_units() {
    let text = "what,thickness\nA,3/4 in\nB,1 1/2 in\nC,3/4\"\nD,18 mm\nE,0.5\nF,6'\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert_eq!(problems, vec![]);
    let names: Vec<&str> = rows.iter().map(|r| r.what.as_str()).collect();
    assert_eq!(names, vec!["A", "B", "C", "D", "E", "F"]);
    // 3/4 in = 0.75 * 25.4 = 19.05; 1 1/2 in = 1.5 * 25.4 = 38.1; 6 ft = 6 * 304.8 = 1828.8.
    let want = [19.05, 38.1, 19.05, 18.0, 0.5, 1828.8];
    for (r, w) in rows.iter().zip(want.iter()) {
        assert_eq!(r.qty, 1);
        assert!(
            close(r.thickness_mm, *w),
            "{}: {:?} vs {}",
            r.what,
            r.thickness_mm,
            w
        );
        assert_eq!(r.width_mm, None);
        assert_eq!(r.length_mm, None);
    }
}

// A12: one leading currency symbol is dropped and thousands commas are removed.
#[test]
fn a12_price_thousands_and_symbols() {
    let text = "what,price\nA,\"$1,234.50\"\nB,\"\u{a3} 12.00\"\nC,\u{20ac}7\nD,\"1,234\"\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    let mut a = row("A", 1);
    a.price = Some(1234.5);
    let mut b = row("B", 1);
    b.price = Some(12.0);
    let mut c = row("C", 1);
    c.price = Some(7.0);
    let mut d = row("D", 1);
    d.price = Some(1234.0);
    assert_eq!(rows, vec![a, b, c, d]);
    assert_eq!(problems, vec![]);
}

// A12: a comma that is not a thousands separator, a bare symbol and two points are bad prices.
#[test]
fn a12_bad_price() {
    let text = "what,price\nA,\"12,50\"\nB,$\nC,1.2.3\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert_eq!(rows, vec![]);
    assert_eq!(
        problems,
        vec![
            prob(2, "Price \"12,50\" is not a number."),
            prob(3, "Price \"$\" is not a number."),
            prob(4, "Price \"1.2.3\" is not a number."),
        ]
    );
}

// A13: with no unit word and no unit cell the default unit is used.
#[test]
fn a13_default_unit_used() {
    let (rows, problems) = read_csv("what,length\nPost,8\n", Unit::Ft);
    let mut want = row("Post", 1);
    want.length_mm = Some(2438.4);
    assert_eq!(rows, vec![want]);
    assert_eq!(problems, vec![]);
}

// A14: exactly three ASCII letters give an uppercased currency; anything else is None.
#[test]
fn a14_currency_three_letters() {
    let (rows, problems) = read_csv("what,currency\nA,usd\nB,US\nC,US1\nD,\nE,eur\n", Unit::Mm);
    let mut a = row("A", 1);
    a.currency = Some("USD".to_string());
    let b = row("B", 1);
    let c = row("C", 1);
    let d = row("D", 1);
    let mut e = row("E", 1);
    e.currency = Some("EUR".to_string());
    assert_eq!(rows, vec![a, b, c, d, e]);
    assert_eq!(problems, vec![]);
}

// A15: the where field empty is None, otherwise Some of the value.
#[test]
fn a15_place() {
    let (rows, problems) = read_csv("what,where\nA,garage / rack\nB,\n", Unit::Mm);
    let mut a = row("A", 1);
    a.place = Some("garage / rack".to_string());
    let b = row("B", 1);
    assert_eq!(rows, vec![a, b]);
    assert_eq!(problems, vec![]);
}

// A16: fixed header, one LF-terminated line per row, sizes divided by the unit factor.
#[test]
fn a16_write_header_and_units() {
    let mut r = row("Ply", 2);
    r.thickness_mm = Some(18.0);
    r.width_mm = Some(1220.0);
    r.length_mm = Some(2440.0);
    let header = "what,qty,thickness,width,length,unit,price,currency,where\n";
    assert_eq!(
        write_csv(&[r.clone()], Unit::Mm),
        format!("{}Ply,2,18,1220,2440,mm,,,\n", header)
    );
    assert_eq!(
        write_csv(&[r.clone()], Unit::Cm),
        format!("{}Ply,2,1.8,122,244,cm,,,\n", header)
    );
    assert_eq!(
        write_csv(&[r], Unit::Ft),
        format!("{}Ply,2,0.059,4.003,8.005,ft,,,\n", header)
    );
}

// A17: sizes and prices round to MAX_DECIMALS, trailing zeros go, non-finite is empty.
#[test]
fn a17_numbers_at_most_three_decimals() {
    let mut r = row("Ply", 1);
    r.thickness_mm = Some(0.0004);
    r.width_mm = Some(1.23456);
    r.length_mm = Some(18.0);
    r.price = Some(0.75);
    let header = "what,qty,thickness,width,length,unit,price,currency,where\n";
    assert_eq!(
        write_csv(&[r], Unit::Mm),
        format!("{}Ply,1,0,1.235,18,mm,0.75,,\n", header)
    );

    let mut bad = row("Odd", 1);
    bad.thickness_mm = Some(f64::NAN);
    bad.width_mm = Some(f64::INFINITY);
    bad.length_mm = Some(f64::NEG_INFINITY);
    bad.price = Some(f64::NAN);
    assert_eq!(
        write_csv(&[bad], Unit::Mm),
        format!("{}Odd,1,,,,mm,,,\n", header)
    );
}

// A18: a field holding a comma, quote, CR or LF is quoted with inner quotes doubled.
#[test]
fn a18_quoting_written() {
    let mut r = row("Ply \"B\", 18mm", 2);
    r.price = Some(1.5);
    r.currency = Some("USD".to_string());
    r.place = Some("garage, rack".to_string());
    let header = "what,qty,thickness,width,length,unit,price,currency,where\n";
    assert_eq!(
        write_csv(&[r], Unit::Mm),
        format!(
            "{}\"Ply \"\"B\"\", 18mm\",2,,,,mm,1.5,USD,\"garage, rack\"\n",
            header
        )
    );

    // Nine fields: what, qty, three empty sizes, unit, empty price, empty currency, where.
    let mut nl = row("A\nB", 1);
    nl.place = Some("x\ry".to_string());
    assert_eq!(
        write_csv(&[nl], Unit::Mm),
        format!("{}\"A\nB\",1,,,,mm,,,\"x\ry\"\n", header)
    );
}

// A19: write then read in inches keeps the fields and sizes within 0.0127 mm.
#[test]
fn a19_round_trip_inches() {
    let mut r = row("Oak, 1 1/2 in", 2);
    r.thickness_mm = Some(38.1);
    r.width_mm = Some(88.9);
    r.length_mm = Some(2438.4);
    r.price = Some(12.5);
    r.currency = Some("USD".to_string());
    r.place = Some("garage / rack".to_string());
    let text = write_csv(&[r.clone()], Unit::In);
    assert_eq!(
        text,
        "what,qty,thickness,width,length,unit,price,currency,where\n\
         \"Oak, 1 1/2 in\",2,1.5,3.5,96,in,12.5,USD,garage / rack\n"
    );
    let (rows, problems) = read_csv(&text, Unit::In);
    assert_eq!(problems, vec![]);
    assert_eq!(rows.len(), 1);
    let got = &rows[0];
    assert_eq!(got.what, r.what);
    assert_eq!(got.qty, 2);
    assert_eq!(got.place, r.place);
    assert_eq!(got.currency, Some("USD".to_string()));
    assert!((got.price.unwrap() - 12.5).abs() < 0.0005);
    assert!((got.thickness_mm.unwrap() - 38.1).abs() < 0.0127);
    assert!((got.width_mm.unwrap() - 88.9).abs() < 0.0127);
    assert!((got.length_mm.unwrap() - 2438.4).abs() < 0.0127);
}

// A19: write then read in millimetres keeps the fields and sizes within 0.0005 mm.
#[test]
fn a19_round_trip_mm() {
    let mut r = row("Birch ply", 3);
    r.thickness_mm = Some(18.0);
    r.width_mm = Some(1220.0);
    r.length_mm = Some(2438.4);
    r.price = Some(64.0);
    r.currency = Some("EUR".to_string());
    r.place = Some("rack".to_string());
    let text = write_csv(&[r.clone()], Unit::Mm);
    let (rows, problems) = read_csv(&text, Unit::Mm);
    assert_eq!(problems, vec![]);
    assert_eq!(rows.len(), 1);
    let got = &rows[0];
    assert_eq!(got.what, r.what);
    assert_eq!(got.qty, 3);
    assert_eq!(got.place, r.place);
    assert_eq!(got.currency, Some("EUR".to_string()));
    assert!((got.price.unwrap() - 64.0).abs() < 0.0005);
    assert!((got.thickness_mm.unwrap() - 18.0).abs() < 0.0005);
    assert!((got.width_mm.unwrap() - 1220.0).abs() < 0.0005);
    assert!((got.length_mm.unwrap() - 2438.4).abs() < 0.0005);
}

// A20: unit words are trimmed, lowercased and mapped; anything else is None.
#[test]
fn a20_unit_from() {
    assert_eq!(unit_from("mm"), Some(Unit::Mm));
    assert_eq!(unit_from(" MM "), Some(Unit::Mm));
    assert_eq!(unit_from("cm"), Some(Unit::Cm));
    assert_eq!(unit_from("m"), Some(Unit::M));
    assert_eq!(unit_from("in"), Some(Unit::In));
    assert_eq!(unit_from("Inch"), Some(Unit::In));
    assert_eq!(unit_from("inches"), Some(Unit::In));
    assert_eq!(unit_from("\""), Some(Unit::In));
    assert_eq!(unit_from("ft"), Some(Unit::Ft));
    assert_eq!(unit_from("foot"), Some(Unit::Ft));
    assert_eq!(unit_from("feet"), Some(Unit::Ft));
    assert_eq!(unit_from("'"), Some(Unit::Ft));
    assert_eq!(unit_from(""), None);
    assert_eq!(unit_from("furlong"), None);
    assert_eq!(unit_from("mms"), None);
}

// A21: malformed input never panics and never yields a non-finite size or price.
#[test]
fn a21_never_panics() {
    let inputs = [
        "",
        "\"",
        "what,thickness\nA,1e309\n",
        "what,thickness\nA,NaN\n",
        "what,thickness\nA,inf\n",
        "what,thickness\nA,1/0\n",
        "what,thickness\nA,0/0\n",
        "what,thickness\nA,999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999\n",
        ",,,,\n,,,,\n",
        "what,where\nA,\"unclosed\n",
        "what,price\nA,1e309\n",
        "what,price\nA,NaN\n",
        "what,price\nA,inf\n",
        "what\nA\nB\n",
        "\"\"\"\"\n",
    ];
    for text in inputs {
        for unit in [Unit::Mm, Unit::Cm, Unit::M, Unit::In, Unit::Ft] {
            let (rows, _problems) = read_csv(text, unit);
            for r in &rows {
                for v in [r.thickness_mm, r.width_mm, r.length_mm]
                    .into_iter()
                    .flatten()
                {
                    assert!(v.is_finite());
                }
                if let Some(p) = r.price {
                    assert!(p.is_finite());
                }
            }
        }
    }
    // Writing rows with non-finite numbers must not panic either.
    let mut r = row("Odd", 1);
    r.thickness_mm = Some(f64::NAN);
    r.price = Some(f64::INFINITY);
    let _ = write_csv(&[r], Unit::In);
}

// Worked example 1: BOM, quoted comma name, unit cell.
#[test]
fn e_supplier_bom_sheet() {
    let text = "\u{feff}Name,Quantity,Thickness,Width,Length,Unit,Price,Where\n\
                \"Birch ply, 18 mm\",4,18,1220,2440,mm,\"64.00\",garage / sheet rack\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    let mut want = row("Birch ply, 18 mm", 4);
    want.thickness_mm = Some(18.0);
    want.width_mm = Some(1220.0);
    want.length_mm = Some(2440.0);
    want.price = Some(64.0);
    want.place = Some("garage / sheet rack".to_string());
    assert_eq!(rows, vec![want]);
    assert_eq!(problems, vec![]);
}

// Worked example 2: maker's inches list with fractions and a unit column.
#[test]
fn e_maker_inches_board_list() {
    let text = "what,qty,thickness,width,length,unit,price,currency,where\n\
                Oak board,2,1 1/2,3 1/2,96,in,12.5,USD,garage\n\
                Pine board,1,3/4,5 1/2,72,in,8.25,,garage\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert_eq!(problems, vec![]);
    assert_eq!(rows.len(), 2);

    // 1 1/2 in = 38.1, 3 1/2 in = 88.9, 96 in = 2438.4.
    let oak = &rows[0];
    assert_eq!(oak.what, "Oak board");
    assert_eq!(oak.qty, 2);
    assert!(close(oak.thickness_mm, 38.1));
    assert!(close(oak.width_mm, 88.9));
    assert!(close(oak.length_mm, 2438.4));
    assert_eq!(oak.price, Some(12.5));
    assert_eq!(oak.currency, Some("USD".to_string()));
    assert_eq!(oak.place, Some("garage".to_string()));

    // 3/4 in = 19.05, 5 1/2 in = 139.7, 72 in = 1828.8.
    let pine = &rows[1];
    assert_eq!(pine.what, "Pine board");
    assert_eq!(pine.qty, 1);
    assert!(close(pine.thickness_mm, 19.05));
    assert!(close(pine.width_mm, 139.7));
    assert!(close(pine.length_mm, 1828.8));
    assert_eq!(pine.price, Some(8.25));
    assert_eq!(pine.currency, None);
    assert_eq!(pine.place, Some("garage".to_string()));
}

// Worked example 3: a semicolon file.
#[test]
fn a4_semicolon_separator() {
    let text = "what;qty;thickness;width;length;unit\nMDF;3;18;1220;2440;mm\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    let mut want = row("MDF", 3);
    want.thickness_mm = Some(18.0);
    want.width_mm = Some(1220.0);
    want.length_mm = Some(2440.0);
    assert_eq!(rows, vec![want]);
    assert_eq!(problems, vec![]);
}
