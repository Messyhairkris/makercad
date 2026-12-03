//! Tests for mk_inventory::product_page written by Deepak (the Crew, campaign mk-core-35) from the
//! contract alone, without seeing the module.

//! Integration tests for `mk_inventory::product_page` (contract v1, rules A1-A18).

// Crew-written tests: a helper that builds a whole `Finding` takes one argument per
// field, and worked rows print constants to the contract's digits; neither matters in a
// test.
#![allow(clippy::too_many_arguments, clippy::approx_constant)]

use mk_inventory::product_page::{found, read_product, Product, MAX_JSONLD_BLOCKS, MAX_JSON_DEPTH};

fn p(
    name: Option<&str>,
    price: Option<f64>,
    currency: Option<&str>,
    image: Option<&str>,
    sku: Option<&str>,
) -> Product {
    Product {
        name: name.map(str::to_string),
        price,
        currency: currency.map(str::to_string),
        image: image.map(str::to_string),
        sku: sku.map(str::to_string),
    }
}

fn ex(html: &str, url: &str, want: Product, f: bool) {
    let got = read_product(html, url);
    assert_eq!(got, want);
    assert_eq!(found(&got), f);
}

fn ld(json: &str) -> String {
    format!("<script type=\"application/ld+json\">{json}</script>")
}

fn meta(key: &str, val: &str) -> String {
    format!("<meta property=\"{key}\" content=\"{val}\">")
}

fn nested(n: usize) -> String {
    format!("{}{}", "[".repeat(n), "]".repeat(n))
}

// ---------------------------------------------------------------- A1

#[test]
fn rule_a1_found_is_name_or_price() {
    assert!(!found(&Product::default()));
    assert!(!found(&p(
        None,
        None,
        Some("USD"),
        Some("https://x/i.jpg"),
        Some("S")
    )));
    assert!(found(&p(Some("N"), None, None, None, None)));
    assert!(found(&p(None, Some(0.0), None, None, None)));
}

#[test]
fn rule_a1_never_panics_on_strange_input() {
    let cases = [
        ("", ""),
        ("<", "https://shop.example/"),
        ("<script", "https://shop.example/"),
        (
            "<script type=\"application/ld+json\">",
            "https://shop.example/",
        ),
        ("<!--", "https://shop.example/"),
        ("<title>", "https://shop.example/"),
        (
            "<meta property=\"og:price:amount\" content=\"NaN\">",
            "https://shop.example/",
        ),
        (
            "<meta property=\"og:price:amount\" content=\"inf\">",
            "https://shop.example/",
        ),
        (
            "<meta property=\"og:price:amount\" content=\"-inf\">",
            "https://shop.example/",
        ),
        (
            "<meta property=\"og:price:amount\" content=\"1e999\">",
            "https://shop.example/",
        ),
        (
            "<meta property=\"og:price:amount\" content=\"&#xD800;\">",
            "https://shop.example/",
        ),
        ("<meta property=\"og:image\" content=\"//\">", "https://"),
        (
            "<meta property=\"og:image\" content=\"/i.jpg\">",
            "not a url",
        ),
        ("<meta property=\"og:image\" content=\"\">", ""),
    ];
    for (html, url) in cases {
        assert_eq!(read_product(html, url).price, None, "html: {html}");
    }
    assert_eq!(read_product("", ""), Product::default());
}

// ---------------------------------------------------------------- A2

#[test]
fn rule_a2_source_order_per_field() {
    let json = "{\"@type\":\"Product\",\"name\":\"J\",\"image\":\"https://j/i.jpg\",\
                \"offers\":{\"price\":\"1\",\"priceCurrency\":\"jpy\"}}";
    let html = format!(
        "{}{}{}{}{}<title>T</title>",
        ld(json),
        meta("og:title", "M"),
        meta("og:image", "https://m/i.jpg"),
        meta("og:price:amount", "2"),
        meta("og:price:currency", "eur"),
    );
    ex(
        &html,
        "https://shop.example/",
        p(
            Some("J"),
            Some(1.0),
            Some("JPY"),
            Some("https://j/i.jpg"),
            None,
        ),
        true,
    );
    let html = "<meta property=\"og:title\" content=\"M\">\
                <span itemprop=\"price\" content=\"20\"></span><title>T</title>";
    ex(
        html,
        "https://shop.example/",
        p(Some("M"), Some(20.0), None, None, None),
        true,
    );
    let html = "<span itemprop=\"price\" content=\"20\"></span><title>T</title>";
    ex(
        html,
        "https://shop.example/",
        p(Some("T"), Some(20.0), None, None, None),
        true,
    );
}

// ---------------------------------------------------------------- A3

#[test]
fn rule_a3_comments_and_declarations_skipped() {
    let html = "<!DOCTYPE html><?xml version=\"1.0\"?>\
                <!-- <meta property=\"og:title\" content=\"No\"> -->\
                <meta property=\"og:title\" content=\"Yes\">";
    ex(
        html,
        "https://shop.example/",
        p(Some("Yes"), None, None, None, None),
        true,
    );
}

#[test]
fn rule_a3_attribute_forms_and_first_occurrence() {
    let html = "<meta property='og:title' content='Single'>\
                <meta property=og:image content=pic.jpg>";
    ex(
        html,
        "https://shop.example/",
        p(
            Some("Single"),
            None,
            None,
            Some("https://shop.example/pic.jpg"),
            None,
        ),
        true,
    );
    let html = "<meta property=\"og:title\" property=\"og:image\" content=\"A\">";
    ex(
        html,
        "https://shop.example/",
        p(Some("A"), None, None, None, None),
        true,
    );
}

#[test]
fn rule_a3_unclosed_tag_ends_scan() {
    let html = "<meta property=\"og:title\" content=\"A\">\
                <meta property=\"og:image\" content=\"B\"";
    ex(
        html,
        "https://shop.example/",
        p(Some("A"), None, None, None, None),
        true,
    );
}

// ---------------------------------------------------------------- A4

#[test]
fn rule_a4_script_content_raw_and_type_trimmed() {
    let html = ld("{\"@type\":\"Product\",\"name\":\"<b>Raw</b>\"}");
    ex(
        &html,
        "https://shop.example/",
        p(Some("<b>Raw</b>"), None, None, None, None),
        true,
    );
    let html = "<script type=\" Application/LD+JSON \">\
                {\"@type\":\"Product\",\"name\":\"C\"}</script>";
    ex(
        html,
        "https://shop.example/",
        p(Some("C"), None, None, None, None),
        true,
    );
}

#[test]
fn rule_a4_script_without_close_runs_to_end() {
    let html = "<script type=\"application/ld+json\">{\"@type\":\"Product\",\"name\":\"NoEnd\"}";
    ex(
        html,
        "https://shop.example/",
        p(Some("NoEnd"), None, None, None, None),
        true,
    );
}

// ---------------------------------------------------------------- A5

#[test]
fn rule_a5_malformed_and_trailing_comma_skip_block() {
    let html = format!(
        "{}{}",
        ld("{\"@type\":\"Product\", oops}"),
        ld("{\"@type\":\"Product\",\"name\":\"Good\"}")
    );
    ex(
        &html,
        "https://shop.example/",
        p(Some("Good"), None, None, None, None),
        true,
    );
    let html = format!(
        "{}{}",
        ld("{\"@type\":\"Product\",\"name\":\"X\",}"),
        ld("{\"@type\":\"Product\",\"name\":\"Y\"}")
    );
    ex(
        &html,
        "https://shop.example/",
        p(Some("Y"), None, None, None, None),
        true,
    );
}

#[test]
fn rule_a5_repeated_key_uses_first() {
    let html = ld("{\"@type\":\"Product\",\"name\":\"First\",\"name\":\"Second\"}");
    ex(
        &html,
        "https://shop.example/",
        p(Some("First"), None, None, None, None),
        true,
    );
}

#[test]
fn rule_a5_depth_limit() {
    let ok = ld(&format!(
        "{{\"@type\":\"Product\",\"name\":\"Deep\",\"x\":{}}}",
        nested(MAX_JSON_DEPTH)
    ));
    assert_eq!(
        read_product(&ok, "https://shop.example/").name,
        Some("Deep".to_string())
    );
    let deep = ld(&format!(
        "{{\"@type\":\"Product\",\"name\":\"Deep\",\"x\":{}}}",
        nested(MAX_JSON_DEPTH + 1)
    ));
    assert_eq!(read_product(&deep, "https://shop.example/").name, None);
}

// ---------------------------------------------------------------- A6

#[test]
fn rule_a6_graph_and_top_array_candidates() {
    let html = ld("{\"@graph\":[{\"@type\":\"Thing\",\"name\":\"No\"},\
                   {\"@type\":\"Product\",\"name\":\"G\"}]}");
    ex(
        &html,
        "https://shop.example/",
        p(Some("G"), None, None, None, None),
        true,
    );
    let html = ld("[{\"@type\":\"Thing\"},{\"@type\":\"Product\",\"name\":\"Arr\"}]");
    ex(
        &html,
        "https://shop.example/",
        p(Some("Arr"), None, None, None, None),
        true,
    );
}

#[test]
fn rule_a6_type_array_and_case_sensitivity() {
    let html = ld("{\"@type\":[\"Thing\",\"Product\"],\"name\":\"T2\"}");
    ex(
        &html,
        "https://shop.example/",
        p(Some("T2"), None, None, None, None),
        true,
    );
    let html = ld("{\"@type\":\"product\",\"name\":\"No\"}");
    ex(&html, "https://shop.example/", Product::default(), false);
}

// ---------------------------------------------------------------- A7

#[test]
fn rule_a7_non_string_and_blank_are_absent() {
    let html = ld("{\"@type\":\"Product\",\"name\":123,\"sku\":\"S\"}");
    ex(
        &html,
        "https://shop.example/",
        p(None, None, None, None, Some("S")),
        false,
    );
    let html = ld("{\"@type\":\"Product\",\"name\":\"   \"}");
    ex(&html, "https://shop.example/", Product::default(), false);
}

// ---------------------------------------------------------------- A8

#[test]
fn rule_a8_image_array_and_object() {
    let html = ld("{\"@type\":\"Product\",\"image\":[null,\"a.jpg\"]}");
    ex(
        &html,
        "https://shop.example/x",
        p(None, None, None, Some("https://shop.example/a.jpg"), None),
        false,
    );
    let html = ld("{\"@type\":\"Product\",\"image\":{\"url\":\"/u.jpg\"}}");
    ex(
        &html,
        "https://shop.example/a",
        p(None, None, None, Some("https://shop.example/u.jpg"), None),
        false,
    );
}

// ---------------------------------------------------------------- A9

#[test]
fn rule_a9_offers_array_and_price_specification() {
    let html =
        ld("{\"@type\":\"Product\",\"offers\":[{\"price\":\"3\",\"priceCurrency\":\"gbp\"}]}");
    ex(
        &html,
        "https://shop.example/",
        p(None, Some(3.0), Some("GBP"), None, None),
        true,
    );
    let json = "{\"@type\":\"Product\",\"name\":\"R\",\"offers\":{\"priceCurrency\":\"GBP\",\
                \"priceSpecification\":{\"price\":\"19.99\",\"priceCurrency\":\"USD\"}}}";
    let html = ld(json);
    ex(
        &html,
        "https://shop.example/",
        p(Some("R"), Some(19.99), Some("USD"), None, None),
        true,
    );
}

#[test]
fn rule_a9_unusable_price_does_not_fall_back() {
    let html = ld("{\"@type\":\"Product\",\"offers\":{\"price\":\"abc\",\
                   \"priceSpecification\":{\"price\":\"9\"}}}");
    ex(&html, "https://shop.example/", Product::default(), false);
}

// ---------------------------------------------------------------- A10

#[test]
fn rule_a10_later_block_fills_unset_field() {
    let html = format!(
        "{}{}",
        ld("{\"@type\":\"Product\",\"name\":\"N1\"}"),
        ld("{\"@type\":\"Product\",\"offers\":{\"price\":\"5\"}}")
    );
    ex(
        &html,
        "https://shop.example/",
        p(Some("N1"), Some(5.0), None, None, None),
        true,
    );
}

// ---------------------------------------------------------------- A11

#[test]
fn rule_a11_property_key_beats_name_key() {
    let html = "<meta property=\"og:title\" content=\"P\"><meta name=\"og:title\" content=\"N\">";
    ex(
        html,
        "https://shop.example/",
        p(Some("P"), None, None, None, None),
        true,
    );
    let html = "<meta name=\"og:title\" property=\"og:image\" content=\"X\">";
    ex(
        html,
        "https://shop.example/",
        p(None, None, None, Some("https://shop.example/X"), None),
        false,
    );
}

#[test]
fn rule_a11_first_usable_and_empty_content() {
    let html = "<meta property=\"og:title\" content=\"One\">\
                <meta property=\"og:title\" content=\"Two\">";
    ex(
        html,
        "https://shop.example/",
        p(Some("One"), None, None, None, None),
        true,
    );
    let html = "<meta property=\"og:title\" content=\"  \"><title>T</title>";
    ex(
        html,
        "https://shop.example/",
        p(Some("T"), None, None, None, None),
        true,
    );
}

// ---------------------------------------------------------------- A12

#[test]
fn rule_a12_itemprop_price_and_currency() {
    let html = "<meta itemprop=\"price\" content=\"12.50\">\
                <span itemprop=\"priceCurrency\" content=\"cad\"></span>";
    ex(
        html,
        "https://shop.example/",
        p(None, Some(12.5), Some("CAD"), None, None),
        true,
    );
    let html = "<span itemprop=\"Price\" content=\"5\"></span>";
    ex(html, "https://shop.example/", Product::default(), false);
}

// ---------------------------------------------------------------- A13

#[test]
fn rule_a13_first_title_raw_text() {
    let html = "<title>One</title><title>Two</title>";
    ex(
        html,
        "https://shop.example/",
        p(Some("One"), None, None, None, None),
        true,
    );
    let html = "<title>a<b>c</title>";
    ex(
        html,
        "https://shop.example/",
        p(Some("a<b>c"), None, None, None, None),
        true,
    );
}

// ---------------------------------------------------------------- A14

#[test]
fn rule_a14_named_and_numeric_entities() {
    let html = "<title>&amp; &lt; &gt; &quot; &#39; &apos; &#65;&#x42;&#X43;</title>";
    ex(
        html,
        "https://shop.example/",
        p(Some("& < > \" ' ' ABC"), None, None, None, None),
        true,
    );
}

#[test]
fn rule_a14_invalid_entities_left_as_written() {
    let html = "<title>&#xD800; &#1114112; &amp &AMP;</title>";
    ex(
        html,
        "https://shop.example/",
        p(
            Some("&#xD800; &#1114112; &amp &AMP;"),
            None,
            None,
            None,
            None,
        ),
        true,
    );
}

#[test]
fn rule_a14_whitespace_collapsed() {
    let html = "<title>  a \t\n b  </title>";
    ex(
        html,
        "https://shop.example/",
        p(Some("a b"), None, None, None, None),
        true,
    );
    let html = "<title>a&nbsp;b</title>";
    ex(
        html,
        "https://shop.example/",
        p(Some("a b"), None, None, None, None),
        true,
    );
}

// ---------------------------------------------------------------- A15

#[test]
fn rule_a15_price_strings() {
    let cases = [
        ("$1,234.50", 1234.5),
        ("\u{00A3}5", 5.0),
        ("\u{20AC}7.5", 7.5),
        ("1 234", 1234.0),
        ("0", 0.0),
        ("1,234,567.89", 1234567.89),
    ];
    for (text, want) in cases {
        let html = meta("og:price:amount", text);
        let got = read_product(&html, "https://shop.example/");
        assert_eq!(got.price, Some(want), "text: {text}");
        assert_eq!(got.currency, None, "text: {text}");
    }
}

#[test]
fn rule_a15_price_rejects_bad_strings() {
    let cases = [
        "-5",
        "1e3",
        "1,23",
        "5.",
        "5$",
        "1,2345",
        "abc",
        "1.2.3",
        "+5",
        "1,234.5.6",
    ];
    for text in cases {
        let html = meta("og:price:amount", text);
        assert_eq!(
            read_product(&html, "https://shop.example/").price,
            None,
            "text: {text}"
        );
    }
}

#[test]
fn rule_a15_json_numbers() {
    let html = ld("{\"@type\":\"Product\",\"offers\":{\"price\":12.5}}");
    assert_eq!(
        read_product(&html, "https://shop.example/").price,
        Some(12.5)
    );
    let html = ld("{\"@type\":\"Product\",\"offers\":{\"price\":7}}");
    assert_eq!(
        read_product(&html, "https://shop.example/").price,
        Some(7.0)
    );
    let html = ld("{\"@type\":\"Product\",\"offers\":{\"price\":1e400}}");
    assert_eq!(read_product(&html, "https://shop.example/").price, None);
    let html = ld("{\"@type\":\"Product\",\"offers\":{\"price\":-1}}");
    assert_eq!(read_product(&html, "https://shop.example/").price, None);
}

// ---------------------------------------------------------------- A16

#[test]
fn rule_a16_currency() {
    let cases = [
        ("usd", Some("USD")),
        ("US$", None),
        ("us", None),
        ("\u{20AC}", None),
    ];
    for (text, want) in cases {
        let html = meta("product:price:currency", text);
        let got = read_product(&html, "https://shop.example/");
        assert_eq!(got.currency, want.map(str::to_string), "text: {text}");
    }
}

// ---------------------------------------------------------------- A17

#[test]
fn rule_a17_image_resolution() {
    let page = "https://shop.example/a/b/c?q=1";
    let cases = [
        ("/i.jpg", Some("https://shop.example/i.jpg")),
        ("//cdn.example/i.jpg", Some("https://cdn.example/i.jpg")),
        ("rel.jpg", Some("https://shop.example/a/b/rel.jpg")),
        ("https://x/y.jpg", Some("https://x/y.jpg")),
        ("HTTP://X/Y.JPG", Some("HTTP://X/Y.JPG")),
    ];
    for (text, want) in cases {
        let html = meta("og:image", text);
        assert_eq!(
            read_product(&html, page).image,
            want.map(str::to_string),
            "text: {text}"
        );
    }
}

#[test]
fn rule_a17_other_schemes_and_bad_pages() {
    let cases = [
        "ftp://x/y.jpg",
        "data:image/png;base64,AAA",
        "DATA:image/png;base64,AAA",
        "mailto:a@b",
    ];
    for text in cases {
        let html = meta("og:image", text);
        assert_eq!(
            read_product(&html, "https://shop.example/a").image,
            None,
            "text: {text}"
        );
    }
    let html = meta("og:image", "a.jpg");
    assert_eq!(
        read_product(&html, "https://shop.example").image,
        Some("https://shop.example/a.jpg".to_string())
    );
    let html = meta("og:image", "/i.jpg");
    assert_eq!(read_product(&html, "https:///a").image, None);
    assert_eq!(read_product(&html, "ftp://shop.example/a").image, None);
}

// ---------------------------------------------------------------- A18

#[test]
fn rule_a18_jsonld_block_limit() {
    let block = ld("{\"@type\":\"Product\"}");
    let mut html = block.repeat(MAX_JSONLD_BLOCKS);
    html.push_str(&ld("{\"@type\":\"Product\",\"name\":\"Late\"}"));
    assert_eq!(read_product(&html, "https://shop.example/").name, None);
    let mut html = block.repeat(MAX_JSONLD_BLOCKS - 1);
    html.push_str(&ld("{\"@type\":\"Product\",\"name\":\"Last\"}"));
    assert_eq!(
        read_product(&html, "https://shop.example/").name,
        Some("Last".to_string())
    );
}

// ---------------------------------------------------------------- worked examples

#[test]
fn worked_example_1() {
    let json = "{\"@graph\":[{\"@type\":\"Product\",\"name\":\"Birch Ply\",\"sku\":\"BP-18\",\
                \"image\":\"/img/b.jpg\",\"offers\":{\"price\":\"64.00\",\
                \"priceCurrency\":\"usd\"}}]}";
    let html = format!(
        "{}{}{}",
        ld(json),
        meta("og:title", "Wrong"),
        meta("product:price:amount", "99")
    );
    ex(
        &html,
        "https://shop.example/p/1",
        p(
            Some("Birch Ply"),
            Some(64.0),
            Some("USD"),
            Some("https://shop.example/img/b.jpg"),
            Some("BP-18"),
        ),
        true,
    );
}

#[test]
fn worked_example_2() {
    let html = format!(
        "{}{}{}{}",
        meta("og:title", "Oak Board"),
        meta("og:image", "https://cdn.example/oak.jpg"),
        meta("product:price:amount", "$1,234.50"),
        meta("product:price:currency", "eur")
    );
    ex(
        &html,
        "https://shop.example/x",
        p(
            Some("Oak Board"),
            Some(1234.5),
            Some("EUR"),
            Some("https://cdn.example/oak.jpg"),
            None,
        ),
        true,
    );
}

#[test]
fn worked_example_3() {
    let html = "<html><head><title> MDF &amp; Ply </title></head></html>";
    ex(
        html,
        "https://shop.example/",
        p(Some("MDF & Ply"), None, None, None, None),
        true,
    );
}

#[test]
fn worked_example_4() {
    let html = format!(
        "{}{}",
        ld("{\"@type\":\"Product\", oops}"),
        ld("{\"@type\":\"Product\",\"name\":\"Good\"}")
    );
    ex(
        &html,
        "https://shop.example/p",
        p(Some("Good"), None, None, None, None),
        true,
    );
}

#[test]
fn worked_example_5() {
    let html = meta("og:image", "pics/side.jpg");
    ex(
        &html,
        "https://shop.example/catalog/items/42?ref=x",
        p(
            None,
            None,
            None,
            Some("https://shop.example/catalog/items/pics/side.jpg"),
            None,
        ),
        false,
    );
}

#[test]
fn worked_example_6() {
    let html = meta("og:price:amount", "$1,234.50");
    ex(
        &html,
        "https://shop.example/",
        p(None, Some(1234.5), None, None, None),
        true,
    );
}

#[test]
fn worked_example_7() {
    ex("", "https://shop.example/", Product::default(), false);
}

#[test]
fn worked_example_8() {
    let html = "<meta name=\"og:image\" content=\"//cdn.example/i.jpg\">";
    ex(
        html,
        "http://shop.example/a/b",
        p(None, None, None, Some("http://cdn.example/i.jpg"), None),
        false,
    );
}

#[test]
fn worked_example_9() {
    let html = ld("{\"@type\":\"Product\",\"name\":\"X\",\
                   \"image\":\"data:image/png;base64,AAA\"}");
    ex(
        &html,
        "https://shop.example/",
        p(Some("X"), None, None, None, None),
        true,
    );
}

#[test]
fn worked_example_10() {
    let html = ld("{\"@type\":\"Product\",\"image\":{\"url\":\"/u.jpg\"}}");
    ex(
        &html,
        "https://shop.example/a",
        p(None, None, None, Some("https://shop.example/u.jpg"), None),
        false,
    );
}

#[test]
fn worked_example_11() {
    let html = ld("{\"@type\":\"Product\",\"image\":[\"first.jpg\",\"second.jpg\"]}");
    ex(
        &html,
        "https://shop.example/a/b",
        p(
            None,
            None,
            None,
            Some("https://shop.example/a/first.jpg"),
            None,
        ),
        false,
    );
}

#[test]
fn worked_example_12() {
    let json = "{\"@type\":\"Product\",\"name\":\"R\",\"offers\":{\"priceCurrency\":\"GBP\",\
                \"priceSpecification\":{\"price\":\"19.99\",\"priceCurrency\":\"USD\"}}}";
    let html = ld(json);
    ex(
        &html,
        "https://shop.example/",
        p(Some("R"), Some(19.99), Some("USD"), None, None),
        true,
    );
}

#[test]
fn worked_example_13() {
    let html = format!(
        "{}{}{}",
        ld("{\"@type\":\"Product\",\"name\":\"Only Name\"}"),
        meta("og:price:amount", "7"),
        meta("og:image", "https://x/i.png")
    );
    ex(
        &html,
        "https://shop.example/",
        p(
            Some("Only Name"),
            Some(7.0),
            None,
            Some("https://x/i.png"),
            None,
        ),
        true,
    );
}

#[test]
fn worked_example_14() {
    let html = meta("og:image", "/i.jpg");
    ex(&html, "ftp://shop.example/a", Product::default(), false);
}

#[test]
fn worked_example_15() {
    let html = format!(
        "{}{}",
        meta("product:price:amount", "$5"),
        meta("product:price:currency", "US$")
    );
    ex(
        &html,
        "https://shop.example/",
        p(None, Some(5.0), None, None, None),
        true,
    );
}

#[test]
fn worked_example_16() {
    let html = "<meta itemprop=\"price\" content=\"12.50\">\
                <span itemprop=\"priceCurrency\" content=\"cad\"></span>";
    ex(
        html,
        "https://shop.example/",
        p(None, Some(12.5), Some("CAD"), None, None),
        true,
    );
}

#[test]
fn worked_example_17() {
    let html = ld("{\"@type\":\"Product\",\"name\":\"  A &amp;  B  \"}");
    ex(
        &html,
        "https://shop.example/",
        p(Some("A & B"), None, None, None, None),
        true,
    );
}

#[test]
fn worked_example_18() {
    let html = ld("[{\"@type\":\"Thing\"},{\"@type\":[\"Product\"],\"name\":\"Arr\"}]");
    ex(
        &html,
        "https://shop.example/",
        p(Some("Arr"), None, None, None, None),
        true,
    );
}

#[test]
fn worked_example_19() {
    let html = "<meta property=\"og:price:amount\" content=\"10\">\
                <span itemprop=\"price\" content=\"20\"></span><title>T</title>";
    ex(
        html,
        "https://shop.example/",
        p(Some("T"), Some(10.0), None, None, None),
        true,
    );
}

#[test]
fn worked_example_20() {
    let html = meta("og:image", "http://cdn/x.jpg");
    ex(
        &html,
        "ftp://shop.example/a",
        p(None, None, None, Some("http://cdn/x.jpg"), None),
        false,
    );
}
