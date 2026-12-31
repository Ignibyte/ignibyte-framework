//! The committed manifests of this repository's trial are what their sources give.

use std::ffi::OsStr;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use ignibyte_parity::trial::fixture::Fixture;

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

/// The manifest of the trial moved to Laravel Rust 0.7.0: the archive's, at the commit its
/// fixture names, with the files the fixture lays over it.
#[test]
fn the_manifest_of_the_second_fixture_is_what_git_and_its_files_give() -> Result<(), String> {
    let home = Path::new(support::CRATE);
    let folder = support::scratch("archive-2")?;
    let fixture = Fixture::named("trial-2").map_err(|error| error.to_string())?;
    let laid = fixture
        .laid(&home.join("../.."))
        .map_err(|error| error.to_string())?;
    let over = folder.join("over");
    for (path, bytes) in laid {
        let place = over.join(path);
        let said = |error: std::io::Error| support::fault(&place, &error);
        fs::create_dir_all(place.parent().unwrap_or(&over)).map_err(said)?;
        fs::write(&place, bytes).map_err(said)?;
    }
    let out = folder.join("rust.json");
    let mut overlay = OsString::from("framework=");
    overlay.push(&over);
    let at = format!("framework={}", fixture.commit);
    let (profile, parent) = (
        home.join("profiles/rust.toml"),
        home.join("golden/rust-6722175.json"),
    );
    let arguments: [&OsStr; 11] = [
        "freeze".as_ref(),
        "--profile".as_ref(),
        profile.as_ref(),
        "--parent".as_ref(),
        parent.as_ref(),
        "--at".as_ref(),
        at.as_ref(),
        "--overlay".as_ref(),
        overlay.as_ref(),
        "--out".as_ref(),
        out.as_ref(),
    ];
    support::parity(home, &arguments)?.done()?;
    support::held(
        &home.join("golden/rust-trial-2.json"),
        &support::text(&out)?,
    )
}
