//! The digest a record's lines and a spec's record are held to.

use sha2::Digest;
use sha2::Sha256;

/// The SHA-256 of `text`, as `sha256:` and its lower-case hex digits.
#[must_use]
pub fn digest(text: &str) -> String {
    let hex: String = Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("sha256:{hex}")
}
