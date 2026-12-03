//! Stock CSV in and out (doc 20 step 4): a spreadsheet of boards and sheets becomes rows.
//!
//! Written by Qwen (the Crew, campaign mk-core-36, 2026-12-03; relayed from Hoss) from the
//! contract crew/contracts/mk_stock_csv.md (ATLAS-api-harness), which Gordon wrote himself as a PA
//! (the contract, the reference and the hidden tests).

/// Millimetres in one inch (doc: 1 in = 25.4 mm).
pub const MM_PER_INCH: f64 = 25.4;
/// Millimetres in one foot (doc: 1 ft = 304.8 mm).
pub const MM_PER_FOOT: f64 = 304.8;
/// Millimetres in one centimetre (v1 starting value, to tune).
pub const MM_PER_CM: f64 = 10.0;
/// Millimetres in one metre (v1 starting value, to tune).
pub const MM_PER_M: f64 = 1000.0;
/// Decimal places written for a size or a price (v1 starting value, to tune).
pub const MAX_DECIMALS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Mm,
    Cm,
    M,
    In,
    Ft,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub what: String,
    pub qty: u32,
    pub thickness_mm: Option<f64>,
    pub width_mm: Option<f64>,
    pub length_mm: Option<f64>,
    pub price: Option<f64>,
    pub currency: Option<String>,
    pub place: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub line: usize,
    pub why: String,
}

/// Recognises a unit word (trimmed, case-insensitive).
pub fn unit_from(word: &str) -> Option<Unit> {
    let w = word.trim().to_ascii_lowercase();
    match w.as_str() {
        "mm" => Some(Unit::Mm),
        "cm" => Some(Unit::Cm),
        "m" => Some(Unit::M),
        "in" | "inch" | "inches" | "\"" => Some(Unit::In),
        "ft" | "foot" | "feet" | "'" => Some(Unit::Ft),
        _ => None,
    }
}

fn factor(unit: Unit) -> f64 {
    match unit {
        Unit::Mm => 1.0,
        Unit::Cm => MM_PER_CM,
        Unit::M => MM_PER_M,
        Unit::In => MM_PER_INCH,
        Unit::Ft => MM_PER_FOOT,
    }
}

// ---------- helpers for parsing ----------

fn trim_ws(s: &str) -> &str {
    s.trim_matches(|c| c == ' ' || c == '\t')
}

// A5: the first non-blank line (spaces and tabs aside) decides the separator.
fn first_nonblank_line(text: &str) -> Option<&str> {
    text.split(['\n', '\r'])
        .find(|&line| !trim_ws(line).is_empty())
        .map(|v| v as _)
}

// A5: separator from a line.
fn detect_separator(line: &str) -> char {
    let has_semicolon = line.contains(';');
    let has_comma = line.contains(',');
    if has_semicolon && !has_comma {
        ';'
    } else {
        ','
    }
}

// A2/A3: cut records at LF/CR outside quoted stretches. A quote opens a stretch
// only at the start of a field (record start or just after the separator, spaces
// and tabs aside); any other quote is an ordinary character. Every line break,
// inside or outside quotes, advances the line counter by one.
fn split_records_simple(text: &str, sep: char) -> Vec<(usize, String)> {
    let mut records = Vec::new();
    let mut line = 1usize;
    let mut start_line = 1usize;
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut field_start = true;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if let Some('"') = chars.peek() {
                    cur.push('"');
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                    cur.push(ch);
                }
            } else if ch == '\r' {
                cur.push('\r');
                let is_crlf = chars.peek() == Some(&'\n');
                if is_crlf {
                    chars.next();
                    cur.push('\n');
                }
                line += 1;
            } else if ch == '\n' {
                cur.push('\n');
                line += 1;
            } else {
                cur.push(ch);
            }
        } else {
            match ch {
                '"' if field_start => {
                    in_quotes = true;
                    field_start = false;
                    cur.push(ch);
                }
                '\r' => {
                    let is_crlf = chars.peek() == Some(&'\n');
                    if is_crlf {
                        chars.next();
                    }
                    line += 1;
                    records.push((start_line, cur.clone()));
                    cur.clear();
                    start_line = line;
                    field_start = true;
                }
                '\n' => {
                    line += 1;
                    records.push((start_line, cur.clone()));
                    cur.clear();
                    start_line = line;
                    field_start = true;
                }
                c if c == sep => {
                    cur.push(ch);
                    field_start = true;
                }
                c if c == ' ' || c == '\t' => {
                    cur.push(ch);
                }
                _ => {
                    cur.push(ch);
                    field_start = false;
                }
            }
        }
    }
    records.push((start_line, cur));
    records
}

// A5: build a field's value from its raw text.
fn parse_field(field: &str) -> String {
    let s = trim_ws(field);
    if s.starts_with('"') {
        let mut out = String::new();
        let mut chars = s.chars();
        chars.next();
        while let Some(ch) = chars.next() {
            if ch == '"' {
                if let Some('"') = chars.clone().next() {
                    out.push('"');
                    chars.next();
                } else {
                    break;
                }
            } else {
                out.push(ch);
            }
        }
        let rest: String = chars.collect();
        out.push_str(trim_ws(&rest));
        out
    } else {
        trim_ws(s).to_string()
    }
}

// A3/A5: cut a record into fields at the separator, outside quotes. A quote
// opens a stretch only at the start of a field; any other quote is ordinary.
fn split_fields(record: &str, sep: char) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut field_start = true;
    let mut chars = record.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if let Some('"') = chars.peek() {
                    cur.push('"');
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                    cur.push(ch);
                }
            } else {
                cur.push(ch);
            }
        } else {
            match ch {
                '"' if field_start => {
                    in_quotes = true;
                    field_start = false;
                    cur.push(ch);
                }
                c if c == sep => {
                    fields.push(parse_field(&cur));
                    cur.clear();
                    field_start = true;
                }
                c if c == ' ' || c == '\t' => {
                    cur.push(ch);
                }
                _ => {
                    cur.push(ch);
                    field_start = false;
                }
            }
        }
    }
    fields.push(parse_field(&cur));
    fields
}

use std::collections::HashMap;

fn map_header(fields: &[String]) -> HashMap<&'static str, usize> {
    let mut map = HashMap::new();
    for (i, f) in fields.iter().enumerate() {
        let lowered = f.to_ascii_lowercase();
        let col = match lowered.as_str() {
            "what" | "name" | "description" | "item" => "what",
            "qty" | "quantity" | "count" | "pieces" => "qty",
            "thickness" | "thick" | "t" => "thickness",
            "width" | "w" => "width",
            "length" | "len" | "l" => "length",
            "unit" | "units" => "unit",
            "price" | "cost" | "each" => "price",
            "currency" => "currency",
            "where" | "place" | "location" => "where",
            _ => continue,
        };
        if !map.contains_key(col) {
            map.insert(col, i);
        }
    }
    map
}

// A9: quantity.
fn parse_qty(text: &str) -> Result<u32, String> {
    if text.is_empty() {
        return Ok(1);
    }
    if !text.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("Quantity \"{}\" is not a whole number.", text));
    }
    match text.parse::<u32>() {
        Ok(v) if v >= 1 => Ok(v),
        _ => Err(format!("Quantity \"{}\" is not a whole number.", text)),
    }
}

// A11: plain decimal = only ASCII digits and at most one '.', at least one digit.
fn is_plain_decimal(s: &str) -> bool {
    let mut dots = 0;
    let mut digits = 0;
    for c in s.chars() {
        if c.is_ascii_digit() {
            digits += 1;
        } else if c == '.' {
            dots += 1;
        } else {
            return false;
        }
    }
    dots <= 1 && digits >= 1
}

// A11/A13: parse a size cell.
fn parse_size(
    text: &str,
    row_unit: Option<Unit>,
    default: Unit,
    field_name: &str,
) -> Result<Option<f64>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let (num_part, unit_part) = if t.ends_with('"') || t.ends_with('\'') {
        let unit_char = t.chars().last().unwrap();
        let num = t[..t.len() - 1].trim();
        (num, unit_char.to_string())
    } else {
        let mut idx = t.len();
        while idx > 0 && t.as_bytes()[idx - 1].is_ascii_alphabetic() {
            idx -= 1;
        }
        let (num, unit) = t.split_at(idx);
        (num.trim(), unit.trim().to_string())
    };
    let err = || format!("{} \"{}\" is not a size.", field_name, text);
    let value = if let Some(_pos) = num_part.find('/') {
        // A11 fraction: a/b or w a/b (whitespace between w and a/b).
        let parts: Vec<&str> = num_part.split('/').collect();
        if parts.len() != 2 {
            return Err(err());
        }
        let (left, right) = (parts[0], parts[1]);
        let left_parts: Vec<&str> = left.split_whitespace().collect();
        let (whole, numer) = if left_parts.len() == 2 {
            (left_parts[0], left_parts[1])
        } else if left_parts.len() == 1 {
            ("0", left_parts[0])
        } else {
            return Err(err());
        };
        for p in [whole, numer, right] {
            if p.is_empty() || !p.chars().all(|c| c.is_ascii_digit()) {
                return Err(err());
            }
        }
        let whole: f64 = whole.parse().unwrap();
        let numer: f64 = numer.parse().unwrap();
        let denom: f64 = right.parse().unwrap();
        if denom == 0.0 {
            return Err(err());
        }
        whole + numer / denom
    } else {
        if !is_plain_decimal(num_part) {
            return Err(err());
        }
        num_part.parse::<f64>().map_err(|_| err())?
    };
    let unit = if !unit_part.is_empty() {
        unit_from(&unit_part).ok_or_else(err)?
    } else if let Some(u) = row_unit {
        u
    } else {
        default
    };
    let mm = value * factor(unit);
    if !mm.is_finite() {
        return Err(err());
    }
    Ok(Some(mm))
}

// A12: parse a price.
fn parse_price(text: &str) -> Result<Option<f64>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    // A12: drop one leading $, pound or euro sign (char-safe, not byte slicing).
    let s = t
        .strip_prefix('$')
        .or_else(|| t.strip_prefix('\u{00A3}'))
        .or_else(|| t.strip_prefix('\u{20AC}'))
        .unwrap_or(t)
        .trim();
    let mut cleaned = String::new();
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == ',' {
            let mut digits = String::new();
            for _ in 0..3 {
                if let Some(d) = chars.peek() {
                    if d.is_ascii_digit() {
                        digits.push(*d);
                        chars.next();
                    } else {
                        break;
                    }
                }
            }
            if digits.len() == 3 && chars.peek().is_none_or(|c| !c.is_ascii_digit()) {
                cleaned.push_str(&digits);
            } else {
                return Err(format!("Price \"{}\" is not a number.", text));
            }
        } else {
            cleaned.push(ch);
        }
    }
    if !is_plain_decimal(&cleaned) {
        return Err(format!("Price \"{}\" is not a number.", text));
    }
    let val: f64 = cleaned
        .parse()
        .map_err(|_| format!("Price \"{}\" is not a number.", text))?;
    if !val.is_finite() {
        return Err(format!("Price \"{}\" is not a number.", text));
    }
    Ok(Some(val))
}

// A14: currency.
fn parse_currency(text: &str) -> Option<String> {
    let t = text.trim();
    if t.len() == 3 && t.chars().all(|c| c.is_ascii_alphabetic()) {
        Some(t.to_ascii_uppercase())
    } else {
        None
    }
}

// A15: place.
fn parse_place(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

// A17: round to MAX_DECIMALS, trim trailing zeros and dot.
fn fmt_number(val: f64) -> String {
    let mult = 10_f64.powi(MAX_DECIMALS as i32);
    let rounded = (val * mult).round() / mult;
    let mut s = format!("{:.*}", MAX_DECIMALS, rounded);
    while s.contains('.') && s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s
}

// A18: quote a field if it holds a separator, quote, CR or LF.
fn quote_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\r') || s.contains('\n') {
        let mut out = String::from("\"");
        for ch in s.chars() {
            if ch == '"' {
                out.push_str("\"\"");
            } else {
                out.push(ch);
            }
        }
        out.push('"');
        out
    } else {
        s.to_string()
    }
}

// ---------- public functions ----------

/// Reads a stock CSV; each bad record gives one Problem at its 1-based start line.
pub fn read_csv(text: &str, default_unit: Unit) -> (Vec<Row>, Vec<Problem>) {
    // A1: strip one leading BOM (char-safe).
    let txt = text.strip_prefix('\u{feff}').unwrap_or(text);
    // A5: the first non-blank line decides the separator before records are cut.
    let separator = match first_nonblank_line(txt) {
        Some(line) => detect_separator(line),
        None => ',',
    };
    let records = split_records_simple(txt, separator);
    let mut header_idx = None;
    for (i, (_, rec)) in records.iter().enumerate() {
        if trim_ws(rec).is_empty() {
            continue;
        }
        header_idx = Some(i);
        break;
    }
    let mut problems = Vec::new();
    let mut rows = Vec::new();
    if header_idx.is_none() {
        problems.push(Problem {
            line: 1,
            why: "No column says what each row is (what, name, description or item).".to_string(),
        });
        return (rows, problems);
    }
    let header_i = header_idx.unwrap();
    let (_, header_rec) = &records[header_i];
    let header_fields_raw = split_fields(header_rec, separator);
    let header_fields: Vec<String> = header_fields_raw
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .collect();
    let col_map = map_header(&header_fields);
    if !col_map.contains_key("what") {
        problems.push(Problem {
            line: 1,
            why: "No column says what each row is (what, name, description or item).".to_string(),
        });
        return (rows, problems);
    }
    for (_i, (line_num, rec)) in records.iter().enumerate().skip(header_i + 1) {
        // A4: blank records are skipped.
        if trim_ws(rec).is_empty() {
            continue;
        }
        let fields_raw = split_fields(rec, separator);
        let mut fields = fields_raw.clone();
        while fields.len() < header_fields.len() {
            fields.push(String::new());
        }
        let get = |col: &str| {
            col_map
                .get(col)
                .map(|&idx| fields.get(idx).cloned().unwrap_or_default())
                .unwrap_or_default()
        };
        // A8: name.
        let what_raw = get("what");
        let what = what_raw.clone();
        if what.trim().is_empty() {
            problems.push(Problem {
                line: *line_num,
                why: "No name.".to_string(),
            });
            continue;
        }
        // A9: quantity.
        let qty_raw = get("qty");
        let qty = match parse_qty(&qty_raw) {
            Ok(v) => v,
            Err(msg) => {
                problems.push(Problem {
                    line: *line_num,
                    why: msg,
                });
                continue;
            }
        };
        // A10: unit cell.
        let unit_raw = get("unit");
        let row_unit = if !unit_raw.trim().is_empty() {
            match unit_from(&unit_raw) {
                Some(u) => Some(u),
                None => {
                    problems.push(Problem {
                        line: *line_num,
                        why: format!("Unit \"{}\" is not one MakerCAD knows.", unit_raw),
                    });
                    continue;
                }
            }
        } else {
            None
        };
        // A11: size cells in order thickness, width, length.
        let thickness = match parse_size(&get("thickness"), row_unit, default_unit, "Thickness") {
            Ok(v) => v,
            Err(msg) => {
                problems.push(Problem {
                    line: *line_num,
                    why: msg,
                });
                continue;
            }
        };
        let width = match parse_size(&get("width"), row_unit, default_unit, "Width") {
            Ok(v) => v,
            Err(msg) => {
                problems.push(Problem {
                    line: *line_num,
                    why: msg,
                });
                continue;
            }
        };
        let length = match parse_size(&get("length"), row_unit, default_unit, "Length") {
            Ok(v) => v,
            Err(msg) => {
                problems.push(Problem {
                    line: *line_num,
                    why: msg,
                });
                continue;
            }
        };
        // A12: price.
        let price = match parse_price(&get("price")) {
            Ok(v) => v,
            Err(msg) => {
                problems.push(Problem {
                    line: *line_num,
                    why: msg,
                });
                continue;
            }
        };
        // A14: currency.
        let currency = parse_currency(&get("currency"));
        // A15: place.
        let place = parse_place(&get("where"));
        rows.push(Row {
            what,
            qty,
            thickness_mm: thickness,
            width_mm: width,
            length_mm: length,
            price,
            currency,
            place,
        });
    }
    (rows, problems)
}

/// Writes the fixed header and one line per row, sizes converted into `unit`.
pub fn write_csv(rows: &[Row], unit: Unit) -> String {
    let mut out = String::new();
    out.push_str("what,qty,thickness,width,length,unit,price,currency,where\n");
    let unit_str = match unit {
        Unit::Mm => "mm",
        Unit::Cm => "cm",
        Unit::M => "m",
        Unit::In => "in",
        Unit::Ft => "ft",
    };
    for row in rows {
        let mut line = String::new();
        line.push_str(&quote_field(&row.what));
        line.push(',');
        line.push_str(&row.qty.to_string());
        // A16/A17: sizes converted to unit; None or non-finite is empty.
        line.push(',');
        if let Some(mm) = row.thickness_mm {
            if mm.is_finite() {
                line.push_str(&fmt_number(mm / factor(unit)));
            }
        }
        line.push(',');
        if let Some(mm) = row.width_mm {
            if mm.is_finite() {
                line.push_str(&fmt_number(mm / factor(unit)));
            }
        }
        line.push(',');
        if let Some(mm) = row.length_mm {
            if mm.is_finite() {
                line.push_str(&fmt_number(mm / factor(unit)));
            }
        }
        line.push(',');
        line.push_str(unit_str);
        // A16/A17: price not converted; None or non-finite is empty.
        line.push(',');
        if let Some(p) = row.price {
            if p.is_finite() {
                line.push_str(&fmt_number(p));
            }
        }
        line.push(',');
        if let Some(c) = &row.currency {
            line.push_str(c);
        }
        line.push(',');
        if let Some(p) = &row.place {
            line.push_str(&quote_field(p));
        }
        line.push('\n');
        out.push_str(&line);
    }
    out
}
