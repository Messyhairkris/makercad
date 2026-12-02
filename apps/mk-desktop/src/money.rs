//! Prices as people write them (doc 20 §20.9): "$3.40", "£52", "3,50 €", "4.10 EUR". The
//! currency is kept as it was written, a symbol or a code, and nothing is converted: two
//! currencies are two totals. Nothing here looks anything up.

/// An amount of money in a currency as written ("$", "£", "EUR"; "" when none was).
#[derive(Clone, Debug, PartialEq)]
pub struct Money {
    pub amount: f64,
    pub currency: String,
}

/// The currency symbols read before or after a number.
const SYMBOLS: [char; 5] = ['$', '\u{a3}', '\u{20ac}', '\u{a5}', '\u{20b9}'];

/// Reads a price. Rules, in order:
/// 1. Nothing typed is no price.
/// 2. A currency symbol at the start or the end is the currency.
/// 3. Else three letters at the start or the end ("EUR", "usd") are the currency, in capitals.
/// 4. The rest is the number: spaces are dropped; with both "," and ".", the "," groups
///    thousands; a lone "," with one or two digits after it is the decimal point, else it groups
///    thousands.
/// 5. A number that is not 0 or more is no price.
pub fn read(text: &str) -> Option<Money> {
    let mut rest = text.trim().to_string();
    if rest.is_empty() {
        return None;
    }
    let mut currency = String::new();
    if let Some(c) = rest.chars().next().filter(|c| SYMBOLS.contains(c)) {
        currency = c.to_string();
        rest = rest[c.len_utf8()..].trim().to_string();
    } else if let Some(c) = rest.chars().last().filter(|c| SYMBOLS.contains(c)) {
        currency = c.to_string();
        rest = rest[..rest.len() - c.len_utf8()].trim().to_string();
    } else {
        let letters = |s: &str| s.len() == 3 && s.chars().all(|c| c.is_ascii_alphabetic());
        let end = rest.len().saturating_sub(3);
        if rest.len() > 3 && rest.is_char_boundary(3) && letters(&rest[..3]) {
            currency = rest[..3].to_ascii_uppercase();
            rest = rest[3..].trim().to_string();
        } else if rest.len() > 3 && rest.is_char_boundary(end) && letters(&rest[end..]) {
            currency = rest[rest.len() - 3..].to_ascii_uppercase();
            rest = rest[..rest.len() - 3].trim().to_string();
        }
    }
    let mut number: String = rest.chars().filter(|c| !c.is_whitespace()).collect();
    if number.contains(',') && number.contains('.') {
        number = number.replace(',', "");
    } else if let Some(at) = number.find(',') {
        let after = number.len() - at - 1;
        number = if number.matches(',').count() == 1 && (1..=2).contains(&after) {
            number.replace(',', ".")
        } else {
            number.replace(',', "")
        };
    }
    let amount: f64 = number.parse().ok()?;
    (amount.is_finite() && amount >= 0.0).then_some(Money { amount, currency })
}

/// An amount as a person reads it: "$3.40", "£52.00", "3.50 EUR", "3.40". Nothing is "$0.00",
/// never "$-0.00" (a sum of no amounts is minus zero in Rust's floats).
pub fn say(amount: f64, currency: &str) -> String {
    let amount = if amount.abs() < 0.005 { 0.0 } else { amount };
    let symbol = currency.chars().count() == 1;
    match (currency.is_empty(), symbol) {
        (true, _) => format!("{amount:.2}"),
        (false, true) => format!("{currency}{amount:.2}"),
        (false, false) => format!("{amount:.2} {currency}"),
    }
}

impl Money {
    /// "$3.40".
    pub fn words(&self) -> String {
        say(self.amount, &self.currency)
    }

    /// This much, `n` times.
    pub fn times(&self, n: f64) -> Money {
        Money {
            amount: self.amount * n,
            currency: self.currency.clone(),
        }
    }
}

/// Adds amounts up, one total per currency, in the order each currency first appears.
pub fn totals<'a>(amounts: impl IntoIterator<Item = &'a Money>) -> Vec<Money> {
    let mut out: Vec<Money> = Vec::new();
    for m in amounts {
        match out.iter_mut().find(|t| t.currency == m.currency) {
            Some(t) => t.amount += m.amount,
            None => out.push(m.clone()),
        }
    }
    out
}

/// The symbols that stand for a currency code, as people write them.
const CODES: [(&str, &str); 5] = [
    ("$", "USD"),
    ("\u{a3}", "GBP"),
    ("\u{20ac}", "EUR"),
    ("\u{a5}", "JPY"),
    ("\u{20b9}", "INR"),
];

/// The code a currency as written stands for ("$" is "USD"); a code is itself, in capitals.
pub fn code(currency: &str) -> String {
    let c = currency.trim();
    CODES
        .iter()
        .find(|(symbol, _)| *symbol == c)
        .map_or_else(|| c.to_uppercase(), |(_, code)| (*code).to_string())
}

/// The symbol for a code ("USD" is "$"), else the code itself.
pub fn symbol(code: &str) -> String {
    let c = code.trim().to_uppercase();
    CODES
        .iter()
        .find(|(_, k)| *k == c)
        .map_or(c, |(symbol, _)| (*symbol).to_string())
}

/// Whether two currencies as written are the same one ("$" and "usd").
pub fn same(a: &str, b: &str) -> bool {
    code(a) == code(b)
}

/// Totals as words: "$18.20", "$18.20 and £4.00".
pub fn say_totals(totals: &[Money]) -> String {
    totals
        .iter()
        .map(Money::words)
        .collect::<Vec<_>>()
        .join(" and ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_as(text: &str) -> Option<(f64, String)> {
        read(text).map(|m| (m.amount, m.currency))
    }

    #[test]
    fn a_price_is_read_the_way_it_is_written() {
        assert_eq!(read_as("$3.40"), Some((3.4, "$".into())));
        assert_eq!(read_as(" \u{a3} 52 "), Some((52.0, "\u{a3}".into())));
        assert_eq!(read_as("3,50 \u{20ac}"), Some((3.5, "\u{20ac}".into())));
        assert_eq!(read_as("4.10 eur"), Some((4.1, "EUR".into())));
        assert_eq!(read_as("USD 1,234.50"), Some((1234.5, "USD".into())));
        assert_eq!(
            read_as("1,234"),
            Some((1234.0, String::new())),
            "a thousands comma"
        );
        assert_eq!(read_as("12"), Some((12.0, String::new())));
        assert_eq!(read_as("0"), Some((0.0, String::new())), "free is a price");
        for bad in [
            "",
            "  ",
            "cheap",
            "$",
            "-3",
            "$-3",
            "EUR",
            "a\u{20ac}bc",
            "3\u{20ac}x",
        ] {
            assert_eq!(read(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn amounts_are_said_with_their_currency_and_added_per_currency() {
        assert_eq!(say(3.4, "$"), "$3.40");
        assert_eq!(say(3.5, "EUR"), "3.50 EUR");
        assert_eq!(say(3.0, ""), "3.00");
        let none: f64 = std::iter::empty::<f64>().sum();
        assert_eq!(say(none, "$"), "$0.00", "not $-0.00");
        let a = read("$3.40").unwrap();
        let b = read("\u{a3}4").unwrap();
        let t = totals([&a.times(2.0), &b, &a]);
        assert_eq!(say_totals(&t), "$10.20 and \u{a3}4.00");
        // What was read is said back as it would be typed.
        assert_eq!(read(&a.words()), Some(a));
    }

    #[test]
    fn a_symbol_and_its_code_are_the_same_currency() {
        assert_eq!(code("$"), "USD");
        assert_eq!(code(" usd "), "USD");
        assert_eq!(code("\u{a3}"), "GBP");
        assert_eq!(symbol("gbp"), "\u{a3}");
        assert_eq!(symbol("CHF"), "CHF");
        assert!(same("$", "USD") && same("\u{20ac}", "eur"));
        assert!(!same("$", "\u{a3}"));
    }
}
