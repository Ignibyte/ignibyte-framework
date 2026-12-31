//! What no kept file may hold.

/// The words of a signed link, a key and a database's address.
const WORDS: [(&str, &str); 4] = [
    ("signature=", "a signed link"),
    ("/invited/", "an invitation's link"),
    ("base64:", "a key"),
    ("postgres://", "a database's address"),
];

/// What a declared SHA-256 stands after.
const DECLARED: [&str; 2] = ["\"sha256\": \"", "sha256:"];

/// The hex digits in a row from which on they are taken for a private value.
const RUN: usize = 32;

/// How many hex digits a SHA-256 has.
const DIGEST: usize = 64;

/// What `text` holds that may not be kept, by its kind and never by its value, or none.
/// `secrets` are looked for as they are, and first: a container's id is not let through
/// for being written as a digest.
#[must_use]
pub fn found(text: &str, secrets: &[String]) -> Option<&'static str> {
    if secrets
        .iter()
        .any(|one| !one.is_empty() && text.contains(one.as_str()))
    {
        return Some("a private value of the set");
    }
    if let Some((_, kind)) = WORDS.iter().find(|(word, _)| text.contains(word)) {
        return Some(kind);
    }
    has_digits(text).then_some("a long hexadecimal value")
}

/// The text of a run's file with the revision that run is of, `known`, taken out of its one
/// place. Every other long value in it is looked at as ever, and so is another revision there.
#[must_use]
pub fn known(text: &str, known: &str) -> String {
    text.replacen(
        &format!("\"revision\":\"git:{known}\""),
        "\"revision\":\"\"",
        1,
    )
}

/// Whether `text` has a long run of hex digits that is no declared SHA-256.
fn has_digits(text: &str) -> bool {
    let mut at = 0;
    for run in text.split(|one: char| !one.is_ascii_hexdigit()) {
        let start = at;
        // What ends a run is one letter, of whatever size.
        let after = text.get(start + run.len()..).unwrap_or_default();
        at = start + run.len() + after.chars().next().map_or(0, char::len_utf8);
        let before = text.get(..start).unwrap_or_default();
        let is_declared = run.len() == DIGEST && DECLARED.iter().any(|word| before.ends_with(word));
        if run.len() >= RUN && !is_declared {
            return true;
        }
    }
    false
}
