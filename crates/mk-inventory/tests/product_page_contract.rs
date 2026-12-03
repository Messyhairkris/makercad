//! Contract tests for mk_inventory::product_page, written by Gordon as a PA (the Crew) from
//! crew/contracts/mk_product_page.md. They were the hidden tests of campaign mk-core-35.

// Crew-written tests: a helper that builds a whole `Finding` takes one argument per
// field, and worked rows print constants to the contract's digits; neither matters in a
// test.
#![allow(clippy::too_many_arguments, clippy::approx_constant)]

use mk_inventory::product_page::{found, read_product, Product, MAX_JSONLD_BLOCKS, MAX_JSON_DEPTH};

fn read(html: &str, page_url: &str) -> Product {
    read_product(html, page_url)
}

fn check(
    p: &Product,
    name: Option<&str>,
    price: Option<f64>,
    currency: Option<&str>,
    image: Option<&str>,
    sku: Option<&str>,
) {
    assert_eq!(p.name.as_deref(), name);
    assert_eq!(p.price, price);
    assert_eq!(p.currency.as_deref(), currency);
    assert_eq!(p.image.as_deref(), image);
    assert_eq!(p.sku.as_deref(), sku);
}

fn meta_price(content: &str) -> Option<f64> {
    let html = format!(r#"<meta property="og:price:amount" content="{}">"#, content);
    read_product(&html, "https://x/").price
}

fn meta_currency(content: &str) -> Option<String> {
    let html = format!(
        r#"<meta property="og:price:currency" content="{}">"#,
        content
    );
    read_product(&html, "https://x/").currency
}

fn meta_image(content: &str, page_url: &str) -> Option<String> {
    let html = format!(r#"<meta property="og:image" content="{}">"#, content);
    read_product(&html, page_url).image
}

// ---------------------------------------------------------------- worked examples

#[test]
fn worked_01_jsonld_graph_beats_meta() {
    let html = r#"<script type="application/ld+json">{"@graph":[{"@type":"Product","name":"Birch Ply","sku":"BP-18","image":"/img/b.jpg","offers":{"price":"64.00","priceCurrency":"usd"}}]}</script><meta property="og:title" content="Wrong"><meta property="product:price:amount" content="99">"#;
    let p = read(html, "https://shop.example/p/1");
    check(
        &p,
        Some("Birch Ply"),
        Some(64.0),
        Some("USD"),
        Some("https://shop.example/img/b.jpg"),
        Some("BP-18"),
    );
    assert!(found(&p));
}

#[test]
fn worked_02_open_graph_only() {
    let html = r#"<meta property="og:title" content="Oak Board"><meta property="og:image" content="https://cdn.example/oak.jpg"><meta property="product:price:amount" content="$1,234.50"><meta property="product:price:currency" content="eur">"#;
    let p = read(html, "https://shop.example/x");
    check(
        &p,
        Some("Oak Board"),
        Some(1234.5),
        Some("EUR"),
        Some("https://cdn.example/oak.jpg"),
        None,
    );
    assert!(found(&p));
}

#[test]
fn worked_03_title_only() {
    let html = r#"<html><head><title> MDF &amp; Ply </title></head></html>"#;
    let p = read(html, "https://shop.example/");
    check(&p, Some("MDF & Ply"), None, None, None, None);
    assert!(found(&p));
}

#[test]
fn worked_04_broken_block_then_good_block() {
    let html = r#"<script type="application/ld+json">{"@type":"Product", oops}</script><script type="application/ld+json">{"@type":"Product","name":"Good"}</script>"#;
    let p = read(html, "https://shop.example/p");
    check(&p, Some("Good"), None, None, None, None);
    assert!(found(&p));
}

#[test]
fn worked_05_relative_image_in_a_folder() {
    let html = r#"<meta property="og:image" content="pics/side.jpg">"#;
    let p = read(html, "https://shop.example/catalog/items/42?ref=x");
    check(
        &p,
        None,
        None,
        None,
        Some("https://shop.example/catalog/items/pics/side.jpg"),
        None,
    );
    assert!(!found(&p));
}

#[test]
fn worked_06_price_string_with_thousands_comma() {
    let html = r#"<meta property="og:price:amount" content="$1,234.50">"#;
    let p = read(html, "https://shop.example/");
    check(&p, None, Some(1234.5), None, None, None);
    assert!(found(&p));
}

#[test]
fn worked_07_empty_page() {
    let p = read("", "https://shop.example/");
    check(&p, None, None, None, None, None);
    assert!(!found(&p));
}

#[test]
fn worked_08_protocol_relative_image() {
    let html = r#"<meta name="og:image" content="//cdn.example/i.jpg">"#;
    let p = read(html, "http://shop.example/a/b");
    check(&p, None, None, None, Some("http://cdn.example/i.jpg"), None);
    assert!(!found(&p));
}

#[test]
fn worked_09_data_image_gives_no_image() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","name":"X","image":"data:image/png;base64,AAA"}</script>"#;
    let p = read(html, "https://shop.example/");
    check(&p, Some("X"), None, None, None, None);
    assert!(found(&p));
}

#[test]
fn worked_10_image_object_url() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","image":{"url":"/u.jpg"}}</script>"#;
    let p = read(html, "https://shop.example/a");
    check(
        &p,
        None,
        None,
        None,
        Some("https://shop.example/u.jpg"),
        None,
    );
    assert!(!found(&p));
}

#[test]
fn worked_11_image_array_first_string() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","image":["first.jpg","second.jpg"]}</script>"#;
    let p = read(html, "https://shop.example/a/b");
    check(
        &p,
        None,
        None,
        None,
        Some("https://shop.example/a/first.jpg"),
        None,
    );
    assert!(!found(&p));
}

#[test]
fn worked_12_price_specification_fallback() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","name":"R","offers":{"priceCurrency":"GBP","priceSpecification":{"price":"19.99","priceCurrency":"USD"}}}</script>"#;
    let p = read(html, "https://shop.example/");
    check(&p, Some("R"), Some(19.99), Some("USD"), None, None);
    assert!(found(&p));
}

#[test]
fn worked_13_each_field_from_its_first_source() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","name":"Only Name"}</script><meta property="og:price:amount" content="7"><meta property="og:image" content="https://x/i.png">"#;
    let p = read(html, "https://shop.example/");
    check(
        &p,
        Some("Only Name"),
        Some(7.0),
        None,
        Some("https://x/i.png"),
        None,
    );
    assert!(found(&p));
}

#[test]
fn worked_14_non_http_page_leaves_relative_image() {
    let html = r#"<meta property="og:image" content="/i.jpg">"#;
    let p = read(html, "ftp://shop.example/a");
    check(&p, None, None, None, None, None);
    assert!(!found(&p));
}

#[test]
fn worked_15_dollar_does_not_set_currency() {
    let html = r#"<meta property="product:price:amount" content="$5"><meta property="product:price:currency" content="US$">"#;
    let p = read(html, "https://shop.example/");
    check(&p, None, Some(5.0), None, None, None);
    assert!(found(&p));
}

#[test]
fn worked_16_itemprop_price_and_currency() {
    let html = r#"<meta itemprop="price" content="12.50"><span itemprop="priceCurrency" content="cad"></span>"#;
    let p = read(html, "https://shop.example/");
    check(&p, None, Some(12.5), Some("CAD"), None, None);
    assert!(found(&p));
}

#[test]
fn worked_17_entities_and_whitespace() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","name":"  A &amp;  B  "}</script>"#;
    let p = read(html, "https://shop.example/");
    check(&p, Some("A & B"), None, None, None, None);
    assert!(found(&p));
}

#[test]
fn worked_18_top_array_and_type_array() {
    let html = r#"<script type="application/ld+json">[{"@type":"Thing"},{"@type":["Product"],"name":"Arr"}]</script>"#;
    let p = read(html, "https://shop.example/");
    check(&p, Some("Arr"), None, None, None, None);
    assert!(found(&p));
}

#[test]
fn worked_19_meta_beats_itemprop_and_title() {
    let html = r#"<meta property="og:price:amount" content="10"><span itemprop="price" content="20"></span><title>T</title>"#;
    let p = read(html, "https://shop.example/");
    check(&p, Some("T"), Some(10.0), None, None, None);
    assert!(found(&p));
}

#[test]
fn worked_20_absolute_image_kept_on_non_http_page() {
    let html = r#"<meta property="og:image" content="http://cdn/x.jpg">"#;
    let p = read(html, "ftp://shop.example/a");
    check(&p, None, None, None, Some("http://cdn/x.jpg"), None);
    assert!(!found(&p));
}

// ---------------------------------------------------------------- rules

#[test]
fn a1_found_true_for_name_or_price() {
    let mut p = Product::default();
    assert!(!found(&p));
    p.price = Some(0.0);
    assert!(found(&p));
    let p = Product {
        name: Some("n".to_string()),
        ..Product::default()
    };
    assert!(found(&p));
}

#[test]
fn a1_found_false_for_currency_image_sku_only() {
    let p = Product {
        currency: Some("USD".to_string()),
        image: Some("https://x/i.jpg".to_string()),
        sku: Some("S".to_string()),
        ..Product::default()
    };
    assert!(!found(&p));
}

#[test]
fn a2_jsonld_wins_over_meta_for_each_field() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","name":"Ld","image":"https://ld/i.jpg","offers":{"price":5,"priceCurrency":"usd"}}</script><meta property="og:title" content="Meta"><meta property="og:image" content="https://meta/i.jpg"><meta property="og:price:amount" content="9"><meta property="og:price:currency" content="eur">"#;
    let p = read(html, "https://x/");
    check(
        &p,
        Some("Ld"),
        Some(5.0),
        Some("USD"),
        Some("https://ld/i.jpg"),
        None,
    );
}

#[test]
fn a3_tag_and_attribute_names_any_case() {
    let html = r#"<META PROPERTY="OG:TITLE" CONTENT="Case">"#;
    let p = read(html, "https://x/");
    check(&p, Some("Case"), None, None, None, None);
}

#[test]
fn a3_attribute_order_free_and_single_quotes() {
    let html = "<meta content='Single' property='og:title'>";
    let p = read(html, "https://x/");
    check(&p, Some("Single"), None, None, None, None);
}

#[test]
fn a3_unquoted_attribute_values_read() {
    let html = "<meta property=og:title content=Unquoted>";
    let p = read(html, "https://x/");
    check(&p, Some("Unquoted"), None, None, None, None);
}

#[test]
fn a3_first_duplicate_attribute_wins() {
    let html = r#"<meta property="og:title" content="One" content="Two">"#;
    let p = read(html, "https://x/");
    check(&p, Some("One"), None, None, None, None);
}

#[test]
fn a3_comment_is_not_read() {
    let html = r#"<!-- <meta property="og:title" content="No"> --><title>Yes</title>"#;
    let p = read(html, "https://x/");
    check(&p, Some("Yes"), None, None, None, None);
}

#[test]
fn a4_script_type_any_case_and_single_quotes() {
    let html = r#"<SCRIPT TYPE='application/LD+json'>{"@type":"Product","name":"S"}</SCRIPT>"#;
    let p = read(html, "https://x/");
    check(&p, Some("S"), None, None, None, None);
}

#[test]
fn a4_unclosed_script_runs_to_end() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","name":"Open"}"#;
    let p = read(html, "https://x/");
    check(&p, Some("Open"), None, None, None, None);
}

#[test]
fn a4_tags_inside_script_are_not_read() {
    let html = r#"<script type="text/javascript"><meta property="og:title" content="No"></script><title>Yes</title>"#;
    let p = read(html, "https://x/");
    check(&p, Some("Yes"), None, None, None, None);
}

#[test]
fn a5_trailing_comma_skips_block() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","name":"A",}</script>"#;
    let p = read(html, "https://x/");
    check(&p, None, None, None, None, None);
    assert!(!found(&p));
}

#[test]
fn a5_json_string_escapes() {
    let html =
        r#"<script type="application/ld+json">{"@type":"Product","name":"A\u00e9\nB"}</script>"#;
    let p = read(html, "https://x/");
    check(&p, Some("Aé B"), None, None, None, None);
}

#[test]
fn a5_lone_surrogate_skips_block() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","name":"\uD800"}</script>"#;
    let p = read(html, "https://x/");
    check(&p, None, None, None, None, None);
    assert!(!found(&p));
}

#[test]
fn a5_duplicate_json_key_first_wins() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","name":"First","name":"Second"}</script>"#;
    let p = read(html, "https://x/");
    check(&p, Some("First"), None, None, None, None);
}

#[test]
fn a6_graph_product() {
    let html = r#"<script type="application/ld+json">{"@graph":[{"@type":"Product","name":"G"}]}</script>"#;
    let p = read(html, "https://x/");
    check(&p, Some("G"), None, None, None, None);
}

#[test]
fn a6_top_array_product() {
    let html = r#"<script type="application/ld+json">[{"@type":"Thing"},{"@type":"Product","name":"A"}]</script>"#;
    let p = read(html, "https://x/");
    check(&p, Some("A"), None, None, None, None);
}

#[test]
fn a6_type_is_case_sensitive() {
    let html = r#"<script type="application/ld+json">{"@type":"product","name":"Nope"}</script>"#;
    let p = read(html, "https://x/");
    check(&p, None, None, None, None, None);
    assert!(!found(&p));
}

#[test]
fn a7_name_and_sku_must_be_strings() {
    let html =
        r#"<script type="application/ld+json">{"@type":"Product","name":42,"sku":7}</script>"#;
    let p = read(html, "https://x/");
    check(&p, None, None, None, None, None);
    assert!(!found(&p));
}

#[test]
fn a7_empty_name_is_absent() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","name":"   "}</script><title>T</title>"#;
    let p = read(html, "https://x/");
    check(&p, Some("T"), None, None, None, None);
}

#[test]
fn a8_image_array_skips_non_strings() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","image":[{},{"url":"/no.jpg"},"ok.jpg"]}</script>"#;
    let p = read(html, "https://x/a/");
    check(&p, None, None, None, Some("https://x/a/ok.jpg"), None);
}

#[test]
fn a8_image_object_needs_string_url() {
    let html =
        r#"<script type="application/ld+json">{"@type":"Product","image":{"url":7}}</script>"#;
    let p = read(html, "https://x/");
    check(&p, None, None, None, None, None);
}

#[test]
fn a9_offers_array_first_object() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","offers":[{"price":3},{"price":4}]}</script>"#;
    let p = read(html, "https://x/");
    check(&p, None, Some(3.0), None, None, None);
}

#[test]
fn a9_offer_price_string() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","offers":{"price":"$1,200","priceCurrency":"usd"}}</script>"#;
    let p = read(html, "https://x/");
    check(&p, None, Some(1200.0), Some("USD"), None, None);
}

#[test]
fn a9_present_invalid_price_does_not_fall_back() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","offers":{"price":"nope","priceCurrency":"USD","priceSpecification":{"price":9,"priceCurrency":"EUR"}}}</script>"#;
    let p = read(html, "https://x/");
    check(&p, None, None, Some("USD"), None, None);
}

#[test]
fn a10_later_block_fills_missing_field() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","name":"One"}</script><script type="application/ld+json">{"@type":"Product","offers":{"price":2}}</script>"#;
    let p = read(html, "https://x/");
    check(&p, Some("One"), Some(2.0), None, None, None);
}

#[test]
fn a11_meta_name_attribute_and_alternate_price_key() {
    let html = r#"<meta name="og:price:amount" content="10"><meta name="product:price:currency" content="gbp">"#;
    let p = read(html, "https://x/");
    check(&p, None, Some(10.0), Some("GBP"), None, None);
}

#[test]
fn a11_meta_property_wins_over_name() {
    let html = r#"<meta name="og:title" property="og:image" content="https://x/i">"#;
    let p = read(html, "https://x/");
    check(&p, None, None, None, Some("https://x/i"), None);
}

#[test]
fn a11_meta_empty_content_skipped() {
    let html =
        r#"<meta property="og:title" content="   "><meta property="og:title" content="Later">"#;
    let p = read(html, "https://x/");
    check(&p, Some("Later"), None, None, None, None);
}

#[test]
fn a12_itemprop_needs_content() {
    let html = r#"<span itemprop="price">9</span><title>T</title>"#;
    let p = read(html, "https://x/");
    check(&p, Some("T"), None, None, None, None);
}

#[test]
fn a12_itemprop_case_sensitive() {
    let html = r#"<span itemprop="Price" content="9"></span>"#;
    let p = read(html, "https://x/");
    check(&p, None, None, None, None, None);
}

#[test]
fn a13_title_not_used_when_meta_name() {
    let html = r#"<title>Title</title><meta property="og:title" content="Meta">"#;
    let p = read(html, "https://x/");
    check(&p, Some("Meta"), None, None, None, None);
}

#[test]
fn a14_entities_and_whitespace() {
    let html = r#"<title>  A &amp; B&#32;&#x43; &quot;D&quot;  </title>"#;
    let p = read(html, "https://x/");
    check(&p, Some("A & B C \"D\""), None, None, None, None);
    let html = r#"<title>A&nbsp;B</title>"#;
    let p = read(html, "https://x/");
    check(&p, Some("A B"), None, None, None, None);
}

#[test]
fn a14_invalid_entities_left() {
    let html = r#"<title>&#xD800; &bogus; &amp</title>"#;
    let p = read(html, "https://x/");
    check(&p, Some("&#xD800; &bogus; &amp"), None, None, None, None);
}

#[test]
fn a15_price_string_forms() {
    assert_eq!(meta_price("64.00"), Some(64.0));
    assert_eq!(meta_price("$1,234.50"), Some(1234.5));
    assert_eq!(meta_price("1234"), Some(1234.0));
    assert_eq!(meta_price("€ 0.5"), Some(0.5));
    assert_eq!(meta_price("1,234,567.89"), Some(1234567.89));
    assert_eq!(meta_price("1,234.5678"), Some(1234.5678));
}

#[test]
fn a15_json_number_price() {
    let html = r#"<script type="application/ld+json">{"@type":"Product","offers":{"price":64.5}}</script>"#;
    assert_eq!(read(html, "https://x/").price, Some(64.5));
    let html =
        r#"<script type="application/ld+json">{"@type":"Product","offers":{"price":0}}</script>"#;
    assert_eq!(read(html, "https://x/").price, Some(0.0));
    let html =
        r#"<script type="application/ld+json">{"@type":"Product","offers":{"price":-1}}</script>"#;
    assert_eq!(read(html, "https://x/").price, None);
    let html = r#"<script type="application/ld+json">{"@type":"Product","offers":{"price":1e999}}</script>"#;
    assert_eq!(read(html, "https://x/").price, None);
}

#[test]
fn a15_price_rejects_bad_strings() {
    let bad = [
        "-5", "1e3", "1,23", "1,2345", "64.", ".5", "USD 5", "5 USD", "", "1,234,56", "$", "$$1",
    ];
    for content in bad {
        assert_eq!(meta_price(content), None);
    }
}

#[test]
fn a16_currency_three_ascii_letters() {
    assert_eq!(meta_currency("usd"), Some("USD".to_string()));
    assert_eq!(meta_currency(" USd "), Some("USD".to_string()));
    assert_eq!(meta_currency("US$"), None);
    assert_eq!(meta_currency("US D"), None);
    assert_eq!(meta_currency("US"), None);
    assert_eq!(meta_currency("EURO"), None);
    assert_eq!(meta_currency("руб"), None);
}

#[test]
fn a17_image_absolute_kept() {
    assert_eq!(
        meta_image("https://cdn/x.jpg", "https://h/"),
        Some("https://cdn/x.jpg".to_string())
    );
    assert_eq!(
        meta_image("HTTP://CDN/X.JPG", "https://h/"),
        Some("HTTP://CDN/X.JPG".to_string())
    );
}

#[test]
fn a17_image_root_relative() {
    assert_eq!(
        meta_image("/i.jpg", "https://h/a/b"),
        Some("https://h/i.jpg".to_string())
    );
    assert_eq!(
        meta_image("/i.jpg", "https://h"),
        Some("https://h/i.jpg".to_string())
    );
}

#[test]
fn a17_image_relative_folder_and_queries() {
    assert_eq!(
        meta_image("i.jpg", "https://h/a/b"),
        Some("https://h/a/i.jpg".to_string())
    );
    assert_eq!(
        meta_image("i.jpg", "https://h/a/b?q=1"),
        Some("https://h/a/i.jpg".to_string())
    );
    assert_eq!(
        meta_image("i.jpg", "https://h/a/b#frag"),
        Some("https://h/a/i.jpg".to_string())
    );
}

#[test]
fn a17_image_folder_without_path() {
    assert_eq!(
        meta_image("i.jpg", "https://h"),
        Some("https://h/i.jpg".to_string())
    );
    assert_eq!(
        meta_image("i.jpg", "https://h?x=1"),
        Some("https://h/i.jpg".to_string())
    );
}

#[test]
fn a17_image_data_scheme_none() {
    assert_eq!(meta_image("data:image/png;base64,AAA", "https://h/"), None);
    assert_eq!(meta_image("DATA:image/png;base64,AAA", "https://h/"), None);
}

#[test]
fn a17_image_other_scheme_none() {
    assert_eq!(meta_image("ftp://h/i.jpg", "https://h/"), None);
    assert_eq!(meta_image("mailto:x", "https://h/"), None);
}

#[test]
fn a17_image_non_http_page() {
    assert_eq!(meta_image("/i.jpg", "ftp://h/a"), None);
    assert_eq!(meta_image("i.jpg", "not a url"), None);
    assert_eq!(meta_image("//h/i.jpg", "ftp://h/"), None);
    assert_eq!(
        meta_image("http://cdn/i.jpg", "ftp://h/"),
        Some("http://cdn/i.jpg".to_string())
    );
}

#[test]
fn a18_jsonld_block_limit() {
    let thing = r#"<script type="application/ld+json">{"@type":"Thing"}</script>"#;
    let product =
        r#"<script type="application/ld+json">{"@type":"Product","name":"Late"}</script>"#;

    let mut html = String::new();
    for _ in 0..MAX_JSONLD_BLOCKS {
        html.push_str(thing);
    }
    html.push_str(product);
    assert_eq!(read(&html, "https://x/").name, None);

    let mut html = String::new();
    for _ in 0..MAX_JSONLD_BLOCKS - 1 {
        html.push_str(thing);
    }
    html.push_str(product);
    assert_eq!(read(&html, "https://x/").name.as_deref(), Some("Late"));
}

#[test]
fn a18_json_depth_limit() {
    let deep = format!(
        "{}{}{}",
        "[".repeat(MAX_JSON_DEPTH + 10),
        r#"{"@type":"Product","name":"Deep"}"#,
        "]".repeat(MAX_JSON_DEPTH + 10)
    );
    let html = format!(r#"<script type="application/ld+json">{}</script>"#, deep);
    assert_eq!(read(&html, "https://x/").name, None);

    let html =
        r#"<script type="application/ld+json">[{"@type":"Product","name":"Shallow"}]</script>"#;
    assert_eq!(read(html, "https://x/").name.as_deref(), Some("Shallow"));
}

#[test]
fn a1_no_panic_on_strange_input() {
    let inputs = [
        "",
        "<",
        "<<<>>>",
        "</",
        "<!",
        "<?",
        "<script",
        "<script type=",
        r#"<script type="application/ld+json">"#,
        "<title>",
        "<!--",
        "&#",
        "&#x;",
        "&",
        "<meta",
        "<meta property=\"og:title\"",
        "<meta property=\"og:title",
        "<meta property=\"og:title\" content=\"café 😀\">",
        "<title>😀 &#x1F600; &nbsp;</title>",
        r#"<script type="application/ld+json">{"@type":"Product","offers":{"price":1e999}}</script>"#,
    ];
    for html in inputs {
        let _ = read(html, "https://x/");
    }
    let long = "a".repeat(10_000);
    let _ = read(&long, "https://x/");
    let _ = read(&long, "not a url");
    assert_eq!(
        read("<title>café 😀</title>", "https://x/").name.as_deref(),
        Some("café 😀")
    );
}
