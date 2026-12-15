//! Whether a string holds an HTML tag.

/// The element names a tag may open (WHATWG HTML, "Index: elements", with
/// `svg` and `math`), lowercase. A name with a `-` is a custom element.
const ELEMENTS: &str = "a abbr address area article aside audio b base bdi bdo blockquote \
    body br button canvas caption cite code col colgroup data datalist dd del details dfn \
    dialog div dl dt em embed fieldset figcaption figure footer form h1 h2 h3 h4 h5 h6 head \
    header hgroup hr html i iframe img input ins kbd label legend li link main map mark math \
    menu meta meter nav noscript object ol optgroup option output p picture pre progress q rp \
    rt ruby s samp script search section select selectedcontent slot small source span \
    strong style sub summary sup svg table tbody td template textarea tfoot th thead time \
    title tr track u ul var video wbr";

/// Whether `text` holds an HTML tag: `<` or `</`, a lowercase element name
/// (or a custom one), then `>`, `/`, whitespace, a placeholder's `{` or the
/// string's end; or a comment or a doctype. `Vec<u8>`, `Option<S>`, `1 < 2`
/// and `<{name}>` hold none.
pub(super) fn holds_tag(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if lower.contains("<!--") || lower.contains("<!doctype") {
        return true;
    }
    let mut opens = text.match_indices('<');
    opens.any(|(at, _)| opens_tag(text.get(at + 1..).unwrap_or_default()))
}

/// Whether `after`, the text after a `<`, starts a tag.
fn opens_tag(after: &str) -> bool {
    let after = after.strip_prefix('/').unwrap_or(after);
    let named = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    let end = after.find(|c: char| !named(c)).unwrap_or(after.len());
    let (name, rest) = after.split_at(end);
    let ends = rest
        .chars()
        .next()
        .is_none_or(|c| matches!(c, '>' | '/' | '{') || c.is_whitespace());
    let custom = name.contains('-') && name.starts_with(|c: char| c.is_ascii_lowercase());
    ends && (custom || ELEMENTS.split_whitespace().any(|element| element == name))
}
