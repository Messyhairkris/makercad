//! Read a supplier product page (D39, doc 20 section 20.5): standard library only.
//!
//! Written by Kimi (the Crew, campaign mk-core-35, 2026-12-03; relayed from Hoss and Qwen) from
//! the contract crew/contracts/mk_product_page.md (ATLAS-api-harness), which Gordon wrote himself
//! as a PA (the contract, the reference and the hidden tests).

/// The fields read from one page.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Product {
    pub name: Option<String>,
    pub price: Option<f64>,
    pub currency: Option<String>,
    pub image: Option<String>,
    pub sku: Option<String>,
}

/// The most `<script type="application/ld+json">` blocks read from one page (v1 starting value, to tune).
pub const MAX_JSONLD_BLOCKS: usize = 32;

/// The deepest JSON nesting followed in a JSON-LD block (v1 starting value, to tune).
pub const MAX_JSON_DEPTH: usize = 64;

/// Read the product fields from one page and its address.
pub fn read_product(html: &str, page_url: &str) -> Product {
    let page = scan_html(html);
    let mut product = Product::default();

    // A2 and A10: JSON-LD blocks have priority and are tried in page order.
    for block in &page.jsonld_blocks {
        if let Some(value) = parse_json(block) {
            if let Some(object) = product_object(&value) {
                apply_jsonld_product(object, page_url, &mut product);
            }
        }
    }

    // A11: each meta field independently keeps its first usable value.
    for tag in page.tags.iter().filter(|tag| tag.name == "meta") {
        let key = match attribute(tag, "property") {
            Some(value) => value,
            None => match attribute(tag, "name") {
                Some(value) => value,
                None => continue,
            },
        };
        let content = match attribute(tag, "content") {
            Some(value) => value,
            None => continue,
        };
        let key = normalize_text(key).to_ascii_lowercase();
        match key.as_str() {
            "og:title" => {
                if product.name.is_none() {
                    let value = normalize_text(content);
                    if !value.is_empty() {
                        product.name = Some(value);
                    }
                }
            }
            "og:image" => {
                if product.image.is_none() {
                    product.image = resolve_image(content, page_url);
                }
            }
            "product:price:amount" | "og:price:amount" => {
                if product.price.is_none() {
                    product.price = parse_price(content);
                }
            }
            "product:price:currency" | "og:price:currency" if product.currency.is_none() => {
                product.currency = parse_currency(content);
            }
            _ => {}
        }
    }

    // A12: itemprop is case-sensitive after normalization.
    for tag in &page.tags {
        let itemprop = match attribute(tag, "itemprop") {
            Some(value) => normalize_text(value),
            None => continue,
        };
        let content = match attribute(tag, "content") {
            Some(value) => value,
            None => continue,
        };
        match itemprop.as_str() {
            "price" => {
                if product.price.is_none() {
                    product.price = parse_price(content);
                }
            }
            "priceCurrency" if product.currency.is_none() => {
                product.currency = parse_currency(content);
            }
            _ => {}
        }
    }

    // A13: only the first title can supply the name.
    if product.name.is_none() {
        if let Some(raw_title) = page.title {
            let title = normalize_text(&raw_title);
            if !title.is_empty() {
                product.name = Some(title);
            }
        }
    }

    product
}

/// Return whether the page supplied at least a name or a price.
pub fn found(p: &Product) -> bool {
    p.name.is_some() || p.price.is_some()
}

#[derive(Default)]
struct Page {
    jsonld_blocks: Vec<String>,
    tags: Vec<Tag>,
    title: Option<String>,
}

struct Tag {
    name: String,
    attributes: Vec<Attribute>,
    end: usize,
}

struct Attribute {
    name: String,
    value: String,
}

fn attribute<'a>(tag: &'a Tag, name: &str) -> Option<&'a str> {
    tag.attributes
        .iter()
        .find(|attribute| attribute.name == name)
        .map(|attribute| attribute.value.as_str())
}

fn is_tag_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b':')
}

// A3, A4 and A13: script and title contents are skipped as raw text.
fn scan_html(html: &str) -> Page {
    let mut page = Page::default();
    let bytes = html.as_bytes();
    let mut position = 0;

    while position < bytes.len() {
        if bytes[position] != b'<' {
            position += 1;
            continue;
        }

        if html[position..].starts_with("<!--") {
            match html[position + 4..].find("-->") {
                Some(end) => position += 4 + end + 3,
                None => break,
            }
            continue;
        }

        if html[position..].starts_with("<!") || html[position..].starts_with("<?") {
            match html[position + 2..].find('>') {
                Some(end) => position += 2 + end + 1,
                None => break,
            }
            continue;
        }

        if position + 1 >= bytes.len() || !bytes[position + 1].is_ascii_alphabetic() {
            position += 1;
            continue;
        }

        let tag = match parse_tag(html, position) {
            Some(tag) => tag,
            None => break,
        };

        if tag.name == "script" {
            let is_jsonld = attribute(&tag, "type")
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("application/ld+json"));
            let closing = find_ascii_case_insensitive(html, "</script", tag.end);
            let content_end = closing.unwrap_or(html.len());
            if is_jsonld && page.jsonld_blocks.len() < MAX_JSONLD_BLOCKS {
                page.jsonld_blocks
                    .push(html[tag.end..content_end].to_string());
            }
            match closing {
                Some(closing_start) => match html[closing_start..].find('>') {
                    Some(end) => position = closing_start + end + 1,
                    None => break,
                },
                None => break,
            }
            continue;
        }

        if tag.name == "title" {
            let closing = find_ascii_case_insensitive(html, "</title", tag.end);
            let content_end = closing.unwrap_or(html.len());
            if page.title.is_none() {
                page.title = Some(html[tag.end..content_end].to_string());
            }
            match closing {
                Some(closing_start) => match html[closing_start..].find('>') {
                    Some(end) => position = closing_start + end + 1,
                    None => break,
                },
                None => break,
            }
            continue;
        }

        position = tag.end;
        page.tags.push(tag);
    }

    page
}

// Return None for an unclosed tag or quoted value; A3 then ends the scan.
fn parse_tag(html: &str, start: usize) -> Option<Tag> {
    let bytes = html.as_bytes();
    let mut position = start + 1;
    let name_start = position;
    position += 1;
    while position < bytes.len() && is_tag_name_byte(bytes[position]) {
        position += 1;
    }
    let name = html[name_start..position].to_ascii_lowercase();
    let mut attributes: Vec<Attribute> = Vec::new();

    loop {
        while position < bytes.len()
            && (bytes[position].is_ascii_whitespace() || bytes[position] == b'/')
        {
            position += 1;
        }
        if position >= bytes.len() {
            return None;
        }
        if bytes[position] == b'>' {
            return Some(Tag {
                name,
                attributes,
                end: position + 1,
            });
        }

        let attribute_start = position;
        while position < bytes.len() && is_tag_name_byte(bytes[position]) {
            position += 1;
        }
        if attribute_start == position {
            position += html[position..].chars().next()?.len_utf8();
            continue;
        }
        let attribute_name = html[attribute_start..position].to_ascii_lowercase();

        while position < bytes.len() && bytes[position].is_ascii_whitespace() {
            position += 1;
        }

        let mut value = String::new();
        if position < bytes.len() && bytes[position] == b'=' {
            position += 1;
            while position < bytes.len() && bytes[position].is_ascii_whitespace() {
                position += 1;
            }
            if position >= bytes.len() {
                return None;
            }

            if matches!(bytes[position], b'\'' | b'"') {
                let quote = bytes[position];
                position += 1;
                let value_start = position;
                while position < bytes.len() && bytes[position] != quote {
                    position += 1;
                }
                if position >= bytes.len() {
                    return None;
                }
                value = html[value_start..position].to_string();
                position += 1;
            } else {
                let value_start = position;
                while position < bytes.len()
                    && !bytes[position].is_ascii_whitespace()
                    && bytes[position] != b'>'
                {
                    if bytes[position].is_ascii() {
                        position += 1;
                    } else {
                        position += html[position..].chars().next()?.len_utf8();
                    }
                }
                value = html[value_start..position].to_string();
            }
        }

        // A3: a repeated attribute keeps its first value.
        if !attributes
            .iter()
            .any(|attribute| attribute.name == attribute_name)
        {
            attributes.push(Attribute {
                name: attribute_name,
                value,
            });
        }
    }
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str, from: usize) -> Option<usize> {
    let bytes = haystack.as_bytes();
    let needle = needle.as_bytes();
    if from > bytes.len() || needle.len() > bytes.len() - from {
        return None;
    }
    if needle.is_empty() {
        return Some(from);
    }
    bytes[from..]
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle))
        .map(|offset| from + offset)
}

#[derive(Debug)]
enum JsonValue {
    Null,
    Bool,
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(JsonObject),
}

type JsonObject = Vec<(String, JsonValue)>;

fn object_value<'a>(object: &'a JsonObject, key: &str) -> Option<&'a JsonValue> {
    object
        .iter()
        .find(|(candidate, _)| candidate == key)
        .map(|(_, value)| value)
}

struct JsonParser<'a> {
    text: &'a str,
    position: usize,
}

impl<'a> JsonParser<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, position: 0 }
    }

    fn bytes(&self) -> &'a [u8] {
        self.text.as_bytes()
    }

    fn skip_whitespace(&mut self) {
        while self.position < self.text.len()
            && matches!(self.bytes()[self.position], b' ' | b'\t' | b'\r' | b'\n')
        {
            self.position += 1;
        }
    }

    fn parse_value(&mut self, level: usize) -> Option<JsonValue> {
        if level > MAX_JSON_DEPTH || self.position >= self.text.len() {
            return None;
        }
        match self.bytes()[self.position] {
            b'n' => {
                self.consume_literal("null")?;
                Some(JsonValue::Null)
            }
            b't' => {
                self.consume_literal("true")?;
                Some(JsonValue::Bool)
            }
            b'f' => {
                self.consume_literal("false")?;
                Some(JsonValue::Bool)
            }
            b'"' => self.parse_string().map(JsonValue::String),
            b'[' => self.parse_array(level),
            b'{' => self.parse_object(level),
            b'-' | b'0'..=b'9' => self.parse_number().map(JsonValue::Number),
            _ => None,
        }
    }

    fn consume_literal(&mut self, literal: &str) -> Option<()> {
        if self.text[self.position..].starts_with(literal) {
            self.position += literal.len();
            Some(())
        } else {
            None
        }
    }

    fn parse_array(&mut self, level: usize) -> Option<JsonValue> {
        self.position += 1;
        self.skip_whitespace();
        let mut values = Vec::new();
        if self.position < self.text.len() && self.bytes()[self.position] == b']' {
            self.position += 1;
            return Some(JsonValue::Array(values));
        }

        loop {
            self.skip_whitespace();
            values.push(self.parse_value(level + 1)?);
            self.skip_whitespace();
            if self.position >= self.text.len() {
                return None;
            }
            match self.bytes()[self.position] {
                b',' => {
                    self.position += 1;
                    self.skip_whitespace();
                }
                b']' => {
                    self.position += 1;
                    return Some(JsonValue::Array(values));
                }
                _ => return None,
            }
        }
    }

    fn parse_object(&mut self, level: usize) -> Option<JsonValue> {
        self.position += 1;
        self.skip_whitespace();
        let mut values = Vec::new();
        if self.position < self.text.len() && self.bytes()[self.position] == b'}' {
            self.position += 1;
            return Some(JsonValue::Object(values));
        }

        loop {
            self.skip_whitespace();
            if self.position >= self.text.len() || self.bytes()[self.position] != b'"' {
                return None;
            }
            let key = self.parse_string()?;
            self.skip_whitespace();
            if self.position >= self.text.len() || self.bytes()[self.position] != b':' {
                return None;
            }
            self.position += 1;
            self.skip_whitespace();
            let value = self.parse_value(level + 1)?;
            values.push((key, value));
            self.skip_whitespace();
            if self.position >= self.text.len() {
                return None;
            }
            match self.bytes()[self.position] {
                b',' => {
                    self.position += 1;
                    self.skip_whitespace();
                }
                b'}' => {
                    self.position += 1;
                    return Some(JsonValue::Object(values));
                }
                _ => return None,
            }
        }
    }

    fn parse_hex_quad(&mut self) -> Option<u16> {
        if self.position + 4 > self.text.len() {
            return None;
        }
        let mut value = 0_u16;
        for _ in 0..4 {
            let digit = match self.bytes()[self.position] {
                b'0'..=b'9' => (self.bytes()[self.position] - b'0') as u16,
                b'a'..=b'f' => (self.bytes()[self.position] - b'a' + 10) as u16,
                b'A'..=b'F' => (self.bytes()[self.position] - b'A' + 10) as u16,
                _ => return None,
            };
            value = value * 16 + digit;
            self.position += 1;
        }
        Some(value)
    }

    fn parse_unicode_escape(&mut self) -> Option<char> {
        let first = self.parse_hex_quad()?;
        if (0xd800..=0xdbff).contains(&first) {
            if self.position + 2 > self.text.len()
                || self.bytes()[self.position] != b'\\'
                || self.bytes()[self.position + 1] != b'u'
            {
                return None;
            }
            self.position += 2;
            let second = self.parse_hex_quad()?;
            if !(0xdc00..=0xdfff).contains(&second) {
                return None;
            }
            let scalar = 0x10000 + (((first as u32) - 0xd800) << 10) + ((second as u32) - 0xdc00);
            std::char::from_u32(scalar)
        } else if (0xdc00..=0xdfff).contains(&first) {
            None
        } else {
            std::char::from_u32(first as u32)
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        self.position += 1;
        let mut output = String::new();
        let mut segment_start = self.position;

        loop {
            if self.position >= self.text.len() {
                return None;
            }
            let byte = self.bytes()[self.position];
            match byte {
                b'"' => {
                    output.push_str(&self.text[segment_start..self.position]);
                    self.position += 1;
                    return Some(output);
                }
                b'\\' => {
                    output.push_str(&self.text[segment_start..self.position]);
                    self.position += 1;
                    if self.position >= self.text.len() {
                        return None;
                    }
                    match self.bytes()[self.position] {
                        b'"' => {
                            output.push('"');
                            self.position += 1;
                        }
                        b'\\' => {
                            output.push('\\');
                            self.position += 1;
                        }
                        b'/' => {
                            output.push('/');
                            self.position += 1;
                        }
                        b'b' => {
                            output.push('\u{0008}');
                            self.position += 1;
                        }
                        b'f' => {
                            output.push('\u{000c}');
                            self.position += 1;
                        }
                        b'n' => {
                            output.push('\n');
                            self.position += 1;
                        }
                        b'r' => {
                            output.push('\r');
                            self.position += 1;
                        }
                        b't' => {
                            output.push('\t');
                            self.position += 1;
                        }
                        b'u' => {
                            self.position += 1;
                            output.push(self.parse_unicode_escape()?);
                        }
                        _ => return None,
                    }
                    segment_start = self.position;
                }
                0x00..=0x1f => return None,
                0x20..=0x7f => self.position += 1,
                _ => {
                    let character = self.text[self.position..].chars().next()?;
                    self.position += character.len_utf8();
                }
            }
        }
    }

    fn parse_number(&mut self) -> Option<f64> {
        let start = self.position;
        if self.bytes()[self.position] == b'-' {
            self.position += 1;
            if self.position >= self.text.len() {
                return None;
            }
        }

        match self.bytes()[self.position] {
            b'0' => {
                self.position += 1;
                if self.position < self.text.len() && self.bytes()[self.position].is_ascii_digit() {
                    return None;
                }
            }
            b'1'..=b'9' => {
                self.position += 1;
                while self.position < self.text.len()
                    && self.bytes()[self.position].is_ascii_digit()
                {
                    self.position += 1;
                }
            }
            _ => return None,
        }

        if self.position < self.text.len() && self.bytes()[self.position] == b'.' {
            self.position += 1;
            let fraction_start = self.position;
            while self.position < self.text.len() && self.bytes()[self.position].is_ascii_digit() {
                self.position += 1;
            }
            if self.position == fraction_start {
                return None;
            }
        }

        if self.position < self.text.len() && matches!(self.bytes()[self.position], b'e' | b'E') {
            self.position += 1;
            if self.position < self.text.len() && matches!(self.bytes()[self.position], b'+' | b'-')
            {
                self.position += 1;
            }
            let exponent_start = self.position;
            while self.position < self.text.len() && self.bytes()[self.position].is_ascii_digit() {
                self.position += 1;
            }
            if self.position == exponent_start {
                return None;
            }
        }

        self.text[start..self.position].parse::<f64>().ok()
    }
}

// A5: trailing text, malformed JSON and excess depth reject the whole block.
fn parse_json(text: &str) -> Option<JsonValue> {
    let mut parser = JsonParser::new(text);
    parser.skip_whitespace();
    let value = parser.parse_value(0)?;
    parser.skip_whitespace();
    if parser.position == text.len() {
        Some(value)
    } else {
        None
    }
}

fn is_product_candidate(object: &JsonObject) -> bool {
    match object_value(object, "@type") {
        Some(JsonValue::String(value)) => value == "Product",
        Some(JsonValue::Array(values)) => values
            .iter()
            .any(|value| matches!(value, JsonValue::String(text) if text == "Product")),
        _ => false,
    }
}

// A6: the top object is considered before graph or array candidates.
fn product_object(value: &JsonValue) -> Option<&JsonObject> {
    match value {
        JsonValue::Object(object) => {
            if is_product_candidate(object) {
                return Some(object);
            }
            if let Some(JsonValue::Array(graph)) = object_value(object, "@graph") {
                for value in graph {
                    if let JsonValue::Object(candidate) = value {
                        if is_product_candidate(candidate) {
                            return Some(candidate);
                        }
                    }
                }
            }
            None
        }
        JsonValue::Array(values) => {
            for value in values {
                if let JsonValue::Object(candidate) = value {
                    if is_product_candidate(candidate) {
                        return Some(candidate);
                    }
                }
            }
            None
        }
        _ => None,
    }
}

fn apply_jsonld_product(object: &JsonObject, page_url: &str, product: &mut Product) {
    if product.name.is_none() {
        if let Some(JsonValue::String(raw_name)) = object_value(object, "name") {
            let name = normalize_text(raw_name);
            if !name.is_empty() {
                product.name = Some(name);
            }
        }
    }

    if product.sku.is_none() {
        if let Some(JsonValue::String(raw_sku)) = object_value(object, "sku") {
            let sku = normalize_text(raw_sku);
            if !sku.is_empty() {
                product.sku = Some(sku);
            }
        }
    }

    if product.image.is_none() {
        let raw_image = match object_value(object, "image") {
            Some(JsonValue::String(value)) => Some(value.as_str()),
            Some(JsonValue::Array(values)) => values.iter().find_map(|value| match value {
                JsonValue::String(text) => Some(text.as_str()),
                _ => None,
            }),
            Some(JsonValue::Object(image)) => match object_value(image, "url") {
                Some(JsonValue::String(value)) => Some(value.as_str()),
                _ => None,
            },
            _ => None,
        };
        if let Some(raw_image) = raw_image {
            product.image = resolve_image(raw_image, page_url);
        }
    }

    if product.price.is_some() && product.currency.is_some() {
        return;
    }

    let offers = match object_value(object, "offers") {
        Some(JsonValue::Object(offers)) => Some(offers),
        Some(JsonValue::Array(values)) => values.iter().find_map(|value| match value {
            JsonValue::Object(offers) => Some(offers),
            _ => None,
        }),
        _ => None,
    };
    let offers = match offers {
        Some(offers) => offers,
        None => return,
    };

    // A9: a present, non-null price selects offers even when it is unusable.
    let (price_candidate, currency_candidate) = match object_value(offers, "price") {
        Some(JsonValue::Null) | None => match object_value(offers, "priceSpecification") {
            Some(JsonValue::Object(specification)) => (
                object_value(specification, "price"),
                object_value(specification, "priceCurrency"),
            ),
            _ => (None, None),
        },
        Some(price) => (Some(price), object_value(offers, "priceCurrency")),
    };

    if product.price.is_none() {
        product.price = match price_candidate {
            Some(JsonValue::Number(value)) if value.is_finite() && *value >= 0.0 => Some(*value),
            Some(JsonValue::String(value)) => parse_price(value),
            _ => None,
        };
    }
    if product.currency.is_none() {
        product.currency = match currency_candidate {
            Some(JsonValue::String(value)) => parse_currency(value),
            _ => None,
        };
    }
}

// A14: entity decoding is deliberately single-pass.
fn normalize_text(text: &str) -> String {
    let mut decoded = String::new();
    let mut position = 0;
    while position < text.len() {
        let rest = &text[position..];
        if rest.starts_with('&') {
            if let Some((character, consumed)) = decode_entity(rest) {
                decoded.push(character);
                position += consumed;
                continue;
            }
        }
        let character = match rest.chars().next() {
            Some(character) => character,
            None => break,
        };
        decoded.push(character);
        position += character.len_utf8();
    }

    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode_entity(rest: &str) -> Option<(char, usize)> {
    for (entity, character) in [
        ("&amp;", '&'),
        ("&lt;", '<'),
        ("&gt;", '>'),
        ("&quot;", '"'),
        ("&#39;", '\''),
        ("&apos;", '\''),
        ("&nbsp;", '\u{00a0}'),
    ] {
        if rest.starts_with(entity) {
            return Some((character, entity.len()));
        }
    }

    let bytes = rest.as_bytes();
    let (digit_start, radix) = if rest.starts_with("&#x") || rest.starts_with("&#X") {
        (3, 16)
    } else if rest.starts_with("&#") {
        (2, 10)
    } else {
        return None;
    };
    let mut end = digit_start;
    while end < bytes.len()
        && if radix == 16 {
            bytes[end].is_ascii_hexdigit()
        } else {
            bytes[end].is_ascii_digit()
        }
    {
        end += 1;
    }
    if end == digit_start || end >= bytes.len() || bytes[end] != b';' {
        return None;
    }
    let scalar = u32::from_str_radix(&rest[digit_start..end], radix).ok()?;
    let character = std::char::from_u32(scalar)?;
    Some((character, end + 1))
}

// A15: this accepts only digits, valid comma groups and an optional fraction.
fn parse_price(raw: &str) -> Option<f64> {
    let mut text = normalize_text(raw);
    if text.is_empty() {
        return None;
    }
    if let Some(first) = text.chars().next() {
        if matches!(first, '$' | '\u{00a3}' | '\u{20ac}') {
            text = text[first.len_utf8()..].to_string();
        }
    }
    text.retain(|character| character != ' ');

    let bytes = text.as_bytes();
    let mut position = 0;
    let integer_start = position;
    while position < bytes.len() && bytes[position].is_ascii_digit() {
        position += 1;
    }
    if position == integer_start {
        return None;
    }

    let mut cleaned = String::new();
    cleaned.push_str(&text[integer_start..position]);
    while position < bytes.len() && bytes[position] == b',' {
        position += 1;
        let group_start = position;
        while position < bytes.len()
            && bytes[position].is_ascii_digit()
            && position - group_start < 3
        {
            position += 1;
        }
        if position - group_start != 3 {
            return None;
        }
        cleaned.push_str(&text[group_start..position]);
        if position < bytes.len() && bytes[position].is_ascii_digit() {
            return None;
        }
    }

    if position < bytes.len() && bytes[position] == b'.' {
        position += 1;
        let fraction_start = position;
        while position < bytes.len() && bytes[position].is_ascii_digit() {
            position += 1;
        }
        if position == fraction_start {
            return None;
        }
        cleaned.push('.');
        cleaned.push_str(&text[fraction_start..position]);
    }

    if position != bytes.len() {
        return None;
    }
    match cleaned.parse::<f64>() {
        Ok(value) if value.is_finite() && value >= 0.0 => Some(value),
        _ => None,
    }
}

fn parse_currency(raw: &str) -> Option<String> {
    let text = normalize_text(raw);
    if text.len() == 3 && text.as_bytes().iter().all(u8::is_ascii_alphabetic) {
        Some(text.to_ascii_uppercase())
    } else {
        None
    }
}

fn starts_ascii_case_insensitive(text: &str, prefix: &str) -> bool {
    text.as_bytes()
        .get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix.as_bytes()))
}

fn has_scheme(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_alphabetic() {
        return false;
    }
    let mut position = 1;
    while position < bytes.len()
        && (bytes[position].is_ascii_alphanumeric()
            || matches!(bytes[position], b'+' | b'-' | b'.'))
    {
        position += 1;
    }
    position < bytes.len() && bytes[position] == b':'
}

struct PageUrl {
    scheme: String,
    authority: String,
    folder: String,
}

fn parse_page_url(url: &str) -> Option<PageUrl> {
    let scheme_end = url.find("://")?;
    let scheme = &url[..scheme_end];
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }

    let after_authority_start = scheme_end + 3;
    let after_scheme = &url[after_authority_start..];
    let authority_len = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_len];
    if authority.is_empty() {
        return None;
    }

    let path_start = after_authority_start + authority_len;
    let folder = if url[path_start..].starts_with('/') {
        let path_tail = &url[path_start..];
        let path_end = path_tail
            .find(['?', '#'])
            .map_or(url.len(), |end| path_start + end);
        let path = &url[path_start..path_end];
        match path.rfind('/') {
            Some(last_slash) => url[..path_start + last_slash + 1].to_string(),
            None => format!("{}://{}/", scheme, authority),
        }
    } else {
        format!("{}://{}/", scheme, authority)
    };

    Some(PageUrl {
        scheme: scheme.to_string(),
        authority: authority.to_string(),
        folder,
    })
}

// A17: absolute HTTP images do not depend on the page being HTTP.
fn resolve_image(raw: &str, page_url: &str) -> Option<String> {
    let value = normalize_text(raw);
    if value.is_empty() || starts_ascii_case_insensitive(&value, "data:") {
        return None;
    }
    if starts_ascii_case_insensitive(&value, "http://")
        || starts_ascii_case_insensitive(&value, "https://")
    {
        return Some(value);
    }
    if has_scheme(&value) {
        return None;
    }

    let page = parse_page_url(page_url)?;
    if value.starts_with("//") {
        Some(format!("{}:{}", page.scheme, value))
    } else if value.starts_with('/') {
        Some(format!("{}://{}{}", page.scheme, page.authority, value))
    } else {
        Some(format!("{}{}", page.folder, value))
    }
}
