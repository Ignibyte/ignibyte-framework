//! The regions of a guide: the lines `ignibyte wiki revise` writes. The line that opens one
//! has the digest of the lines in it, so a region that somebody edited is told from one that
//! is behind, and is never written over.

use std::collections::BTreeSet;

/// What the line that opens a region begins with, before the capability it tells.
const BEGIN: &str = "<!-- begin ignibyte guide ";

/// What that line ends with.
const CLOSE: &str = " -->";

/// The line that ends one.
const END: &str = "<!-- end ignibyte guide -->";

/// The region that tells the capability `name` in `body`, whose lines each end, by the
/// revision `of`.
pub(super) fn written(name: &str, of: &str, body: &str) -> String {
    let hash = rustal_wf::digest(body);
    format!("{BEGIN}{name} {hash} of {of}{CLOSE}\n{body}{END}\n")
}

/// Whether `text` has a region of a guide.
pub(super) fn any(text: &str) -> bool {
    text.lines().any(|line| line.starts_with(BEGIN))
}

/// The page `text`, at `path`, with each region as `wanted` has it, by its capability, of
/// the revision `of`. One
/// that the page has not is put at its end. Every other line stays.
///
/// # Errors
///
/// A line for each region that was edited, stands twice, does not end, or is not in
/// `wanted`.
pub(super) fn renewed(
    path: &str,
    text: &str,
    of: &str,
    wanted: &[(&str, String)],
) -> Result<String, Vec<String>> {
    let mut out = String::new();
    let mut faults = Vec::new();
    let mut met = BTreeSet::new();
    let mut lines = text.split_inclusive('\n').enumerate();
    while let Some((nth, line)) = lines.next() {
        let Some(opened) = line.trim_end().strip_prefix(BEGIN) else {
            if line.trim_end() == END {
                faults.push(format!(
                    "{path}:{}: it ends a region that none began",
                    nth.saturating_add(1)
                ));
            }
            out.push_str(line);
            continue;
        };
        let at = format!("{path}:{}", nth.saturating_add(1));
        let opened = opened.strip_suffix(CLOSE).unwrap_or(opened);
        let (name, hash) = opened.split_once(' ').unwrap_or((opened, ""));
        let hash = hash.split(' ').next().unwrap_or_default();
        let known = wanted.iter().find(|(one, _)| *one == name);
        // A refusal is kept in a run's record, and the page may be a draft: only a name that
        // the guide's spec has is said.
        let region = known.map_or_else(
            || "a region".to_owned(),
            |(one, _)| format!("the region of `{one}`"),
        );
        let mut body = String::new();
        let mut is_closed = false;
        for (_, line) in lines.by_ref() {
            if line.trim_end() == END {
                is_closed = true;
                break;
            }
            body.push_str(line);
        }
        if !is_closed {
            faults.push(format!("{at}: {region} does not end with `{END}`"));
        } else if rustal_wf::digest(&body) != hash {
            faults.push(format!(
                "{at}: {region} was edited; put your own words outside it, and take \
                 the whole region away, its first and its last line too: `ignibyte wiki revise` \
                 writes it anew at the page's end"
            ));
        } else if !met.insert(name.to_owned()) {
            faults.push(format!("{at}: {region} stands twice"));
        }
        match known {
            Some((_, body)) => out.push_str(&written(name, of, body)),
            None => faults.push(format!(
                "{at}: the guide's spec does not name what this region tells; name it there, or \
                 take the region away"
            )),
        }
    }
    let missing = wanted.iter().filter(|(name, _)| !met.contains(*name));
    for (name, body) in missing {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
        out.push_str(&written(name, of, body));
    }
    if faults.is_empty() {
        Ok(out)
    } else {
        Err(faults)
    }
}
