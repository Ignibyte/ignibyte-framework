//! What is refused: each case planted by one edit, with the words it must be told in.

use std::ffi::OsStr;
use std::ffi::OsString;
use std::fs;
use std::os::unix;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use ignibyte_parity::manifest::Entry;
use ignibyte_parity::manifest::Manifest;
use serde::Deserialize;

use crate::fiction::Fiction;
use crate::support;

/// The edits of one file of `planted/refused/`.
#[derive(Debug, Deserialize)]
struct Edits {
    /// Each edit.
    edit: Vec<Edit>,
}

/// One edit of a text.
#[derive(Debug, Deserialize)]
struct Edit {
    /// What is wrong then.
    name: String,
    /// What it replaces.
    was: String,
    /// What it puts there.
    is: String,
    /// The words of the refusal.
    says: String,
}

/// The texts of `planted/refused/breaks.toml`.
#[derive(Debug, Deserialize)]
struct Breaks {
    /// Each text.
    #[serde(rename = "break")]
    each: Vec<Break>,
}

/// A case's text, with a line that ends in one way.
#[derive(Debug, Deserialize)]
struct Break {
    /// The branch it is made.
    name: String,
    /// The text.
    text: String,
    /// The time of its commit, in seconds.
    at: u64,
    /// The commit its exact bytes give.
    commit: String,
}

/// What is said of the import on the line after a comment, whatever ends the comment.
const BROKEN: &str = "keep-notes/remove.spec.ts:2: it imports `../gone`, which has no file";

/// A change of a manifest, before its digests are worked out again.
type Change = fn(&mut Manifest);

impl Edits {
    /// The edits of `planted/refused/<name>.toml`.
    fn read(name: &str) -> Result<Vec<Edit>, String> {
        let path = Path::new(support::CRATE).join(format!("planted/refused/{name}.toml"));
        let edits: Self = toml::from_str(&support::text(&path)?)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(edits.edit)
    }
}

/// Each wrong profile is refused, and leaves no file.
#[test]
fn a_profile_that_does_not_hold_freezes_nothing() -> Result<(), String> {
    let given = Fiction::new("profiles")?;
    let text = support::text(&given.profile)?;
    let fiction = Fiction {
        profile: given.root.join("edited.toml"),
        ..given
    };
    let out = fiction.root.join("out.json");
    for edit in Edits::read("profile")? {
        let name = &edit.name;
        support::put(&fiction.profile, &edited(name, &text, &edit.was, &edit.is)?)?;
        support::refused(name, &fiction.freeze(&out, &[])?, &edit.says)?;
        is_absent(name, &out)?;
    }
    Ok(())
}

/// Each manifest that was changed by hand is refused on either side and as a parent, and
/// no case gets a word.
#[test]
fn a_manifest_that_does_not_agree_with_itself_is_not_compared() -> Result<(), String> {
    let fiction = Fiction::new("manifests")?;
    let text = support::text(&fiction.golden)?;
    let bad = Fiction {
        root: fiction.root.clone(),
        history: fiction.history.clone(),
        profile: fiction.profile.clone(),
        golden: fiction.root.join("edited.json"),
    };
    for edit in Edits::read("manifest")? {
        let (name, says) = (&edit.name, &edit.says);
        support::put(&bad.golden, &edited(name, &text, &edit.was, &edit.is)?)?;
        support::refused(name, &fiction.compare(&fiction.golden, &bad.golden)?, says)?;
        support::refused(
            name,
            &fiction.compare_alone(&bad.golden, &fiction.golden)?,
            says,
        )?;
        let (out, answer) = bad.later("same")?;
        support::refused(name, &answer, says)?;
        is_absent(name, &out)?;
    }
    Ok(())
}

/// A case whose files cannot be told is refused by its file and its line.
#[test]
fn an_import_that_cannot_be_followed_freezes_nothing() -> Result<(), String> {
    let fiction = Fiction::new("imports")?;
    let refusals = [
        (
            "missing",
            "keep-notes/remove.spec.ts:1: it imports `../gone`, which has no file",
        ),
        (
            "computed",
            "keep-notes/remove.spec.ts:5: `import(…)` is unsupported",
        ),
        (
            "required",
            "keep-notes/remove.spec.ts:5: `require` is unsupported",
        ),
        (
            "wrapped",
            "keep-notes/remove.spec.ts:5: `require` is unsupported",
        ),
        (
            "templated",
            "keep-notes/remove.spec.ts:5: `import(…)` is unsupported",
        ),
        (
            "either",
            "keep-notes/remove.spec.ts:5: `a division that may be a pattern` is unsupported",
        ),
        (
            "endless",
            "keep-notes/remove.spec.ts:5: `a string, template, comment or pattern with no end`",
        ),
    ];
    for (branch, says) in refusals {
        let (out, answer) = fiction.later(branch)?;
        support::refused(branch, &answer, says)?;
        is_absent(branch, &out)?;
    }
    Ok(())
}

/// An import on the line after a comment is seen, whichever way the comment's line ends.
#[test]
fn a_line_ends_in_each_way_the_language_has() -> Result<(), String> {
    let fiction = Fiction::new("breaks")?;
    let path = Path::new(support::CRATE).join("planted/refused/breaks.toml");
    let breaks: Breaks = toml::from_str(&support::text(&path)?)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    for one in breaks.each {
        let name = &one.name;
        let commit = fiction.add(name, one.at, "cases/keep-notes/remove.spec.ts", &one.text)?;
        if commit != one.commit {
            return Err(format!(
                "`{name}` must be the commit {}, and its bytes gave {commit}: put them back in {}",
                one.commit,
                path.display()
            ));
        }
        let (out, answer) = fiction.later(name)?;
        support::refused(name, &answer, BROKEN)?;
        is_absent(name, &out)?;
    }
    Ok(())
}

/// Two manifests that do not belong together give no case a word.
#[test]
fn a_pair_that_is_no_pair_is_not_compared() -> Result<(), String> {
    let fiction = Fiction::new("pairs")?;
    let (helper, _) = fiction.later("helper")?;
    let (runner, _) = fiction.later("runner")?;
    let answer = fiction.compare(&helper, &runner)?;
    support::refused(
        "two children",
        &answer,
        "does not name the first as its parent",
    )?;

    let text = support::text(&fiction.profile)?;
    let golden = fiction.golden.clone();
    let others = [
        (
            "engine = \"fiction\"",
            "engine = \"other\"",
            "one is of the engine `fiction`, the other of `other`",
        ),
        (
            "engine = \"fiction\"",
            "engine = \"fiction\" # again",
            "made by two profiles",
        ),
    ];
    let mut other = Fiction {
        profile: fiction.root.join("other.toml"),
        golden: fiction.root.join("other.json"),
        ..fiction
    };
    let numbered = others.into_iter().enumerate();
    for (count, (was, is, says)) in numbered {
        other.golden = other.root.join(format!("other-{count}.json"));
        support::put(&other.profile, &edited(is, &text, was, is)?)?;
        other.freeze(&other.golden, &[])?.done()?;
        support::refused(is, &other.compare_alone(&golden, &other.golden)?, says)?;
    }
    let answer = other.compare(&golden, &golden)?;
    support::refused(
        "another profile",
        &answer,
        "by another profile than the one given",
    )
}

/// A manifest that was changed and whose digests were all worked out again agrees with
/// itself. Only its sources show that it is not theirs: read alone, it is held at best.
#[test]
fn a_manifest_sealed_again_by_hand_is_refused_by_its_sources() -> Result<(), String> {
    let given = Fiction::new("sealed")?;
    let text = support::text(&given.profile)?;
    let fiction = Fiction {
        profile: given.root.join("lacks.toml"),
        golden: given.root.join("lacks.json"),
        ..given
    };
    let absent = "[[absent]]\nname = \"host\"\nwhy = \"unmeasured\"\nowner = \"nobody\"\n";
    support::put(&fiction.profile, &format!("{text}\n{absent}"))?;
    fiction.freeze(&fiction.golden, &[])?.done()?;
    let changes: [(&str, Change); 3] = [
        ("another hash of a helper", hashed_otherwise),
        ("a helper left out", without_a_helper),
        ("an absent input left out", without_the_absent),
    ];
    let forged = Fiction {
        golden: fiction.root.join("forged.json"),
        root: fiction.root.clone(),
        history: fiction.history.clone(),
        profile: fiction.profile.clone(),
    };
    let says = "it is not what its sources give";
    for (name, change) in changes {
        let read = Manifest::read(&fiction.golden).map_err(|error| error.to_string())?;
        let mut manifest = read.manifest;
        change(&mut manifest);
        support::put(&forged.golden, &manifest.sealed()?.text())?;
        let alone = forged.compare_alone(&forged.golden, &forged.golden)?;
        let is_held = alone.said.contains("0 current, 3 held, 0 stale");
        if alone.code != Some(1) || !is_held || !alone.said.contains("sources not read again") {
            return Err(format!("`{name}`, read alone, must be held: {alone:?}"));
        }
        support::refused(name, &forged.compare(&forged.golden, &forged.golden)?, says)?;
        let (out, answer) = forged.later("same")?;
        support::refused(name, &answer, says)?;
        is_absent(name, &out)?;
    }
    Ok(())
}

/// A later revision that leaves no case, or a lock that no longer says what its pin does.
#[test]
fn a_later_commit_the_profile_does_not_fit_freezes_nothing() -> Result<(), String> {
    let fiction = Fiction::new("unfit")?;
    let refusals = [
        ("empty", "it has no case"),
        ("dropped", "the pin `npm lock` says `@playwright/test`"),
        ("longer", "the pin `npm lock` says `@playwright/test`"),
        ("newer", "the pin `toolchain` says `1.2.3`"),
    ];
    for (branch, says) in refusals {
        let (out, answer) = fiction.later(branch)?;
        support::refused(branch, &answer, says)?;
        is_absent(branch, &out)?;
    }
    Ok(())
}

/// A later revision's manifest with the name of its parent taken out. By itself it cannot
/// be told from a first one, so it is held; its profile shows that it is none.
#[test]
fn a_later_manifest_that_names_no_parent_is_refused() -> Result<(), String> {
    let fiction = Fiction::new("orphans")?;
    let (same, answer) = fiction.later("same")?;
    answer.done()?;
    let read = Manifest::read(&same).map_err(|error| error.to_string())?;
    let mut manifest = read.manifest;
    manifest.parent = None;
    let orphan = fiction.root.join("orphan.json");
    support::put(&orphan, &manifest.text())?;
    let alone = fiction.compare_alone(&orphan, &orphan)?;
    if alone.code != Some(1) || !alone.said.contains("0 current, 3 held, 0 stale") {
        return Err(format!("read alone, it must be held: {alone:?}"));
    }
    let answer = fiction.compare(&orphan, &orphan)?;
    support::refused(
        "an orphan",
        &answer,
        "a later revision, and names no parent",
    )
}

/// A later revision or local changes that would show nothing, or stand on nothing.
#[test]
fn a_later_revision_that_does_not_hold_freezes_nothing() -> Result<(), String> {
    let fiction = Fiction::new("later")?;
    let out = fiction.root.join("out.json");
    let golden = fiction.golden.as_os_str();
    let word = OsStr::new;
    let revisions: [(&str, Vec<&OsStr>, &str); 6] = [
        (
            "no parent",
            vec![word("--at"), word("fiction=same")],
            "need the manifest they are made beside",
        ),
        (
            "a parent alone",
            vec![word("--parent"), golden],
            "the pinned commits have no parent",
        ),
        (
            "the pinned commit",
            vec![
                word("--at"),
                word("fiction=first"),
                word("--parent"),
                golden,
            ],
            "which are no later revision",
        ),
        (
            "no such place",
            vec![word("--repo"), word("other=history.git")],
            "it has no repository `other`, which --repo names",
        ),
        (
            "one repository twice",
            vec![
                word("--at"),
                word("fiction=same"),
                word("--at"),
                word("fiction=more"),
            ],
            "--at names `fiction` twice",
        ),
        (
            "no such repository",
            vec![word("--at"), word("other=same"), word("--parent"), golden],
            "the profile has no repository `other`",
        ),
    ];
    for (name, more, says) in &revisions {
        support::refused(name, &fiction.freeze(&out, more)?, says)?;
        is_absent(name, &out)?;
    }

    let same = "// The commit's own.\n";
    support::put(&fiction.root.join("edit/cases/deep.ts"), same)?;
    let local = fiction.root.join("local.json");
    fiction.local("edit", &local)?.done()?;
    let child = Fiction {
        golden: local,
        ..fiction
    };
    let (_, answer) = child.later("same")?;
    support::refused(
        "a parent with local changes",
        &answer,
        "it has local changes",
    )?;
    support::made(&child.root.join("empty"))?;
    let answer = child.local("empty", &out)?;
    support::refused(
        "a parent with local changes, again",
        &answer,
        "it has local changes",
    )
}

/// Local files that change nothing, or are no files.
#[test]
fn a_local_change_that_would_show_nowhere_is_refused() -> Result<(), String> {
    let fiction = Fiction::new("overlays")?;
    let out = fiction.root.join("out.json");
    support::made(&fiction.root.join("empty"))?;
    support::made(&fiction.root.join("linked"))?;
    unix::fs::symlink(&fiction.golden, fiction.root.join("linked/README.md"))
        .map_err(|error| error.to_string())?;
    support::put(
        &fiction.root.join("own/app/notes.txt"),
        "The notes a page shows.\n",
    )?;
    let overlays = [
        ("empty", "holds no file to put over a commit"),
        ("linked", "is no file an overlay can hold"),
        (
            "own",
            "`app/notes.txt` of `fiction` is the commit's own, and no change",
        ),
    ];
    for (folder, says) in overlays {
        support::refused(folder, &fiction.local(folder, &out)?, says)?;
        is_absent(folder, &out)?;
    }

    // Two layers: the second, of the same history, covers every file of the first.
    let text = support::text(&fiction.profile)?;
    let second = text
        .split("[[repository]]\n")
        .nth(1)
        .and_then(|rest| rest.split("listing").next())
        .ok_or("the profile has no repository")?
        .replace("\"fiction\"", "\"over\"");
    let covered = Fiction {
        profile: fiction.root.join("covered.toml"),
        golden: fiction.root.join("covered.json"),
        ..fiction
    };
    let layer = "[[layer]]\nrepository = \"over\"\npath = \"cases/\"\n";
    let two = format!("{text}\n[[repository]]\n{second}listing = \"layers\"\n\n{layer}");
    support::put(&covered.profile, &two)?;
    let mut over = OsString::from("over=");
    over.push(&covered.history);
    let more: [&OsStr; 2] = ["--repo".as_ref(), over.as_ref()];
    covered.freeze(&covered.golden, &more)?.done()?;
    let overlays = [
        (
            "fiction=edit",
            "edit/cases/deep.ts",
            "is covered by the layer `cases/` of `over`",
        ),
        (
            "over=unread",
            "unread/app/notes.txt",
            "nothing reads `app/notes.txt` of `over`",
        ),
    ];
    for (overlay, file, says) in overlays {
        support::put(&covered.root.join(file), "Edited.\n")?;
        let more: [&OsStr; 6] = [
            "--repo".as_ref(),
            over.as_ref(),
            "--overlay".as_ref(),
            overlay.as_ref(),
            "--parent".as_ref(),
            covered.golden.as_ref(),
        ];
        support::refused(overlay, &covered.freeze(&out, &more)?, says)?;
        is_absent(overlay, &out)?;
    }
    Ok(())
}

/// A history that is not whole is told apart, and nothing is brought to it.
#[test]
fn a_history_that_is_cut_is_named_and_not_fetched() -> Result<(), String> {
    let fiction = Fiction::new("histories")?;
    let from = format!("file://{}", fiction.history.display());
    support::git(
        &fiction.history,
        &["config", "uploadpack.allowFilter", "true"],
    )?;
    let copies = [
        (
            "shallow",
            vec!["--depth", "1", "--branch", "same"],
            "a clone that is shallow; nothing was fetched",
        ),
        (
            "partial",
            vec!["--filter=blob:none", "--branch", "first"],
            "a clone that is partial; nothing was fetched",
        ),
    ];
    for (name, options, says) in copies {
        let mut arguments = vec!["clone", "--quiet", "--bare"];
        arguments.extend(options);
        arguments.extend([from.as_str(), name]);
        support::git(&fiction.root, &arguments)?;
        let history = fiction.root.join(name);
        let before = support::git(&history, &["count-objects", "-v"])?.said;
        let copy = Fiction {
            root: fiction.root.clone(),
            history: history.clone(),
            profile: fiction.profile.clone(),
            golden: fiction.golden.clone(),
        };
        let out = copy.root.join("out.json");
        support::refused(name, &copy.freeze(&out, &[])?, says)?;
        let after = support::git(&history, &["count-objects", "-v"])?.said;
        if before != after {
            return Err(format!(
                "`{name}` may be given no object: it had {before}, and has {after}"
            ));
        }
        is_absent(name, &out)?;
    }
    Ok(())
}

/// A private engine's manifest goes to one kind of place alone, and no file is replaced.
#[test]
fn a_private_manifest_is_written_to_a_private_place_alone() -> Result<(), String> {
    let given = Fiction::new("places")?;
    let text = support::text(&given.profile)?;
    let private = Fiction {
        profile: given.root.join("private.toml"),
        ..given
    };
    support::put(&private.profile, &format!("private = true\n{text}"))?;
    let root = &private.root;
    let outside = support::scratch("places-outside")?;
    support::made(&root.join("kept/open"))?;
    support::allowed(&root.join("kept/open"), 0o755)?;
    support::made(&root.join("public"))?;
    unix::fs::symlink(root.join("public"), root.join("kept/link"))
        .map_err(|error| error.to_string())?;
    for nested in ["kept/remote", "kept/alone"] {
        support::made(&root.join(nested))?;
        support::git(&root.join(nested), &["init", "--quiet"])?;
    }
    support::git(
        &root.join("kept/remote"),
        &["remote", "add", "origin", "https://example.test/x"],
    )?;
    let refusals = [
        (outside.join("one.json"), "outside this checkout"),
        (root.join("public/one.json"), "does not ignore the place"),
        (root.join("kept/link/one.json"), "does not ignore the place"),
        (
            root.join("kept/open/one.json"),
            "not the owner's alone (mode 700)",
        ),
        (
            root.join("kept/remote/one.json"),
            "own repository has a remote",
        ),
    ];
    for (out, says) in &refusals {
        let name = out.display().to_string();
        support::refused(&name, &private.freeze(out, &[])?, says)?;
        is_absent(&name, out)?;
    }
    let kept = root.join("kept/alone/one.json");
    let allowed = [root.join("kept/one.json"), kept.clone()];
    for out in allowed {
        private.freeze(&out, &[])?.done()?;
        let about = fs::metadata(&out).map_err(|error| support::fault(&out, &error))?;
        let mode = about.permissions().mode() & 0o777;
        if mode != 0o600 {
            return Err(format!(
                "{} must have the mode 600, not {mode:o}",
                out.display()
            ));
        }
    }
    let before = support::text(&kept)?;
    let answer = private.freeze(&kept, &[])?;
    support::refused("a file that is there", &answer, "none is ever replaced")?;
    if support::text(&kept)? == before {
        Ok(())
    } else {
        Err("a file that is there must stay as it was".to_owned())
    }
}

/// Gives `deep.ts` another hash wherever `manifest` lists it.
fn hashed_otherwise(manifest: &mut Manifest) {
    let other = "0".repeat(64);
    let groups = manifest
        .repositories
        .iter_mut()
        .flat_map(|one| &mut one.groups);
    let files = groups.flat_map(|group| &mut group.files);
    let deep: Vec<&mut Entry> = files.filter(|file| file.path == "cases/deep.ts").collect();
    for file in deep {
        file.sha256.clone_from(&other);
    }
    if let Some(source) = manifest.tree.iter_mut().find(|one| one.name == "deep.ts") {
        source.sha256 = other;
    }
}

/// Leaves `deep.ts` out of the files each case of `manifest` reaches.
fn without_a_helper(manifest: &mut Manifest) {
    for case in &mut manifest.cases {
        case.files.retain(|file| file != "deep.ts");
    }
}

/// Leaves out every absent input of `manifest`.
fn without_the_absent(manifest: &mut Manifest) {
    manifest.absent.clear();
}

/// `text` with the first `was` made `is`.
fn edited(name: &str, text: &str, was: &str, is: &str) -> Result<String, String> {
    if text.contains(was) {
        Ok(text.replacen(was, is, 1))
    } else {
        Err(format!(
            "`{name}` is planted nowhere: the text has no `{was}`"
        ))
    }
}

/// Whether no file is at `path`, after the refusal `name`.
fn is_absent(name: &str, path: &Path) -> Result<(), String> {
    if path.exists() {
        Err(format!(
            "`{name}` was refused, and {} is there",
            path.display()
        ))
    } else {
        Ok(())
    }
}
