//! The digest a record's lines and a spec's record are held to.

use sha2::Digest;
use sha2::Sha256;

/// What a digest begins with.
const KIND: &str = "sha256:";

/// How many hex digits follow it.
const DIGITS: usize = 64;

/// The SHA-256 of `text`, as `sha256:` and its lower-case hex digits.
#[must_use]
pub fn digest(text: &str) -> String {
    digest_of(text.as_bytes())
}

/// The same of `bytes`, which may be no text: a program's.
#[must_use]
pub fn digest_of(bytes: &[u8]) -> String {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{KIND}{hex}")
}

/// Whether `text` is written as [`digest`] writes one.
#[must_use]
pub fn is_digest(text: &str) -> bool {
    text.strip_prefix(KIND).is_some_and(|hex| {
        hex.len() == DIGITS
            && hex
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    })
}
