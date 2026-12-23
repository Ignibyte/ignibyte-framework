//! What a text says, its layout aside. A page is written anew by its layout as
//! often as by its words, and only words explain a file: so a heading, a mark
//! of a list, emphasis, a table's rules, a link's address, white space and case
//! are nothing here.

/// One line of a page, its comments taken out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Line {
    /// Its text.
    pub(crate) text: String,
    /// Whether it is code, between two fences, which is read as it is.
    pub(crate) is_code: bool,
}

/// The signs that change what a sentence says.
const SIGNS: &str = "<>=%+$€£≤≥≠±×÷";

/// The entities a page writes for a sign.
const ENTITIES: [(&str, &str); 4] = [
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("&nbsp;", " "),
    ("&amp;", "&"),
];

/// What `lines` say, statement by statement: a sentence, an item of a list, a
/// cell of a table or a line of code, each its words with one space between two.
pub(crate) fn statements(lines: &[Line]) -> Vec<String> {
    let mut out = Vec::new();
    let mut sentence = String::new();
    for line in lines {
        let text = line.text.trim();
        if line.is_code {
            end(&mut sentence, &mut out);
            sentence.push_str(text);
            end(&mut sentence, &mut out);
            continue;
        }
        let (text, begins) = unmarked(text);
        if begins || text.is_empty() {
            end(&mut sentence, &mut out);
        }
        for (nth, cell) in cells(text).iter().enumerate() {
            if nth > 0 {
                end(&mut sentence, &mut out);
            }
            sentence.push_str(cell);
            sentence.push('\n');
        }
    }
    end(&mut sentence, &mut out);
    out
}

/// `statements` as one text, for one to be sought in: see [`says`].
pub(crate) fn joined(statements: &[String]) -> String {
    statements.join(" ")
}

/// Whether `text`, some statements [`joined`], says `statement` on end.
pub(crate) fn says(text: &str, statement: &str) -> bool {
    format!(" {text} ").contains(&format!(" {statement} "))
}

/// `count` of `thing`: `1 file`, `2 files`.
pub(crate) fn counted(count: usize, thing: &str) -> String {
    if count == 1 {
        format!("1 {thing}")
    } else {
        format!("{count} {thing}s")
    }
}

/// Adds each sentence of `text` to `out`, and empties it.
fn end(text: &mut String, out: &mut Vec<String>) {
    let read = plain(&std::mem::take(text));
    let mut rest = read.chars().peekable();
    let mut sentence = String::new();
    let mut before = None;
    while let Some(c) = rest.next() {
        let after = rest.peek().copied();
        let is_within = |side: Option<char>| side.is_some_and(char::is_alphanumeric);
        if c.is_alphanumeric() {
            sentence.extend(c.to_lowercase());
        } else if matches!(c, '\'' | '’') && is_within(before) && is_within(after) {
            // `doesn't` is one word, however its mark is written.
        } else if matches!(c, '.' | ',' | ':')
            && before.is_some_and(char::is_numeric)
            && after.is_some_and(char::is_numeric)
        {
            sentence.push(c);
        } else if matches!(c, '-' | '−')
            && after.is_some_and(char::is_numeric)
            && !is_within(before)
        {
            sentence.push_str(" -");
        } else if SIGNS.contains(c) {
            sentence.push(' ');
            sentence.push(c);
            sentence.push(' ');
        } else if matches!(c, '.' | '!' | '?' | ';' | ':') && after.is_none_or(char::is_whitespace)
        {
            keep(&mut sentence, out);
        } else {
            sentence.push(' ');
        }
        before = Some(c);
    }
    keep(&mut sentence, out);
}

/// Adds `sentence` to `out` when it has a word, and empties it.
fn keep(sentence: &mut String, out: &mut Vec<String>) {
    let words: Vec<&str> = sentence.split_whitespace().collect();
    if !words.is_empty() {
        out.push(words.join(" "));
    }
    sentence.clear();
}

/// `text` less the mark that begins a quote, a heading or an item of a list,
/// and whether what follows begins a statement.
fn unmarked(text: &str) -> (&str, bool) {
    let mut text = text;
    let mut begins = false;
    loop {
        let rest = text.trim_start_matches(['>', '#']).trim_start();
        let digits = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        let item = ["- ", "* ", "+ "]
            .iter()
            .find_map(|mark| rest.strip_prefix(mark))
            .or_else(|| {
                (digits.len() < rest.len()).then(|| {
                    digits
                        .strip_prefix(". ")
                        .or_else(|| digits.strip_prefix(") "))
                })?
            })
            .map(|item| {
                ["[ ] ", "[x] ", "[X] "]
                    .iter()
                    .find_map(|check| item.strip_prefix(check))
                    .unwrap_or(item)
            });
        begins |= rest.len() < text.len();
        match item {
            Some(item) => {
                text = item.trim_start();
                begins = true;
            }
            None => return (rest, begins),
        }
    }
}

/// The cells of `text` when it is a row of a table, else `text` itself.
fn cells(text: &str) -> Vec<&str> {
    match text.strip_prefix('|') {
        Some(row) => row.split('|').collect(),
        None => vec![text],
    }
}

/// `text` less its tags and the addresses of its links and images.
fn plain(text: &str) -> String {
    let mut text = text.to_owned();
    for (entity, sign) in ENTITIES {
        text = text.replace(entity, sign);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(c) = rest.chars().next() {
        let after = rest.get(c.len_utf8()..).unwrap_or_default();
        let skipped = match c {
            // `](address)` ends a link; what stands before it is read.
            ']' => after
                .strip_prefix('(')
                .and_then(|address| address.split_once(')'))
                .map(|(_, after)| after),
            // A tag, or an address in angle brackets: `<` before a space or a
            // number is a sign.
            '<' if after.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/') => {
                after.split_once('>').map(|(_, after)| after)
            }
            _ => None,
        };
        if skipped.is_none() || c == ']' {
            out.push(c);
        } else {
            out.push(' ');
        }
        rest = skipped.unwrap_or(after);
    }
    out
}
