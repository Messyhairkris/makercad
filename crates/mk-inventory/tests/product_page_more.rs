//! Tests the mutation runs asked for (2026-12-03). Two versions of the module were accepted that
//! night (the keeper ran the campaign a second time beside lane B; the second landed). The first's
//! survivor, `>= -> >` where a tag's attributes are read: a page cut off inside a tag just after a
//! space must be read without reading past its end (never panic). The landed version's: `32 ->
//! 33` on `MAX_JSONLD_BLOCKS` (contract A4: only the first 32 JSON-LD blocks are read), which no
//! test had more than a few blocks for. Its other survivor, `> -> >=` on a `\u` escape's second
//! half, is equivalent: with exactly `\u` left both give no character.

use mk_inventory::product_page::{found, read_product, MAX_JSONLD_BLOCKS};

const URL: &str = "https://shop.example/p/1";

#[test]
fn a_page_cut_off_inside_a_tag_after_a_space_is_read_without_a_panic() {
    for html in [
        "<meta ",
        "<meta\t",
        "<meta property=\"og:title\" ",
        "<META CONTENT='x' \n",
    ] {
        let p = read_product(html, URL);
        assert!(!found(&p), "{html:?} gave {p:?}");
    }
    // What came before the cut is still read.
    let p = read_product("<title>Birch ply</title><meta ", URL);
    assert_eq!(p.name.as_deref(), Some("Birch ply"));
}

/// A page with `empty` JSON-LD blocks that say nothing, then one with a product, and a title.
fn page_with_product_after(empty: usize) -> String {
    let block = |json: &str| format!("<script type=\"application/ld+json\">{json}</script>");
    let mut html = String::from("<html><head><title>The shop</title>");
    for _ in 0..empty {
        html.push_str(&block("{}"));
    }
    html.push_str(&block(r#"{"@type": "Product", "name": "Birch ply"}"#));
    html.push_str("</head></html>");
    html
}

#[test]
fn only_the_first_32_json_ld_blocks_are_read() {
    // The counts are written out, not taken from the constant, so the page decides.
    // The product in the 32nd block is read.
    let p = read_product(&page_with_product_after(31), URL);
    assert_eq!(p.name.as_deref(), Some("Birch ply"));
    // In the 33rd it is not: the name falls to the page's title.
    let p = read_product(&page_with_product_after(32), URL);
    assert_eq!(p.name.as_deref(), Some("The shop"));
    assert_eq!(MAX_JSONLD_BLOCKS, 32, "the contract's number");
}
