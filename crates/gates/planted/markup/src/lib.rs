//! A planted app's Rust. Each line the markup detector must name ends with
//! its mark. A doc comment may name `<main>` and `<p>`: it is never output.

use std::ffi::CStr;

/// A paragraph, as Rust must not write it.
pub const PARAGRAPH: &str = "<p>hi</p>"; // caught: tag

/// Markup inside a macro's tokens.
pub fn link(href: &str) -> String {
    format!("<a href=\"{href}\">home</a>") // caught: tag
}

/// A raw string, a byte string, a C string, a custom element and an end tag.
pub const RAW: &str = r#"<div class="card">"#; // caught: tag
pub const BYTES: &[u8] = b"<!-- note -->"; // caught: tag
pub const BOLD: &CStr = c"<b>bold</b>"; // caught: tag
pub const CUSTOM: &str = "<note-card>"; // caught: tag
pub const CLOSING: &str = "</section>"; // caught: tag

/// A tag a placeholder follows, and one the string ends in.
pub fn open(class: &str) -> String {
    let mut out = format!("<div{class}>"); // caught: tag
    out.push_str("<p"); // caught: tag
    out
}

/// Strings that hold no tag: generics, comparisons, a format placeholder,
/// a capitalized name and an arrow.
pub const CLEAN: [&str; 6] = ["Vec<u8>", "Option<String>", "1 < 2 > 0", "<{name}>", "<DIV>", "a <-> b"];

#[doc = "<p>An attribute doc is skipped too.</p>"]
pub struct Documented;

/// A text handed to a template as markup, in three ways.
pub fn unescaped(body: &str) {
    let raw = Html::raw(body); // caught: safe
    view("show", ()).with_html("body", raw); // caught: safe
    minijinja::Value::from_safe_string(body.to_owned()); // caught: safe
}
