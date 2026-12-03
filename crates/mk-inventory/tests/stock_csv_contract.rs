//! Contract tests for mk_inventory::stock_csv, written by Gordon as a PA (the Crew) from
//! crew/contracts/mk_stock_csv.md. They were the hidden tests of campaign mk-core-36.

// Crew-written tests: a helper that builds a whole `Finding` takes one argument per
// field, and worked rows print constants to the contract's digits; neither matters in a
// test.
#![allow(clippy::too_many_arguments, clippy::approx_constant)]

use mk_inventory::stock_csv::{read_csv, unit_from, write_csv, Problem, Row, Unit};

fn near(got: Option<f64>, want: f64) -> bool {
    match got {
        Some(v) => (v - want).abs() < 1e-9,
        None => false,
    }
}

fn base(what: &str, qty: u32) -> Row {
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

fn problem(line: usize, why: &str) -> Problem {
    Problem {
        line,
        why: why.to_string(),
    }
}

#[test]
fn a1_bom_is_ignored() {
    let (rows, problems) = read_csv("\u{feff}what,qty\nPly,2\n", Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 1);
    assert!(rows[0].what == "Ply");
    assert!(rows[0].qty == 2);
}

#[test]
fn a2_records_crlf_and_lone_cr() {
    let (rows, problems) = read_csv("what,qty\r\nPly,2\r\nMDF,3\r", Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 2);
    assert!(rows[0].what == "Ply");
    assert!(rows[0].qty == 2);
    assert!(rows[1].what == "MDF");
    assert!(rows[1].qty == 3);

    let (rows2, problems2) = read_csv("what,qty\rPly,2\rMDF,3", Unit::Mm);
    assert!(problems2.is_empty());
    assert!(rows2.len() == 2);
    assert!(rows2[1].what == "MDF");
}

#[test]
fn a3_quoted_field_holds_separator_and_newline() {
    let text = "what,qty\n\"Ply, 18mm\nsheet rack\",2\nMDF,0\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(rows.len() == 1);
    assert!(rows[0].what == "Ply, 18mm\nsheet rack");
    assert!(rows[0].qty == 2);
    assert!(problems.len() == 1);
    assert!(problems[0] == problem(4, "Quantity \"0\" is not a whole number."));
}

#[test]
fn a3_unclosed_quote_ends_at_end() {
    let (rows, problems) = read_csv("what,where\nPly,\"garage", Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 1);
    assert!(rows[0].what == "Ply");
    assert!(rows[0].place.as_deref() == Some("garage"));
}

#[test]
fn a4_semicolon_separator() {
    let text = "what;qty;thickness;width;length;unit\nMDF;3;18;1220;2440;mm\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 1);
    assert!(rows[0].what == "MDF");
    assert!(rows[0].qty == 3);
    assert!(near(rows[0].thickness_mm, 18.0));
    assert!(near(rows[0].width_mm, 1220.0));
    assert!(near(rows[0].length_mm, 2440.0));
    assert!(rows[0].price.is_none());
    assert!(rows[0].currency.is_none());
    assert!(rows[0].place.is_none());
}

#[test]
fn a5_fields_trimmed_outside_quotes() {
    let (rows, problems) = read_csv(" what , qty \n  Ply  , 2 \n", Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 1);
    assert!(rows[0].what == "Ply");
    assert!(rows[0].qty == 2);

    let (rows2, _) = read_csv("what\n\" Ply \"\n", Unit::Mm);
    assert!(rows2.len() == 1);
    assert!(rows2[0].what == " Ply ");
}

#[test]
fn a6_blank_lines_skipped() {
    let (rows, problems) = read_csv("\n\nwhat,qty\n\nPly,2\n\n", Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 1);
    assert!(rows[0].what == "Ply");

    let (_, problems2) = read_csv("\nwhat,qty\n\n,2\n", Unit::Mm);
    assert!(problems2.len() == 1);
    assert!(problems2[0] == problem(4, "No name."));
}

#[test]
fn a6_column_names_case_insensitive() {
    let text =
        "What,QUANTITY,Thick,W,Len,Units,Cost,Currency,Place\nPly,2,18,100,200,mm,3.5,usd,rack\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 1);
    let r = &rows[0];
    assert!(r.what == "Ply");
    assert!(r.qty == 2);
    assert!(near(r.thickness_mm, 18.0));
    assert!(near(r.width_mm, 100.0));
    assert!(near(r.length_mm, 200.0));
    assert!(near(r.price, 3.5));
    assert!(r.currency.as_deref() == Some("USD"));
    assert!(r.place.as_deref() == Some("rack"));
}

#[test]
fn a6_header_synonyms() {
    let text =
        "description,pieces,t,w,l,units,cost,currency,location\nItem,2,18,100,200,mm,3,GBP,shed\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 1);
    let r = &rows[0];
    assert!(r.what == "Item");
    assert!(r.qty == 2);
    assert!(near(r.thickness_mm, 18.0));
    assert!(near(r.width_mm, 100.0));
    assert!(near(r.length_mm, 200.0));
    assert!(near(r.price, 3.0));
    assert!(r.currency.as_deref() == Some("GBP"));
    assert!(r.place.as_deref() == Some("shed"));
}

#[test]
fn a6_repeated_column_takes_first() {
    let (rows, problems) = read_csv("what,name,qty,quantity\nPly,Birch,,3\n", Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 1);
    assert!(rows[0].what == "Ply");
    assert!(rows[0].qty == 1);
}

#[test]
fn a6_no_what_column() {
    let (rows, problems) = read_csv("qty,width\n4,100\n", Unit::Mm);
    assert!(rows.is_empty());
    assert!(problems.len() == 1);
    assert!(
        problems[0]
            == problem(
                1,
                "No column says what each row is (what, name, description or item)."
            )
    );
}

#[test]
fn a6_empty_text_is_no_what() {
    for text in ["", "\n\n  \n"] {
        let (rows, problems) = read_csv(text, Unit::Mm);
        assert!(rows.is_empty());
        assert!(problems.len() == 1);
        assert!(problems[0].line == 1);
        assert!(
            problems[0].why == "No column says what each row is (what, name, description or item)."
        );
    }
}

#[test]
fn a7_bad_qty_and_no_name_line_numbers() {
    let text = "what,qty\nGood,2\n\n,5\nBad qty,1.5\nAlso good,3\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(rows.len() == 2);
    assert!(rows[0].what == "Good");
    assert!(rows[0].qty == 2);
    assert!(rows[1].what == "Also good");
    assert!(rows[1].qty == 3);
    assert!(problems.len() == 2);
    assert!(problems[0] == problem(4, "No name."));
    assert!(problems[1] == problem(5, "Quantity \"1.5\" is not a whole number."));
}

#[test]
fn a7_fewer_fields_and_extra_fields() {
    let text = "what,qty\nPly,2,extra,more\nMDF\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 2);
    assert!(rows[0].qty == 2);
    assert!(rows[0].thickness_mm.is_none());
    assert!(rows[1].what == "MDF");
    assert!(rows[1].qty == 1);
    assert!(rows[1].thickness_mm.is_none());
}

#[test]
fn a8_empty_name() {
    let (rows, problems) = read_csv("what,qty\n\"\",2\n", Unit::Mm);
    assert!(rows.is_empty());
    assert!(problems.len() == 1);
    assert!(problems[0] == problem(2, "No name."));
}

#[test]
fn a9_qty_empty_is_one() {
    let (rows, problems) = read_csv("what,qty\nPly,\n", Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 1);
    assert!(rows[0].qty == 1);
}

#[test]
fn a9_qty_rejects_sign_point_zero() {
    let text = "what,qty\nA,0\nB,-1\nC,2.0\nD,abc\nE,+3\nF, 4 \nG,4294967296\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(rows.len() == 1);
    assert!(rows[0].what == "F");
    assert!(rows[0].qty == 4);
    assert!(problems.len() == 6);
    let want = [
        (2, "Quantity \"0\" is not a whole number."),
        (3, "Quantity \"-1\" is not a whole number."),
        (4, "Quantity \"2.0\" is not a whole number."),
        (5, "Quantity \"abc\" is not a whole number."),
        (6, "Quantity \"+3\" is not a whole number."),
        (8, "Quantity \"4294967296\" is not a whole number."),
    ];
    for (i, (line, why)) in want.iter().enumerate() {
        assert!(problems[i].line == *line);
        assert!(problems[i].why == *why);
    }
}

#[test]
fn a10_unknown_unit_cell() {
    let (rows, problems) = read_csv("what,thickness,unit\nPly,18,furlong\n", Unit::Mm);
    assert!(rows.is_empty());
    assert!(problems.len() == 1);
    assert!(problems[0] == problem(2, "Unit \"furlong\" is not one MakerCAD knows."));
}

#[test]
fn a11_bad_size_names_the_column() {
    let text = "what,thickness,width,length\nA,18mm,100,wide\nB,18mm,bad,100\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(rows.is_empty());
    assert!(problems.len() == 2);
    assert!(problems[0] == problem(2, "Length \"wide\" is not a size."));
    assert!(problems[1] == problem(3, "Width \"bad\" is not a size."));

    let (_, p) = read_csv("what,thickness\nA,thick\n", Unit::Mm);
    assert!(p.len() == 1);
    assert!(p[0] == problem(2, "Thickness \"thick\" is not a size."));
}

#[test]
fn a11_fraction_and_inline_units() {
    let text = "what,thickness\nA,3/4 in\nB,1 1/2 in\nC,3/4\"\nD,18 mm\nE,0.5\nF,6'\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 6);
    assert!(near(rows[0].thickness_mm, 19.05));
    assert!(near(rows[1].thickness_mm, 38.1));
    assert!(near(rows[2].thickness_mm, 19.05));
    assert!(near(rows[3].thickness_mm, 18.0));
    assert!(near(rows[4].thickness_mm, 0.5));
    assert!(near(rows[5].thickness_mm, 1828.8));
}

#[test]
fn a11_unknown_inline_unit() {
    let (rows, problems) = read_csv("what,thickness\nA,18 furlongs\n", Unit::Mm);
    assert!(rows.is_empty());
    assert!(problems.len() == 1);
    assert!(problems[0] == problem(2, "Thickness \"18 furlongs\" is not a size."));
}

#[test]
fn a12_price_thousands_and_symbols() {
    let text = "what,price\nA,\"$1,234.50\"\nB,\"£ 12.00\"\nC,€7\nD,\"1,234\"\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 4);
    assert!(near(rows[0].price, 1234.5));
    assert!(near(rows[1].price, 12.0));
    assert!(near(rows[2].price, 7.0));
    assert!(near(rows[3].price, 1234.0));
}

#[test]
fn a12_bad_price() {
    let text = "what,price\nA,\"12,50\"\nB,$\nC,1.2.3\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(rows.is_empty());
    assert!(problems.len() == 3);
    assert!(problems[0] == problem(2, "Price \"12,50\" is not a number."));
    assert!(problems[1] == problem(3, "Price \"$\" is not a number."));
    assert!(problems[2] == problem(4, "Price \"1.2.3\" is not a number."));
}

#[test]
fn a13_unit_cell_beats_default() {
    let (rows, problems) = read_csv("what,length,unit\nPost,8,ft\n", Unit::Mm);
    assert!(problems.is_empty());
    assert!(near(rows[0].length_mm, 2438.4));
}

#[test]
fn a13_default_unit_used() {
    let (a, _) = read_csv("what,length\nPost,8\n", Unit::Ft);
    assert!(near(a[0].length_mm, 2438.4));
    let (b, _) = read_csv("what,length\nPost,8\n", Unit::Cm);
    assert!(near(b[0].length_mm, 80.0));
    let (c, _) = read_csv("what,length\nPost,8\n", Unit::In);
    assert!(near(c[0].length_mm, 203.2));
    let (d, _) = read_csv("what,length\nPost,8\n", Unit::M);
    assert!(near(d[0].length_mm, 8000.0));
}

#[test]
fn a14_currency_three_letters() {
    let text = "what,currency\nA,usd\nB,US\nC,US1\nD,\nE,eur\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 5);
    assert!(rows[0].currency.as_deref() == Some("USD"));
    assert!(rows[1].currency.is_none());
    assert!(rows[2].currency.is_none());
    assert!(rows[3].currency.is_none());
    assert!(rows[4].currency.as_deref() == Some("EUR"));
}

#[test]
fn a15_place() {
    let (rows, problems) = read_csv("what,where\nA,garage / rack\nB,\n", Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows[0].place.as_deref() == Some("garage / rack"));
    assert!(rows[1].place.is_none());
}

#[test]
fn a16_write_header_and_units() {
    let rows = vec![Row {
        thickness_mm: Some(18.0),
        width_mm: Some(1220.0),
        length_mm: Some(2440.0),
        ..base("Ply", 2)
    }];
    assert!(
        write_csv(&rows, Unit::Mm)
            == "what,qty,thickness,width,length,unit,price,currency,where\nPly,2,18,1220,2440,mm,,,\n"
    );
    assert!(
        write_csv(&rows, Unit::Cm)
            == "what,qty,thickness,width,length,unit,price,currency,where\nPly,2,1.8,122,244,cm,,,\n"
    );
    assert!(
        write_csv(&rows, Unit::Ft)
            == "what,qty,thickness,width,length,unit,price,currency,where\nPly,2,0.059,4.003,8.005,ft,,,\n"
    );
}

#[test]
fn a17_numbers_at_most_three_decimals() {
    let rows = vec![Row {
        thickness_mm: Some(0.0004),
        width_mm: Some(1.23456),
        length_mm: Some(18.0),
        price: Some(0.75),
        ..base("Ply", 1)
    }];
    assert!(
        write_csv(&rows, Unit::Mm)
            == "what,qty,thickness,width,length,unit,price,currency,where\nPly,1,0,1.235,18,mm,0.75,,\n"
    );
}

#[test]
fn a17_none_and_nonfinite_are_empty() {
    let rows = vec![Row {
        thickness_mm: Some(f64::NAN),
        width_mm: Some(f64::INFINITY),
        length_mm: None,
        price: Some(f64::NEG_INFINITY),
        ..base("Ply", 1)
    }];
    assert!(
        write_csv(&rows, Unit::Mm)
            == "what,qty,thickness,width,length,unit,price,currency,where\nPly,1,,,,mm,,,\n"
    );
}

#[test]
fn a18_quoting_written() {
    let rows = vec![Row {
        what: "Ply \"B\", 18mm".to_string(),
        price: Some(1.5),
        currency: Some("USD".to_string()),
        place: Some("garage, rack".to_string()),
        ..base("", 2)
    }];
    let text = write_csv(&rows, Unit::Mm);
    assert!(text
        == "what,qty,thickness,width,length,unit,price,currency,where\n\"Ply \"\"B\"\", 18mm\",2,,,,mm,1.5,USD,\"garage, rack\"\n");
    let (back, problems) = read_csv(&text, Unit::Mm);
    assert!(problems.is_empty());
    assert!(back.len() == 1);
    assert!(back[0].what == "Ply \"B\", 18mm");
    assert!(back[0].place.as_deref() == Some("garage, rack"));
}

#[test]
fn a19_round_trip_inches() {
    let rows = vec![Row {
        what: "Oak, 1 1/2 in".to_string(),
        qty: 2,
        thickness_mm: Some(38.1),
        width_mm: Some(88.9),
        length_mm: Some(2438.4),
        price: Some(12.5),
        currency: Some("USD".to_string()),
        place: Some("garage / rack".to_string()),
    }];
    let text = write_csv(&rows, Unit::In);
    assert!(text
        == "what,qty,thickness,width,length,unit,price,currency,where\n\"Oak, 1 1/2 in\",2,1.5,3.5,96,in,12.5,USD,garage / rack\n");
    let (back, problems) = read_csv(&text, Unit::In);
    assert!(problems.is_empty());
    assert!(back.len() == 1);
    assert!(back[0].what == "Oak, 1 1/2 in");
    assert!(back[0].qty == 2);
    assert!(near(back[0].thickness_mm, 38.1));
    assert!(near(back[0].width_mm, 88.9));
    assert!(near(back[0].length_mm, 2438.4));
    assert!(near(back[0].price, 12.5));
    assert!(back[0].currency.as_deref() == Some("USD"));
    assert!(back[0].place.as_deref() == Some("garage / rack"));
}

#[test]
fn a19_round_trip_mm() {
    let rows = vec![Row {
        thickness_mm: Some(18.0),
        width_mm: Some(1220.0),
        length_mm: Some(2438.4),
        price: Some(64.0),
        currency: Some("EUR".to_string()),
        place: Some("rack".to_string()),
        ..base("Birch ply", 4)
    }];
    let text = write_csv(&rows, Unit::Mm);
    let (back, problems) = read_csv(&text, Unit::Mm);
    assert!(problems.is_empty());
    assert!(back.len() == 1);
    assert!(near(back[0].thickness_mm, 18.0));
    assert!(near(back[0].width_mm, 1220.0));
    assert!(near(back[0].length_mm, 2438.4));
    assert!(near(back[0].price, 64.0));
    assert!(back[0].currency.as_deref() == Some("EUR"));
    assert!(back[0].place.as_deref() == Some("rack"));
}

#[test]
fn a20_unit_from_words() {
    let cases = [
        ("mm", Some(Unit::Mm)),
        ("MM", Some(Unit::Mm)),
        (" cm ", Some(Unit::Cm)),
        ("m", Some(Unit::M)),
        ("in", Some(Unit::In)),
        ("inch", Some(Unit::In)),
        ("Inches", Some(Unit::In)),
        ("\"", Some(Unit::In)),
        ("ft", Some(Unit::Ft)),
        ("foot", Some(Unit::Ft)),
        ("feet", Some(Unit::Ft)),
        ("'", Some(Unit::Ft)),
        ("metre", None),
        ("", None),
    ];
    for (word, want) in cases {
        assert!(unit_from(word) == want);
    }
}

#[test]
fn a21_never_panics() {
    let inputs = [
        "",
        "\n",
        "\"",
        "\"\"",
        "what",
        "what\n",
        "what,thickness\nPly,\"",
        "what,thickness\nPly,1e309",
        "what,thickness\nPly,NaN",
        "what,thickness\nPly,inf",
        "what,price\nPly,$",
        "what,qty\nA,999999999999999999999999",
        "\u{feff}",
        ",,,,\n,,,,\n",
        "what\n\"a\"\"b\"\n",
        "what,thickness\nPly,1/0",
        "what,thickness\nPly,0/0",
        "what,thickness\nPly,999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999",
    ];
    for text in inputs {
        let _ = read_csv(text, Unit::Mm);
    }
    assert!(
        write_csv(&[], Unit::Mm) == "what,qty,thickness,width,length,unit,price,currency,where\n"
    );
}

#[test]
fn e_supplier_bom_sheet() {
    let text = "\u{feff}Name,Quantity,Thickness,Width,Length,Unit,Price,Where\n\"Birch ply, 18 mm\",4,18,1220,2440,mm,\"64.00\",garage / sheet rack\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 1);
    let want = Row {
        what: "Birch ply, 18 mm".to_string(),
        qty: 4,
        thickness_mm: Some(18.0),
        width_mm: Some(1220.0),
        length_mm: Some(2440.0),
        price: Some(64.0),
        currency: None,
        place: Some("garage / sheet rack".to_string()),
    };
    assert!(rows[0] == want);
}

#[test]
fn e_maker_inches_board_list() {
    let text = "what,qty,thickness,width,length,unit,price,currency,where\nOak board,2,1 1/2,3 1/2,96,in,12.5,USD,garage\nPine board,1,3/4,5 1/2,72,in,8.25,,garage\n";
    let (rows, problems) = read_csv(text, Unit::Mm);
    assert!(problems.is_empty());
    assert!(rows.len() == 2);
    assert!(rows[0].what == "Oak board");
    assert!(rows[0].qty == 2);
    assert!(near(rows[0].thickness_mm, 38.1));
    assert!(near(rows[0].width_mm, 88.9));
    assert!(near(rows[0].length_mm, 2438.4));
    assert!(near(rows[0].price, 12.5));
    assert!(rows[0].currency.as_deref() == Some("USD"));
    assert!(rows[0].place.as_deref() == Some("garage"));
    assert!(rows[1].what == "Pine board");
    assert!(near(rows[1].thickness_mm, 19.05));
    assert!(near(rows[1].width_mm, 139.7));
    assert!(near(rows[1].length_mm, 1828.8));
    assert!(near(rows[1].price, 8.25));
    assert!(rows[1].currency.is_none());
    assert!(rows[1].place.as_deref() == Some("garage"));
}
