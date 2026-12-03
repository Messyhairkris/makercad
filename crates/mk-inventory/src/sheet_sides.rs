//! A sheet's two sides, read and written (quick-add rule 5; doc 20 sections 20.5-20.6).
//!
//! Written by Hoss (the Crew, campaign mk-core-37, 2026-12-03; relayed from Qwen, whose provider
//! timed out) from the contract crew/contracts/mk_sheet_sides.md (ATLAS-api-harness), which Gordon
//! wrote himself as a PA (the contract, the reference and the hidden tests).

/// Millimetres in one millimetre (v1 starting value, to tune).
pub const MM_PER_MM: f64 = 1.0;

/// Millimetres in one centimetre (v1 starting value, to tune).
pub const MM_PER_CM: f64 = 10.0;

/// Millimetres in one metre (v1 starting value, to tune).
pub const MM_PER_M: f64 = 1000.0;

/// Millimetres in one inch (v1 starting value, to tune).
pub const MM_PER_INCH: f64 = 25.4;

/// Millimetres in one foot (v1 starting value, to tune).
pub const MM_PER_FOOT: f64 = 304.8;

/// Fractions of an inch that write_sides writes (v1 starting value, to tune).
pub const SIXTEENTHS_PER_INCH: u64 = 16;

/// Longest run of words find_sides tries, longest first. Tuned from 5 to 6 on landing
/// (2026-12-03): the longest sides `write_sides` writes, a whole number and a fraction on each side
/// and the unit (`13 1/8 x 96 1/16 in`), are six words, and Stock & Cut writes a sheet's offcut so.
pub const MAX_SIDES_WORDS: usize = 6;

/// Smallest bare side read as whole feet (v1 starting value, to tune).
pub const BARE_FEET_MIN: f64 = 1.0;

/// Largest bare side read as whole feet (v1 starting value, to tune).
pub const BARE_FEET_MAX: f64 = 12.0;

/// Smallest bare side read as millimetres (v1 starting value, to tune).
pub const BARE_MM_MIN: f64 = 100.0;

/// A sheet's two sides in millimetres, shorter side first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sides {
    pub short_mm: f64,
    pub long_mm: f64,
}

/// Reads a sheet's two sides from one piece of text.
pub fn read_sides(text: &str) -> Option<Sides> {
    // A1 Normalise.
    let mut norm = text.trim().to_ascii_lowercase();
    // Replace multiplication signs and asterisks with 'x'.
    norm = norm.replace(['x', '\u{00D7}', '*'], "x");
    // Replace double-prime and prime with inch/foot symbols.
    norm = norm.replace('\u{2033}', "\"").replace('\u{2032}', "'");

    // A2 Split on `x`.
    let parts: Vec<&str> = norm.split('x').collect();
    if parts.len() != 2 {
        return None;
    }
    let left = parts[0].trim();
    let right = parts[1].trim();
    if left.is_empty() || right.is_empty() {
        return None;
    }

    // Parse each half.
    let (q1, u1_opt) = parse_half(left)?;
    let (q2, u2_opt) = parse_half(right)?;

    // Determine units (A5).
    let (unit1, unit2) = match (u1_opt, u2_opt) {
        (Some(u1), Some(u2)) => (u1, u2),
        (Some(u), None) => (u, u),
        (None, Some(u)) => (u, u),
        (None, None) => {
            // No units on either side.
            let both_whole = is_whole_number_str(left) && is_whole_number_str(right);
            if both_whole {
                // First check for bare feet.
                if (BARE_FEET_MIN..=BARE_FEET_MAX).contains(&q1)
                    && (BARE_FEET_MIN..=BARE_FEET_MAX).contains(&q2)
                {
                    ("ft", "ft")
                } else if q1 >= BARE_MM_MIN && q2 >= BARE_MM_MIN {
                    // Not feet, but both large enough for millimetres.
                    ("mm", "mm")
                } else {
                    return None;
                }
            } else if q1 >= BARE_MM_MIN && q2 >= BARE_MM_MIN {
                ("mm", "mm")
            } else {
                return None;
            }
        }
    };

    // Convert to millimetres (A6).
    let factor1 = unit_factor(unit1);
    let factor2 = unit_factor(unit2);
    let side1 = q1 * factor1;
    let side2 = q2 * factor2;
    if !side1.is_finite() || !side2.is_finite() || side1 <= 0.0 || side2 <= 0.0 {
        return None;
    }
    let (short_mm, long_mm) = if side1 <= side2 {
        (side1, side2)
    } else {
        (side2, side1)
    };
    Some(Sides { short_mm, long_mm })
}

/// Finds the first run of words that reads as a sheet's two sides.
pub fn find_sides(words: &[&str]) -> Option<(Sides, std::ops::Range<usize>)> {
    if words.is_empty() {
        return None;
    }
    for i in 0..words.len() {
        for n in (1..=MAX_SIDES_WORDS).rev() {
            if i + n > words.len() {
                continue;
            }
            let slice = &words[i..i + n];
            let joined = slice.join(" ");
            if let Some(sides) = read_sides(&joined) {
                return Some((sides, i..i + n));
            }
        }
    }
    None
}

/// Writes two sides in millimetres (`metric`) or inches.
pub fn write_sides(sides: Sides, metric: bool) -> String {
    // Guard against non-finite or non-positive values (A11).
    let short = if sides.short_mm.is_finite() && sides.short_mm > 0.0 {
        sides.short_mm
    } else {
        0.0
    };
    let long = if sides.long_mm.is_finite() && sides.long_mm > 0.0 {
        sides.long_mm
    } else {
        0.0
    };

    if metric {
        // A8
        let s = short.floor() as i64;
        let l = long.floor() as i64;
        format!("{} x {} mm", s, l)
    } else {
        // A9
        let short_str = format_inch_side(short);
        let long_str = format_inch_side(long);
        format!("{} x {} in", short_str, long_str)
    }
}

/* ---------- private helpers ---------- */

fn parse_half(half: &str) -> Option<(f64, Option<&'static str>)> {
    // A4 Unit and half.
    // Units ordered longest first.
    const UNITS: &[(&str, &str)] = &[
        ("inches", "in"),
        ("inch", "in"),
        ("feet", "ft"),
        ("foot", "ft"),
        ("mm", "mm"),
        ("cm", "cm"),
        ("ft", "ft"),
        ("in", "in"),
        ("m", "m"),
        ("\"", "in"),
        ("'", "ft"),
    ];
    for &(unit, canonical) in UNITS {
        if let Some(qty_part) = half.strip_suffix(unit) {
            let qty = parse_quantity(qty_part.trim_end())?;
            return Some((qty, Some(canonical)));
        }
    }
    // No unit.
    let qty = parse_quantity(half)?;
    Some((qty, None))
}

fn parse_quantity(s: &str) -> Option<f64> {
    // A3 Quantity.
    // Mixed number: whole space fraction.
    if let Some(space_idx) = s.find(' ') {
        let (whole_str, frac_str) = s.split_at(space_idx);
        let frac_str = frac_str.trim_start();
        if !whole_str.is_empty() && !frac_str.is_empty() && frac_str.contains('/') {
            let whole: f64 = whole_str.parse().ok()?;
            let frac = parse_fraction(frac_str)?;
            return Some(whole + frac);
        }
    }
    // Fraction only.
    if s.contains('/') && !s.contains(' ') {
        return parse_fraction(s);
    }
    // Decimal (including leading/trailing dot).
    if s.chars().all(|c| c.is_ascii_digit() || c == '.')
        && s.matches('.').count() <= 1
        && s.chars().any(|c| c.is_ascii_digit())
    {
        // Allow ".5" or "5."
        let parsed: f64 = s.parse().ok()?;
        return Some(parsed);
    }
    None
}

fn parse_fraction(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.split('/').collect();
    if parts.len() != 2 {
        return None;
    }
    let num: f64 = parts[0].parse().ok()?;
    let den: f64 = parts[1].parse().ok()?;
    if den == 0.0 {
        return None;
    }
    Some(num / den)
}

fn is_whole_number_str(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

fn unit_factor(unit: &str) -> f64 {
    match unit {
        "mm" => MM_PER_MM,
        "cm" => MM_PER_CM,
        "m" => MM_PER_M,
        "in" => MM_PER_INCH,
        "ft" => MM_PER_FOOT,
        _ => 1.0, // should never happen
    }
}

fn format_inch_side(mm: f64) -> String {
    // A9: round down to sixteenths.
    let n = ((mm * SIXTEENTHS_PER_INCH as f64) / MM_PER_INCH).floor() as u64;
    let whole = n / SIXTEENTHS_PER_INCH;
    let mut rem = n % SIXTEENTHS_PER_INCH;
    if rem == 0 {
        return whole.to_string();
    }
    // Reduce fraction.
    let g = gcd(rem, SIXTEENTHS_PER_INCH);
    rem /= g;
    let den = SIXTEENTHS_PER_INCH / g;
    if whole == 0 {
        format!("{}/{}", rem, den)
    } else {
        format!("{} {}/{}", whole, rem, den)
    }
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}
