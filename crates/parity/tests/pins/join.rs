//! `ignibyte-parity join`: two engines' runs of one set of cases. Both engines are fictional.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_parity::manifest::Case;
use ignibyte_parity::manifest::Manifest;
use ignibyte_parity::plain;
use ignibyte_parity::plain::Digest;
use ignibyte_parity::plain::Kept;
use ignibyte_parity::profile::Absent;
use ignibyte_parity::results::Ran;
use ignibyte_parity::results::Run;
use ignibyte_parity::results::Scope;
use ignibyte_parity::results::Seen;
use serde_json::Value;

use crate::kept;
use crate::kept::CASES;
use crate::kept::Made;
use crate::kept::text;
use crate::support;
use crate::support::Answer;

/// What is done to the second side's cases.
type Change = fn(&mut Made) -> Result<(), String>;

/// What is done to a whole side: its manifest, its run and its control.
type Spoil = fn(&mut Side) -> Result<(), String>;

/// What a run is made to leave unsaid.
type Unsaid = fn(&mut Run);

/// The engines.
const ENGINES: [&str; 2] = ["reed", "clay"];

/// What keeps a side from counting, or the two from being of one thing, and what is said.
const SPOILS: [(&str, Spoil, &str); 14] = [
    (
        "a-run-of-another-settles-nothing",
        |side| {
            // Its runs were made to name the manifest as it was, and it is another since.
            side.is_moved = true;
            Ok(())
        },
        "absent: host (who runs it)",
    ),
    (
        "dated",
        |side| {
            side.manifest.dated = Some("2026-12-01".to_owned());
            Ok(())
        },
        "its cases are of 2026-12-01",
    ),
    (
        "absent",
        |side| {
            side.run.run.settles.clear();
            Ok(())
        },
        "absent: host (who runs it)",
    ),
    (
        "fixture",
        |side| {
            side.run.run.scope = Scope::Fixture;
            Ok(())
        },
        "of a fixture, and not of the application",
    ),
    (
        "control",
        |side| {
            side.run = side.control.clone();
            Ok(())
        },
        "the run is a control, and no result",
    ),
    (
        "cut-short",
        |side| {
            side.run.seen.truncate(1);
            side.run.cut = Some("send it".to_owned());
            Ok(())
        },
        "the run was cut short",
    ),
    (
        "harness",
        |side| {
            side.run.fault = Some("it said nothing".to_owned());
            Ok(())
        },
        "its harness: it said nothing",
    ),
    (
        "revision",
        |side| {
            side.run.run.revision = format!("git:{}", "c3".repeat(20));
            Ok(())
        },
        "of a revision the manifest does not name",
    ),
    (
        "another-program",
        |side| {
            side.control.run.own = kept::words(&[("program", "another")]);
            Ok(())
        },
        "no control of its own program and conditions",
    ),
    (
        "blind-control",
        |side| {
            kept::fail(side.control.case(1)?, "the page did not open");
            Ok(())
        },
        "its control shows nothing",
    ),
    (
        "condition",
        |side| {
            for made in [&mut side.run, &mut side.control] {
                made.run
                    .conditions
                    .insert("node".to_owned(), "v25".to_owned());
            }
            Ok(())
        },
        "the node is another: v26, and v25",
    ),
    (
        "start",
        |side| {
            "{\"parcels\": [1]}\n".clone_into(&mut side.run.start);
            Ok(())
        },
        "a round began with another state",
    ),
    (
        "records",
        |side| {
            side.run.run.records.pop();
            Ok(())
        },
        "they do not record the same kinds of effect",
    ),
    (
        "aside",
        |side| {
            let aside = &mut side.run.run.aside;
            aside.insert("mails".to_owned(), "they are long".to_owned());
            Ok(())
        },
        "they do not leave the same out",
    ),
];

/// Another effect with the same counts, and where it is said to be.
const CHANGES: [(&str, Change, &str); 17] = [
    (
        "job",
        |made| queued(made, "payload.job", text("lose_label")),
        "jobs, added 1, payload.job",
    ),
    (
        "data-of-a-job",
        |made| {
            let data = Digest {
                words: plain::declared(b"another parcel"),
                marks: Vec::new(),
                signatures: 0,
            };
            queued(made, "payload.data", Kept::Digest(data))
        },
        "jobs, added 1, payload.data",
    ),
    (
        "exit",
        |made| {
            command(made)?.exit = Some(3);
            Ok(())
        },
        "command 1, its exit",
    ),
    (
        "argument",
        |made| {
            command(made)?.words = vec![text("parcels:lose"), text("<name 1>")];
            Ok(())
        },
        "command 1, its words",
    ),
    (
        "output",
        |made| {
            command(made)?.said = vec![text("sent 2")];
            Ok(())
        },
        "command 1, what it said",
    ),
    (
        "recipient",
        |made| {
            for mail in command(made)?.mails.iter_mut().take(1) {
                mail.to = text("eve@example.test");
            }
            Ok(())
        },
        "command 1, mail 1, its to",
    ),
    (
        "hidden-copy",
        |made| {
            for mail in command(made)?.mails.iter_mut().take(1) {
                mail.bcc = text("eve@example.test");
            }
            Ok(())
        },
        "command 1, mail 1, its bcc",
    ),
    (
        "subject",
        |made| {
            for mail in command(made)?.mails.iter_mut().take(1) {
                mail.subject = text("On its may");
            }
            Ok(())
        },
        "command 1, mail 1, its subject",
    ),
    (
        "order-of-mails",
        |made| {
            command(made)?.mails.reverse();
            Ok(())
        },
        "command 1, mail 1, its to",
    ),
    (
        "body",
        |made| {
            for mail in command(made)?.mails.iter_mut().take(1) {
                mail.text = Kept::Digest(Digest {
                    words: plain::declared(b"it left in"),
                    marks: vec!["2026-10-24T12:01:30.5Z".to_owned(), "<name 1>".to_owned()],
                    signatures: 1,
                });
            }
            Ok(())
        },
        "command 1, mail 1, its text",
    ),
    (
        "value",
        |made| column(made, "status", "lost"),
        "parcels, added 1, status",
    ),
    (
        "time",
        |made| column(made, "made_at", "2026-10-24T15:01:30.5Z"),
        "parcels, added 1, made_at",
    ),
    (
        "changed-column",
        |made| {
            let table = made.case(0)?.effects.tables.get_mut("parcels");
            let row = table.and_then(|table| table.changed.get_mut("9"));
            let row = row.ok_or("no row was changed")?;
            let was = row.remove("left").ok_or("another column was changed")?;
            row.insert("right".to_owned(), was);
            Ok(())
        },
        "parcels, changed 9: only the first has left",
    ),
    (
        "another-row",
        |made| {
            let table = made.case(0)?.effects.tables.get_mut("parcels");
            let added = &mut table.ok_or("no table was changed")?.added;
            let row = added.remove("1").ok_or("no row was added")?;
            added.insert("7".to_owned(), row);
            Ok(())
        },
        "parcels, added: only the first has 1",
    ),
    (
        "file-of-the-same-size",
        |made| {
            for file in made.case(0)?.effects.files.values_mut() {
                for bytes in file.iter_mut().flatten() {
                    bytes.digest = plain::declared(b"phota");
                }
            }
            Ok(())
        },
        "the file local:labels/1.png",
    ),
    (
        "sequence",
        |made| {
            let sequences = &mut made.case(0)?.effects.sequences;
            sequences.insert("parcels_id_seq".to_owned(), [None, Some(2)]);
            Ok(())
        },
        "the sequences",
    ),
    (
        "assertion",
        |made| {
            for one in &mut made.case(0)?.assertions {
                "Expect \"toBeHidden\"".clone_into(&mut one.said);
            }
            Ok(())
        },
        "assertion 1",
    ),
];

/// What cannot be compared, and what is said of it.
const UNCLEAR: [(&str, Change, &str); 9] = [
    (
        "a-file-with-a-mail-of-both",
        |made| {
            for mail in command(made)?.mails.iter_mut().take(1) {
                mail.attachments = 1;
            }
            Ok(())
        },
        "command 1, mail 1, its files cannot be compared",
    ),
    (
        "a-table-counted-by-both",
        |made| {
            let counts = &mut made.case(0)?.effects.counts;
            counts.insert("parcels".to_owned(), [0, 1]);
            Ok(())
        },
        "parcels cannot be compared: only counted",
    ),
    (
        "a-difference-beside-it",
        |made| {
            made.case(0)?.unread.push("a mail".to_owned());
            command(made)?.exit = Some(3);
            Ok(())
        },
        "command 1, its exit",
    ),
    (
        "withheld",
        |made| {
            let table = made.case(0)?.effects.tables.get_mut("parcels");
            let row = table.and_then(|table| table.added.get_mut("1"));
            let held = Kept::Withheld(plain::Withheld {
                withheld: "a key".to_owned(),
            });
            row.ok_or("no row was added")?
                .insert("status".to_owned(), Some(held));
            Ok(())
        },
        "parcels, added 1, status cannot be compared",
    ),
    (
        "not-kept",
        |made| {
            made.case(0)?.unread.push("a mail".to_owned());
            Ok(())
        },
        "clay: not kept: a mail",
    ),
    (
        "kept-otherwise",
        |made| {
            let words = plain::declared(b"sent 1");
            command(made)?.said = vec![Kept::Digest(Digest {
                words,
                marks: Vec::new(),
                signatures: 0,
            })];
            Ok(())
        },
        "command 1, what it said cannot be compared",
    ),
    (
        "a-time-of-no-case",
        |made| column(made, "made_at", "2026-10-24T12:31:00Z"),
        "parcels, added 1, made_at",
    ),
    (
        "a-mark-that-is-none",
        |made| {
            for mail in command(made)?.mails.iter_mut().take(1) {
                if let Kept::Digest(one) = &mut mail.text {
                    one.marks = vec!["2026-10-24T12:01:30.5Z".to_owned(), "a word".to_owned()];
                }
            }
            Ok(())
        },
        "command 1, mail 1, its text cannot be compared",
    ),
    (
        "a-case-the-tool-lost",
        |made| {
            made.seen.truncate(3);
            made.cut = Some("send it".to_owned());
            Ok(())
        },
        "a side does not count",
    ),
];

/// What both runs leave unsaid, and what is said of each.
const UNSAID: [(&str, Unsaid, &str); 9] = [
    (
        "no-fixture",
        |run| {
            run.conditions.remove("fixture");
        },
        "the run does not say its fixture\n",
    ),
    (
        "a-blank-clock",
        |run| {
            let clock = "clock of the app".to_owned();
            run.conditions.insert(clock, " ".to_owned());
        },
        "the run does not say its clock of the app\n",
    ),
    (
        "no-program",
        |run| {
            run.own.remove("program");
        },
        "the run does not say its own program\n",
    ),
    (
        "a-blank-tool",
        |run| {
            run.own.insert("tool".to_owned(), String::new());
        },
        "the run does not say its own tool\n",
    ),
    (
        "no-compiler",
        |run| {
            run.own.remove("compiler");
        },
        "the run does not say its own compiler or rustc\n",
    ),
    (
        "no-host",
        |run| {
            run.own.remove("host");
        },
        "the run does not say its own host\n",
    ),
    (
        "no-mails",
        |run| run.records.retain(|kind| kind != "mails"),
        "the run does not record mails\n",
    ),
    (
        "mails-left-out",
        |run| {
            let why = "they are long".to_owned();
            run.aside.insert("mails".to_owned(), why);
        },
        "the run leaves out mails\n",
    ),
    (
        "a-blank-that-settles",
        |run| {
            run.settles.insert("host".to_owned(), " ".to_owned());
        },
        "absent: host (who runs it)\n",
    ),
];

/// A side, before it is written.
#[derive(Debug, Clone)]
struct Side {
    /// Its manifest.
    manifest: Manifest,
    /// Its run.
    run: Made,
    /// Its control.
    control: Made,
    /// Whether its runs name another manifest.
    is_moved: bool,
}

impl Side {
    /// The side of `engine`, whose cases all passed.
    fn new(engine: &str) -> Result<Self, String> {
        let mut run = Made::new()?;
        let mut control = Made::control()?;
        let mut manifest = manifest(engine, &run)?;
        manifest = manifest.sealed()?;
        let commit = manifest.repositories.first().map(|one| &one.commit);
        let revision = format!("git:{}", commit.ok_or("the fiction has no commit")?);
        for made in [&mut run, &mut control] {
            engine.clone_into(&mut made.run.engine);
            made.run.revision.clone_from(&revision);
            let program = format!("the build of {engine}");
            made.run.own.insert("program".to_owned(), program);
            made.run.settles = kept::words(&[("host", "`own`")]);
        }
        Ok(Self {
            manifest,
            run,
            control,
            is_moved: false,
        })
    }

    /// Writes it under `root`, with its runs naming its manifest, and gives the three places.
    fn put(&mut self, root: &Path) -> Result<[PathBuf; 3], String> {
        let engine = self.manifest.engine.clone();
        let path = root.join(format!("{engine}.json"));
        let text = self.manifest.text();
        support::put(&path, &text)?;
        for made in [&mut self.run, &mut self.control] {
            made.run.manifest = plain::declared(if self.is_moved {
                b"another manifest"
            } else {
                text.as_bytes()
            });
        }
        Ok([
            path,
            self.run.put(root, &format!("{engine}-run"))?,
            self.control.put(root, &format!("{engine}-control"))?,
        ])
    }
}

/// The manifest of `engine`, whose tree is what `made` was given.
fn manifest(engine: &str, made: &Made) -> Result<Manifest, String> {
    let golden = Path::new(support::CRATE).join("planted/complete/golden.json");
    let read = Manifest::read(&golden).map_err(|error| error.to_string())?;
    let mut manifest = read.manifest;
    let model = manifest.tree.first().cloned();
    let model = model.ok_or("the fiction has no tree")?;
    engine.clone_into(&mut manifest.engine);
    manifest.absent = vec![Absent {
        name: "host".to_owned(),
        why: "nothing has run".to_owned(),
        owner: "who runs it".to_owned(),
    }];
    let mut files = made.helpers.clone();
    files.extend(CASES.map(|case| (case.to_owned(), kept::source(case))));
    manifest.tree = files
        .iter()
        .map(|(name, text)| {
            let mut one = model.clone();
            one.name.clone_from(name);
            one.path = format!("tests/{name}");
            one.sha256 = plain::declared(text.as_bytes()).replace("sha256:", "");
            one
        })
        .collect();
    manifest.cases = CASES
        .map(|name| {
            let mut files: Vec<String> = made.helpers.keys().cloned().collect();
            files.push(name.to_owned());
            files.sort();
            Case {
                name: name.to_owned(),
                digest: String::new(),
                files,
                packages: Vec::new(),
                unresolved: Vec::new(),
            }
        })
        .to_vec();
    manifest.cases.sort_by(|one, two| one.name.cmp(&two.name));
    Ok(manifest)
}

/// A checkout with a private folder, for the scratch `name`.
fn checkout(name: &str) -> Result<PathBuf, String> {
    let root = support::scratch(name)?;
    support::git(&root, &["init", "--quiet"])?;
    support::put(&root.join(".gitignore"), "/kept/\n")?;
    support::made(&root.join("kept"))?;
    Ok(root)
}

/// Joins `sides` in the new folder `name` of `root`, and gives the answer and the report.
fn joined(root: &Path, name: &str, sides: &mut [Side; 2]) -> Result<(Answer, Value), String> {
    let folder = root.join(name);
    support::made(&folder)?;
    let [one, two] = sides;
    let (one, two) = (one.put(&folder)?, two.put(&folder)?);
    let out = root.join("kept").join(format!("{name}.json"));
    let words: [&OsStr; 13] = [
        "join".as_ref(),
        "--one".as_ref(),
        one[0].as_ref(),
        one[1].as_ref(),
        "--other".as_ref(),
        two[0].as_ref(),
        two[1].as_ref(),
        "--control".as_ref(),
        one[2].as_ref(),
        "--control".as_ref(),
        two[2].as_ref(),
        "--out".as_ref(),
        out.as_ref(),
    ];
    let answer = support::parity(root, &words)?;
    if answer.code == Some(2) {
        return Err(format!("`{name}` was refused: {answer:?}"));
    }
    let report = serde_json::from_str(&support::text(&out)?).map_err(|error| error.to_string())?;
    Ok((answer, report))
}

/// The word and the reasons of the case at the place `nth` of `report`.
fn word(report: &Value, nth: usize) -> Result<(String, String), String> {
    let case = report.get("cases").and_then(|cases| cases.get(nth));
    let case = case.ok_or_else(|| format!("no case is at {nth}"))?;
    let of = |name: &str| case.get(name).cloned().unwrap_or_default();
    let why = serde_json::to_string(&of("why")).map_err(|error| error.to_string())?;
    Ok((of("word").as_str().unwrap_or_default().to_owned(), why))
}

/// The two sides, and the second changed by `change`.
fn sides(change: Change) -> Result<[Side; 2], String> {
    let [one, two] = ENGINES;
    let mut sides = [Side::new(one)?, Side::new(two)?];
    change(&mut sides[1].run)?;
    Ok(sides)
}

/// The first command of the first case of `made`.
fn command(made: &mut Made) -> Result<&mut Ran, String> {
    let first = made.case(0)?.commands.first_mut();
    first.ok_or_else(|| "the first case ran nothing".to_owned())
}

/// Puts `value` in the `column` of the row the first case of `made` added.
fn column(made: &mut Made, column: &str, value: &str) -> Result<(), String> {
    let table = made.case(0)?.effects.tables.get_mut("parcels");
    let row = table.and_then(|table| table.added.get_mut("1"));
    let row = row.ok_or("the first case added no row")?;
    row.insert(column.to_owned(), Some(text(value)));
    Ok(())
}

/// Puts `value` in the `column` of the job the first case of `made` queued.
fn queued(made: &mut Made, column: &str, value: Kept) -> Result<(), String> {
    let table = made.case(0)?.effects.tables.get_mut("jobs");
    let row = table.and_then(|table| table.added.get_mut("1"));
    let row = row.ok_or("the first case queued no job")?;
    row.insert(column.to_owned(), Some(value));
    Ok(())
}

/// Gives each text and each marked place of `seen` through `change`.
fn renamed(seen: &Seen, change: impl Fn(&str) -> String) -> Result<Seen, String> {
    let json = serde_json::to_string(seen).map_err(|error| error.to_string())?;
    serde_json::from_str(&change(&json)).map_err(|error| error.to_string())
}

#[test]
fn a_pair_that_is_the_same_but_for_its_names_and_times_is_matched() -> Result<(), String> {
    let root = checkout("join-matched")?;
    // The other side met its names in another order, was an hour later, half a minute off in
    // each case, and had its own address.
    let mut sides = sides(|made| {
        for seen in &mut made.seen {
            *seen = renamed(seen, |json| {
                json.replace("<name 1>", "<name 91>")
                    .replace("<name 2>", "<name 1>")
                    .replace("<name 91>", "<name 2>")
                    .replace("T12:", "T13:")
                    .replace(":30.5Z", ":41.25Z")
            })?;
        }
        Ok(())
    })?;
    for (side, port) in sides.iter_mut().zip(["41000", "42000"]) {
        let said = &mut command(&mut side.run)?.said;
        said.push(text(&format!("open http://127.0.0.1:{port}/parcels/1")));
    }
    let (answer, report) = joined(&root, "matched", &mut sides)?;
    if answer.code != Some(0) {
        return Err(format!("every case must be matched: {answer:?}"));
    }
    let planted = Path::new(support::CRATE).join("planted/join");
    support::held(&planted.join("matched.txt"), &answer.said)?;
    let text = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
    support::held(&planted.join("matched.json"), &format!("{text}\n"))
}

#[test]
fn another_effect_with_the_same_counts_differs() -> Result<(), String> {
    let root = checkout("join-differs")?;
    for (name, change, says) in CHANGES {
        let (answer, report) = joined(&root, name, &mut sides(change)?)?;
        let (word, why) = word(&report, 0)?;
        if answer.code != Some(1) || word != "differs" || !why.contains(says) {
            return Err(format!("`{name}` must differ by `{says}`: {word}, {why}"));
        }
    }
    Ok(())
}

#[test]
fn what_an_earlier_case_did_otherwise_is_no_later_one_s_start() -> Result<(), String> {
    let root = checkout("join-since")?;
    // What was said is not in the state, so the next case begins in the same one.
    let mut spoken = sides(|made| {
        command(made)?.exit = Some(3);
        Ok(())
    })?;
    let (_, report) = joined(&root, "spoken", &mut spoken)?;
    if word(&report, 1)?.0 != "matched" {
        return Err(format!("the second must be matched: {report}"));
    }
    let mut written = sides(|made| column(made, "status", "lost"))?;
    let (_, report) = joined(&root, "written", &mut written)?;
    for nth in 1..CASES.len() {
        let (word, why) = word(&report, nth)?;
        if word != "unverified" || !why.contains("not one since send/a-parcel.spec.ts") {
            return Err(format!("the case at {nth} began otherwise: {word}, {why}"));
        }
    }
    // One name of the first run stands for one of the second, in every later case too.
    let mut names = sides(|made| {
        let seen = made.case(1)?;
        *seen = renamed(seen, |json| json.replace("<name 2>", "<name 1>"))?;
        Ok(())
    })?;
    let (_, report) = joined(&root, "names", &mut names)?;
    let (word, why) = word(&report, 1)?;
    if word == "differs" && why.contains("its words") {
        Ok(())
    } else {
        Err(format!("a name stands for one alone: {word}, {why}"))
    }
}

#[test]
fn what_cannot_be_compared_is_never_matched() -> Result<(), String> {
    let root = checkout("join-unclear")?;
    for (name, change, says) in UNCLEAR {
        let mut sides = sides(change)?;
        if name.ends_with("-both") || name.ends_with("-by-both") {
            change(&mut sides[0].run)?;
        }
        if name == "a-time-of-no-case" {
            // Neither is of its case, so nothing says what either should be.
            column(&mut sides[0].run, "made_at", "2026-10-24T12:30:00Z")?;
        }
        let (answer, report) = joined(&root, name, &mut sides)?;
        let (word, why) = word(&report, 0)?;
        if answer.code != Some(1) || word != "unverified" || !why.contains(says) {
            return Err(format!(
                "`{name}` must be unverified by `{says}`: {word}, {why}"
            ));
        }
    }
    let mut both = sides(|_| Ok(()))?;
    for side in &mut both {
        kept::fail(side.run.case(3)?, "it broke");
    }
    let (_, report) = joined(&root, "both-fail", &mut both)?;
    let found = word(&report, 3)?;
    if found == ("unverified".to_owned(), "[\"neither passes\"]".to_owned()) {
        Ok(())
    } else {
        Err(format!("a pair that fails alike is no match: {found:?}"))
    }
}

#[test]
fn a_side_that_does_not_count_matches_nothing() -> Result<(), String> {
    let root = checkout("join-grounds")?;
    for (name, spoil, says) in SPOILS {
        let mut sides = sides(|_| Ok(()))?;
        spoil(&mut sides[1])?;
        sides[1].manifest = sides[1].manifest.clone().sealed()?;
        let (answer, _) = joined(&root, name, &mut sides)?;
        let is_none = !answer.said.contains(": matched;");
        if answer.code != Some(1) || !is_none || !answer.said.contains(says) {
            return Err(format!(
                "`{name}` must say `{says}`, and match nothing: {answer:?}"
            ));
        }
    }
    Ok(())
}

#[test]
fn what_both_leave_unsaid_is_no_agreement() -> Result<(), String> {
    let root = checkout("join-unsaid")?;
    for (name, spoil, says) in UNSAID {
        let mut sides = sides(|_| Ok(()))?;
        for side in &mut sides {
            spoil(&mut side.run.run);
            spoil(&mut side.control.run);
        }
        let (answer, _) = joined(&root, name, &mut sides)?;
        let is_said = answer.said.matches(says).count() == 2;
        if answer.code != Some(1) || !is_said || answer.said.contains(": matched;") {
            return Err(format!("`{name}` must say `{says}` of both: {answer:?}"));
        }
    }
    Ok(())
}

#[test]
fn another_input_of_a_case_is_named_and_not_compared() -> Result<(), String> {
    let root = checkout("join-inputs")?;
    let mut sides = sides(|_| Ok(()))?;
    // A helper of all is another, and its run was given it.
    let helpers: BTreeMap<String, String> = kept::words(&[("reed.config.ts", "another config\n")]);
    let side = &mut sides[1];
    side.run.helpers.clone_from(&helpers);
    side.control.helpers = helpers;
    let mut manifest = manifest("clay", &side.run)?;
    manifest = manifest.sealed()?;
    side.manifest = manifest;
    let (_, report) = joined(&root, "config", &mut sides)?;
    let (found, why) = word(&report, 0)?;
    if found != "unverified" || !why.contains("another input: reed.config.ts") {
        return Err(format!("the config is another: {found}, {why}"));
    }
    // A run that was given another file than its manifest has says so by its own hashes.
    sides[1] = Side::new("clay")?;
    sides[1].run.helpers = kept::words(&[("reed.config.ts", "a planted config\n")]);
    let (_, report) = joined(&root, "given", &mut sides)?;
    let (found, why) = word(&report, 0)?;
    if found != "unverified" || !why.contains("clay: it was given another reed.config.ts") {
        return Err(format!("it was given another config: {found}, {why}"));
    }
    Ok(())
}

#[test]
fn what_is_no_pair_is_refused_and_leaves_no_report() -> Result<(), String> {
    let root = checkout("join-refused")?;
    let [mut one, mut two] = sides(|_| Ok(()))?;
    let (one, two) = (one.put(&root)?, two.put(&root)?);
    let kept = root.join("kept/report.json");
    let public = root.join("report.json");
    let document = root.join("claim.md");
    support::put(&document, "56 of 56 passed\n")?;
    let (kept, public) = (kept.as_path(), public.as_path());
    let runs: [(&str, [&Path; 5], &str); 4] = [
        (
            "one-engine",
            [&one[0], &one[1], &one[0], &one[1], kept],
            "both are of reed",
        ),
        (
            "a-document",
            [&one[0], &one[1], &two[0], &document, kept],
            "claim.md",
        ),
        (
            "a-public-place",
            [&one[0], &one[1], &two[0], &two[1], public],
            "it is private",
        ),
        (
            "no-manifest",
            [&one[0], &one[1], &document, &two[1], kept],
            "claim.md",
        ),
    ];
    for (name, [manifest, run, other, others, out], says) in runs {
        let words: [&OsStr; 9] = [
            "join".as_ref(),
            "--one".as_ref(),
            manifest.as_ref(),
            run.as_ref(),
            "--other".as_ref(),
            other.as_ref(),
            others.as_ref(),
            "--out".as_ref(),
            out.as_ref(),
        ];
        support::refused(name, &support::parity(&root, &words)?, says)?;
        if out.exists() {
            return Err(format!("`{name}` left a report"));
        }
    }
    Ok(())
}
