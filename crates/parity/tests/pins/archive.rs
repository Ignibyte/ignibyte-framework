//! The committed manifest of this repository's trial is what its sources give.

use std::ffi::OsStr;
use std::path::Path;

use crate::support;

/// The archived commit's manifest, from this checkout's own history.
#[test]
fn the_manifest_of_the_archive_is_what_git_gives() -> Result<(), String> {
    let home = Path::new(support::CRATE);
    let out = support::scratch("archive")?.join("rust.json");
    let profile = home.join("profiles/rust.toml");
    let arguments: [&OsStr; 5] = [
        "freeze".as_ref(),
        "--profile".as_ref(),
        profile.as_ref(),
        "--out".as_ref(),
        out.as_ref(),
    ];
    support::parity(home, &arguments)?.done()?;
    support::held(
        &home.join("golden/rust-6722175.json"),
        &support::text(&out)?,
    )
}
