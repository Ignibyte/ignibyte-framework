//! Random values, and the two ways of writing bytes that a lock and an app key need.

use std::fs::File;
use std::io::Read;

use crate::digest;
use crate::error::Error;

/// The digits of base 64, in their order.
const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Where the system's own random bytes come from.
const RANDOM: &str = "/dev/urandom";

/// `count` new random bytes.
pub(super) fn random(count: usize) -> Result<Vec<u8>, Error> {
    let mut bytes = vec![0; count];
    File::open(RANDOM)
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(Error::io("read", RANDOM))?;
    Ok(bytes)
}

/// `count` new random bytes, in hex digits.
pub(super) fn random_hex(count: usize) -> Result<String, Error> {
    Ok(digest::hex(&random(count)?))
}

/// `bytes` in base 64.
pub(super) fn base64(bytes: &[u8]) -> String {
    let mut text = String::new();
    for group in bytes.chunks(3) {
        let whole = (0..3).fold(0_u32, |sum, at| {
            (sum << 8) | u32::from(group.get(at).copied().unwrap_or(0))
        });
        for (at, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            let digit = usize::try_from((whole >> shift) & 63).ok();
            let digit = digit.and_then(|digit| DIGITS.get(digit)).copied();
            let is_there = at <= group.len();
            text.push(digit.filter(|_| is_there).map_or('=', char::from));
        }
    }
    text
}

/// The bytes `text` is the base 64 of, or none when it is none.
pub(super) fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let (mut sum, mut bits) = (0_u32, 0_u32);
    for digit in text.trim_end_matches('=').bytes() {
        let value = DIGITS.iter().position(|one| *one == digit)?;
        sum = ((sum << 6) | u32::try_from(value).ok()?) & 0xFFFF;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push(u8::try_from((sum >> bits) & 0xFF).ok()?);
        }
    }
    Some(bytes)
}
