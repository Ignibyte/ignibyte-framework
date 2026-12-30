//! SHA-256 as the manifests write it.

use sha2::Digest;
use sha2::Sha256;
use sha2::Sha512;

/// How many hex digits a SHA-256 has.
const DIGITS: usize = 64;

/// How many hex digits Git's id of an object has.
const OBJECT: usize = 40;

/// The SHA-256 of `bytes`, in lower-case hex digits.
pub(crate) fn of(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// The SHA-512 of `bytes`, in lower-case hex digits, as npm names what it keeps.
pub(crate) fn long(bytes: &[u8]) -> String {
    hex(&Sha512::digest(bytes))
}

/// `bytes` in lower-case hex digits.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Whether `text` is written as [`of`] writes one.
pub(crate) fn is_one(text: &str) -> bool {
    text.len() == DIGITS && is_hex(text)
}

/// Whether `text` is the whole id of an object of Git's.
pub(crate) fn is_object(text: &str) -> bool {
    text.len() == OBJECT && is_hex(text)
}

/// Whether `text` is lower-case hex digits alone.
pub(crate) fn is_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
