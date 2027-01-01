//! `ignibyte-parity receipt`: what a gate is enough for is read from one gate, whole, and
//! each proof says what it leaves out. The planted gates are `planted/receipt/`: a full one,
//! a feature's, and one from before a log named its receipt and its programs.

use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use ignibyte_parity::Error;
use ignibyte_parity::receipt::Receipt;
use ignibyte_parity::receipt::Scope;
use ignibyte_parity::receipt::Standing;
use ignibyte_parity::receipt::TOOLS;
use ignibyte_parity::receipt::claims;

use crate::support;

/// The variable that writes what the full gate is read as.
const WRITE: &str = "IGNIBYTE_GOLDEN";

/// The top of the repository.
fn top() -> PathBuf {
    Path::new(support::CRATE).join("../..")
}

/// The planted file `name`.
fn planted(name: &str) -> Result<String, String> {
    let path = Path::new(support::CRATE).join("planted/receipt").join(name);
    fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
}

/// The gate planted as `name`, with its receipt.
fn gate(name: &str) -> Result<(String, String), String> {
    let log = planted(&format!("{name}.log"))?;
    Ok((log, planted(&format!("{name}.receipt"))?))
}

/// Holds what was `read` to a refusal that says `why`.
fn refused<T>(what: &str, read: Result<T, Error>, why: &str) -> Result<(), String> {
    match read {
        Err(Error::Refused(said)) if said.contains(why) => Ok(()),
        Err(error) => Err(format!("{what} must be refused with `{why}`: {error}")),
        Ok(_) => Err(format!("{what} must be refused with `{why}`, and was read")),
    }
}

/// `text` with `from`, which it has, made `to`.
fn edited(text: &str, from: &str, to: &str) -> Result<String, String> {
    if text.contains(from) {
        Ok(text.replacen(from, to, 1))
    } else {
        Err(format!("the planted text has no `{from}`"))
    }
}

/// `log` with the seal it has made that of the receipt `text`.
fn sealed(log: &str, text: &str) -> Result<String, String> {
    let line = log.lines().find(|line| line.starts_with("gate-seal: "));
    let was = line.and_then(|line| line.split(' ').next_back());
    let was = was.ok_or("the planted log has no seal")?;
    let is = rustal_wf::digest(text).replace("sha256:", "");
    Ok(log.replace(was, &is))
}

#[test]
fn a_gate_is_read_for_what_it_is_enough_for() -> Result<(), String> {
    let said = |error: Error| error.to_string();
    let (log, receipt) = gate("full")?;
    let full = Receipt::read(&log, Some(&receipt)).map_err(said)?;
    full.is_for(Scope::Full).map_err(said)?;
    full.is_tool("ignibyte", b"ignibyte").map_err(said)?;
    if !full.open().is_empty() {
        return Err(format!("nothing of a full gate is open: {:?}", full.open()));
    }
    let tree = full.log.seal.as_ref().map(|seal| seal.fingerprint.clone());
    let tree = tree.unwrap_or_default();
    if full.standing(&tree) != Standing::Current
        || full.standing("other") != Standing::Stale("other".to_owned())
    {
        return Err("a gate is current for its own tree alone".to_owned());
    }
    let (log, receipt) = gate("feature")?;
    let feature = Receipt::read(&log, Some(&receipt)).map_err(said)?;
    let told = format!("{full}\n{feature}");
    let golden = Path::new(support::CRATE).join("planted/receipt/read.txt");
    if std::env::var(WRITE).is_ok_and(|how| how == "write") {
        fs::write(&golden, &told).map_err(|error| error.to_string())?;
    }
    if planted("read.txt")? != told {
        return Err(format!("planted/receipt/read.txt must be:\n{told}"));
    }
    refused(
        "a feature's gate for a milestone",
        feature.is_for(Scope::Full),
        "for a milestone",
    )?;
    let older = Receipt::read(&planted("older.log")?, None).map_err(said)?;
    let open = older.open().join("\n");
    if older.log.lanes.len() != 21
        || older.standing(&tree) != Standing::Unrecorded
        || !open.contains("scope, tree and commit: unrecorded")
        || !TOOLS.iter().all(|name| open.contains(name))
    {
        return Err(format!(
            "an older log is read, and says what it has not: {open}"
        ));
    }
    refused(
        "an older log for a milestone",
        older.is_for(Scope::Full),
        "does not say its scope",
    )?;
    refused(
        "a receipt beside an older log",
        Receipt::read(&planted("older.log")?, Some(&receipt)),
        "names no receipt",
    )
}

/// Which gate, a text of its log, what it becomes, and why it is then refused.
const LOGS: [(&str, &str, &str, &str); 22] = [
    (
        "full",
        "gate-result: proofs passed\n",
        "",
        "the lane `proofs`, which did not run",
    ),
    (
        "older",
        "gate-result: browser passed\n",
        "",
        "the lane `browser` did not run",
    ),
    (
        "feature",
        "gate-time: affected 18s\ngate-result: affected passed\n",
        "",
        "the lane `affected` did not run",
    ),
    (
        "full",
        "gate-result: pins passed",
        "gate-result: pins failed",
        "the lane `pins` is red",
    ),
    (
        "full",
        "gate-result: browser passed",
        "gate-result: browser skipped (no browser suite)",
        "the lane `browser` did not run",
    ),
    (
        "full",
        "gate-result: guard passed\n",
        "gate-result: guard passed\ngate-result: shell passed\n",
        "the lane `shell` is told twice",
    ),
    (
        "feature",
        "gate-seal: feature ",
        "gate-seal: full ",
        "the lane `app` did not run",
    ),
    (
        "full",
        "gate-seal: full ",
        "gate-seal: feature ",
        "`affected`",
    ),
    ("full", "gate-summary: ", "", "cut short"),
    ("full", "green (21 passed)", "green (20 passed)", "21 lanes"),
    (
        "full",
        "gate-seal: full ",
        "gate-seal: whole ",
        "is no seal",
    ),
    (
        "feature",
        " surface,likeness trial",
        " browser trial",
        "the lane `browser`, which did not run",
    ),
    (
        "full",
        " surface,likeness trial 1.0",
        "",
        "does not name a program by its hash and the lanes",
    ),
    (
        "full",
        "gate-tool: trial ",
        "gate-tool: rustc ",
        "the program `rustc` is told twice",
    ),
    (
        "full",
        "gate-result: receipt passed\n",
        "gate-result: receipt passed\ngate-tool: trial unrecorded\n",
        "after the receipt was written",
    ),
    (
        "full",
        "gate-result: shell passed\n",
        "gate-result: shell passed\nproved   crates/planted another_law\n",
        "outside the lane `proofs`",
    ),
    (
        "full",
        "gate-result: proofs passed\n",
        "gate-result: proofs passed\nrefused  crates/planted another_law: \"no\"\n",
        "outside the lane `proofs`",
    ),
    (
        "full",
        "(21 passed)\n",
        "(21 passed)\nproved   crates/planted another_law\n",
        "after the gate's summary",
    ),
    (
        "full",
        "proved   crates/planted a_law_that_holds\n",
        "proved   crates/planted a_law_that_holds\nproved   crates/planted a_law_that_holds\n",
        "is told twice",
    ),
    (
        "feature",
        "gate-result: app skipped",
        "gate-result: affected skipped (--feature)\ngate-result: app skipped",
        "the lane `affected` is told twice",
    ),
    (
        "full",
        "gate-result: app passed\n",
        "gate-result: app skipped (--diff)\ngate-result: app passed\n",
        "the lane `app` is told twice",
    ),
    (
        "full",
        "gate-time: pins 8s\n",
        "gate-time: deny 8s\n",
        "the time of the lane `deny`",
    ),
];

#[test]
fn a_gate_that_is_not_whole_is_refused() -> Result<(), String> {
    for (name, from, to, why) in LOGS {
        let text = edited(&planted(&format!("{name}.log"))?, from, to)?;
        let what = format!("{name} with `{from}` made `{to}`");
        refused(&what, Receipt::read(&text, None), why)?;
    }
    let (full, whole) = gate("full")?;
    let (feature, narrow) = gate("feature")?;
    let two = format!("{feature}{full}");
    refused("two gates", Receipt::read(&two, None), "is of one gate")?;
    // The first seventeen of one gate, and the rest of another, which its receipt fits.
    let (head, _) = feature.split_once("=== affected ===").unwrap_or_default();
    let (_, tail) = full.split_once("=== app ===").unwrap_or_default();
    let mixed = Receipt::read(&format!("{head}{tail}"), Some(&whole));
    refused(
        "a feature's lanes, then a full gate's",
        mixed,
        "a full one's",
    )?;
    for lane in ["guard", "pins", "affected"] {
        let mark = format!("=== {lane} ===");
        let cut = if lane == "affected" {
            "=== app ==="
        } else {
            &mark
        };
        let (head, _) = full.split_once(cut).unwrap_or_default();
        let (_, tail) = feature.split_once(&mark).unwrap_or_default();
        let mixed = Receipt::read(&format!("{head}{mark}{tail}"), Some(&narrow));
        let what = format!("a full gate's lanes, then a feature's from `{lane}`");
        refused(&what, mixed, "does not begin with the `delivery:` lines")?;
    }
    let another = Receipt::read(&full, Some(&narrow));
    refused(
        "another gate's receipt",
        another,
        "the log names the receipt",
    )?;
    let program = Receipt::read(&full, Some(&whole)).map_err(|error| error.to_string())?;
    let is_tool = program.is_tool("ignibyte", b"another");
    refused("another program", is_tool, "and this one is")
}

/// The first line of the planted feature's log.
const OF: &str = "delivery: TICKET-901, TICKET-902 of PAR-90, a feature gate\n";

/// The two lines after it.
const CASES: &str = "delivery: affected: browser functional/one.spec.ts\n\
                     delivery: affected: scenarios do-thing/well\n";

/// Which gate, a text of its log, what it becomes, and why it is then refused, with no
/// receipt at hand.
const HEADERS: [(&str, &str, &str, &str); 13] = [
    ("feature", OF, "", "before the line that says whose"),
    ("feature", CASES, "", "do not name each case once"),
    (
        "feature",
        CASES,
        "delivery: affected: scenarios do-thing/well\ndelivery: affected: scenarios do-thing/well\n",
        "do not name each case once",
    ),
    (
        "feature",
        CASES,
        "delivery: affected: none\ndelivery: affected: scenarios do-thing/well\n",
        "do not name each case once",
    ),
    (
        "feature",
        "delivery: affected: scenarios do-thing/well",
        "delivery: affected: ",
        "do not name each case once",
    ),
    (
        "feature",
        CASES,
        "delivery: TICKET-901, TICKET-902 of PAR-90, a feature gate\n",
        "begins a second delivery",
    ),
    ("feature", "PAR-90", "ninety", "does not say whose delivery"),
    ("feature", "TICKET-902", "", "does not say whose delivery"),
    (
        "feature",
        ", a feature gate",
        "",
        "does not say whose delivery",
    ),
    (
        "feature",
        "TICKET-902",
        "TICKET-901",
        "does not say whose delivery",
    ),
    (
        "feature",
        "=== guard ===\n",
        "=== guard ===\ndelivery: affected: app\n",
        "stands among the lanes",
    ),
    (
        "full",
        "=== shell ===\n",
        "delivery: TICKET-901 of PAR-90, a feature gate\n=== shell ===\n",
        "a full one's",
    ),
    (
        "older",
        "=== shell ===\n",
        "delivery: TICKET-901 of PAR-90, a feature gate\n=== shell ===\n",
        "a full one's",
    ),
];

/// A text of the feature's log, what it becomes, and what its receipt then says otherwise.
const CONTRARY: [(&str, &str, &str); 7] = [
    ("TICKET-901, TICKET-902 of", "TICKET-901 of", "tickets"),
    (
        "TICKET-901, TICKET-902 of",
        "TICKET-902, TICKET-901 of",
        "tickets",
    ),
    ("PAR-90", "PAR-91", "section"),
    (
        CASES,
        "delivery: affected: scenarios do-thing/well\ndelivery: affected: browser functional/one.spec.ts\n",
        "affected cases",
    ),
    (
        CASES,
        "delivery: affected: scenarios do-thing/well\n",
        "affected cases",
    ),
    ("one.spec.ts", "two.spec.ts", "affected cases"),
    (CASES, "delivery: affected: none\n", "affected cases"),
];

#[test]
fn a_features_gate_begins_as_its_receipt_says() -> Result<(), String> {
    let (log, receipt) = gate("feature")?;
    let bare = edited(&edited(&log, OF, "")?, CASES, "")?;
    let read = Receipt::read(&bare, Some(&receipt));
    refused("a feature's with no header", read, "does not begin with")?;
    for (name, from, to, why) in HEADERS {
        let text = edited(&planted(&format!("{name}.log"))?, from, to)?;
        let what = format!("{name} with `{from}` made `{to}`");
        refused(&what, Receipt::read(&text, None), why)?;
    }
    for (from, to, what) in CONTRARY {
        let read = Receipt::read(&edited(&log, from, to)?, Some(&receipt));
        let why = format!("do not say the same {what}");
        refused(&format!("`{from}` made `{to}`"), read, &why)?;
    }
    // A plan with no case says so in the log, and the receipt has no line of one.
    let cases = "case browser functional/one.spec.ts\ncase scenarios do-thing/well\n";
    let receipt = edited(&receipt, cases, "")?;
    let log = edited(&log, CASES, "delivery: affected: none\n")?;
    Receipt::read(&sealed(&log, &receipt)?, Some(&receipt)).map_err(|error| error.to_string())?;
    // Those lines are the gate's own.
    let gate =
        fs::read_to_string(top().join("bin/delivery.py")).map_err(|error| error.to_string())?;
    let printed = [
        "print(f\"delivery: {', '.join(said['tickets'])} of {said['section']}, a feature gate\")",
        "for case in said[\"cases\"] or [\"none\"]:",
        "print(f\"delivery: affected: {case}\")",
    ];
    match printed.iter().find(|line| !gate.contains(**line)) {
        Some(line) => Err(format!(
            "bin/delivery.py no longer has `{line}`, which src/receipt/header.rs reads"
        )),
        None => Ok(()),
    }
}

/// Which receipt, a text of it, what it becomes, and why it is then refused, though the log
/// names it by its new bytes.
const RECEIPTS: [(&str, &str, &str, &str); 20] = [
    (
        "feature",
        "scope feature",
        "scope full",
        "a full receipt has no line",
    ),
    (
        "feature",
        "tickets TICKET-901, TICKET-902\n",
        "",
        "one `tickets`",
    ),
    ("full", "scope full\n", "", "one `scope`"),
    (
        "full",
        "scope full\n",
        "scope full\nscope full\n",
        "one `scope`",
    ),
    (
        "full",
        " browser receipt",
        " receipt",
        "has not the lanes of a full gate",
    ),
    ("full", "head 135", "head 136", "another head"),
    (
        "full",
        "scope full\n",
        "scope full\nresult 901/REQ-001 901/V-1 none\n",
        "has no line `result`",
    ),
    // One of two is lost, or says nothing.
    (
        "feature",
        "\nran 902/V-1 TREE WHY",
        "",
        "nothing says what content `902/V-1` ran on",
    ),
    (
        "feature",
        "\nresult 902/REQ-001 902/V-1 TWO",
        "",
        "names no check of TICKET-902",
    ),
    (
        "feature",
        "ran 902/V-1 TREE WHY",
        "ran ",
        "does not say what a check ran on",
    ),
    (
        "feature",
        "result 902/REQ-001 902/V-1 TWO",
        "result ",
        "is no result",
    ),
    (
        "feature",
        "ran 902/V-1 TREE WHY",
        "ran 902/V-1 TREE",
        "does not say what a check ran on",
    ),
    (
        "feature",
        "result 902/REQ-001 902/V-1 TWO",
        "result 902/REQ-001 902/V-1 two",
        "names no evidence",
    ),
    (
        "feature",
        "ran 902/V-1 TREE WHY",
        "ran 901/V-1 TREE WHY",
        "tells twice what `901/V-1` ran on",
    ),
    (
        "feature",
        "ran 902/V-1 TREE WHY",
        "ran 902/V-1 TREE WHY\nran 902/V-2 TREE WHY",
        "`902/V-2` ran, and no result",
    ),
    (
        "feature",
        "result 902/REQ-001 902/V-1 TWO",
        "result 902/REQ-001 902/V-1 TWO\nresult 902/REQ-001 902/V-1 TWO",
        "has `902/REQ-001 902/V-1` twice",
    ),
    (
        "feature",
        "tickets TICKET-901, TICKET-902",
        "tickets TICKET-901",
        "is of no ticket it names",
    ),
    (
        "feature",
        "tickets TICKET-901, TICKET-902",
        "tickets TICKET-901, TICKET-901",
        "does not name each ticket once",
    ),
    (
        "feature",
        "section PAR-90",
        "section ninety",
        "`section` or `plan`",
    ),
    ("full", "2026-12-31T", "2026-13-31T", "`written` is none"),
];

/// `text` with the planted hash that each word in capitals stands for.
fn hashed(text: &str) -> String {
    let words = [("TREE", "tree feature"), ("WHY", "why"), ("TWO", "two")];
    words.iter().fold(text.to_owned(), |text, (word, of)| {
        text.replace(word, &rustal_wf::digest(of).replace("sha256:", ""))
    })
}

#[test]
fn a_receipt_says_what_its_gate_says() -> Result<(), String> {
    for (name, from, to, why) in RECEIPTS {
        let (log, receipt) = gate(name)?;
        let receipt = edited(&receipt, &hashed(from), &hashed(to))?;
        let what = format!("{name}'s receipt with `{from}` made `{to}`");
        let read = Receipt::read(&sealed(&log, &receipt)?, Some(&receipt));
        refused(&what, read, why)?;
    }
    let (log, receipt) = gate("feature")?;
    let kept: Vec<&str> = receipt
        .lines()
        .filter(|line| !line.starts_with("result "))
        .collect();
    let receipt = kept.join("\n") + "\n";
    let read = Receipt::read(&sealed(&log, &receipt)?, Some(&receipt));
    refused("a feature's with no named check", read, "names no check of")?;
    // One check may stand for two requirements.
    let receipt = planted("feature.receipt")?;
    let twice = edited(
        &receipt,
        &hashed("result 902/REQ-001 902/V-1 TWO"),
        &hashed("result 902/REQ-001 902/V-1 TWO\nresult 902/REQ-002 902/V-1 TWO"),
    )?;
    let read = Receipt::read(&sealed(&log, &twice)?, Some(&twice));
    let read = read.map_err(|error| error.to_string())?;
    if !read.open().is_empty() {
        return Err(format!("nothing of it is open: {:?}", read.open()));
    }
    // A program whose version nobody said is known by its bytes, and that is told.
    for version in ["", " ", "  ", " unrecorded"] {
        let mute = edited(
            &log,
            " surface,likeness trial 1.0",
            &format!(" surface,likeness{version}"),
        )?;
        let mute = Receipt::read(&mute, None).map_err(|error| error.to_string())?;
        if !mute
            .open()
            .contains(&"versions unrecorded: trial".to_owned())
        {
            return Err(format!("`{version}` is no version: {:?}", mute.open()));
        }
    }
    Ok(())
}

#[test]
fn each_proof_says_what_it_leaves_out() -> Result<(), String> {
    let said = |error: Error| error.to_string();
    let claims = claims::all(&top()).map_err(said)?;
    let mute = claims
        .iter()
        .find(|claim| claim.says.is_empty() || claim.leaves_out.is_empty());
    if let Some(claim) = mute {
        return Err(format!("`{}` says nothing of itself", claim.proof));
    }
    let mut log = Receipt::read(&planted("full.log")?, None)
        .map_err(said)?
        .log;
    log.proved.clear();
    log.refused.clear();
    for claim in &claims {
        log.proved.insert(claim.proof.clone());
        log.refused.insert(claim.proof.clone());
    }
    claims::proved(&claims, &log).map_err(said)?;
    let extra = "crates/planted another_law";
    log.refused.insert(extra.to_owned());
    refused(
        "a planted break of no claim",
        claims::proved(&claims, &log),
        "refused a planted break of `crates/planted another_law`",
    )?;
    log.refused.remove(extra);
    log.proved.insert(extra.to_owned());
    refused(
        "a proof of no claim",
        claims::proved(&claims, &log),
        "proved `crates/planted another_law`",
    )?;
    log.proved.remove(extra);
    let row = "crates/proofs a_row_is_its_owners_alone";
    log.refused.remove(row);
    refused(
        "a proof with no planted break",
        claims::proved(&claims, &log),
        row,
    )?;
    log.proved.remove(row);
    refused(
        "a proof that was not run",
        claims::proved(&claims, &log),
        "was proved",
    )?;
    let told = support::parity(
        &top(),
        &["receipt", "--claim", "a_row_is_its_owners_alone"].map(OsStr::new),
    )?;
    let wanted = [
        "HTTP, database and browser behavior is not established",
        "related test: tests/browser/functional/notes.spec.ts, trial/tests/product/keep-notes/another-users-note.spec.ts",
        "neither the proof nor this list says that it ran",
        "proved: not known",
    ];
    if told.code != Some(1) || !wanted.iter().all(|one| told.said.contains(one)) {
        return Err(format!(
            "the visibility proof must say {wanted:?}: {told:?}"
        ));
    }
    Ok(())
}

/// What a proof leaves out is the checkout's word, as its proofs are, and not the program's.
#[test]
fn what_a_proof_leaves_out_is_read_where_the_proof_is() -> Result<(), String> {
    let said = |error: Error| error.to_string();
    let root = support::scratch("claims-of-another-tree")?;
    for name in ["bin", "lean", "tests", "trial"] {
        linked(&top().join(name), &root.join(name))?;
    }
    let ours = root.join("crates/parity");
    fs::create_dir_all(&ours).map_err(|error| error.to_string())?;
    for name in ["platform", "workflow", "proofs", "recipes"] {
        linked(
            &top().join("crates").join(name),
            &root.join("crates").join(name),
        )?;
    }
    let row = "proof = \"crates/proofs a_row_is_its_owners_alone\"\n";
    let rows = fs::read_to_string(top().join("crates/parity/claims.toml"))
        .map_err(|error| error.to_string())?;
    let (before, after) = rows.split_once(row).ok_or("the row is gone")?;
    let (_, after) = after.split_once('\n').ok_or("the row ends")?;
    let other = format!("{before}{row}leaves_out = \"what another tree says\"\n{after}");
    fs::write(ours.join("claims.toml"), other).map_err(|error| error.to_string())?;
    let claims = claims::all(&root).map_err(said)?;
    let is_other = |claim: &claims::Claim| {
        claim.proof == "crates/proofs a_row_is_its_owners_alone"
            && claim.leaves_out == "what another tree says"
    };
    if !claims.iter().any(is_other) {
        return Err("the program answered with its own rows, and not the checkout's".to_owned());
    }
    fs::remove_file(ours.join("claims.toml")).map_err(|error| error.to_string())?;
    match claims::all(&root) {
        Err(Error::Io { .. }) => Ok(()),
        other => Err(format!(
            "a checkout with no rows must be refused: {other:?}"
        )),
    }
}

/// Makes `to` a link to `from`.
fn linked(from: &Path, to: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(from, to).map_err(|error| format!("{}: {error}", to.display()))
}

/// The lanes stand in `bin/delivery.py` and the programs in `bin/tools.sh`: both lists here
/// are held to those.
#[test]
fn the_lanes_and_the_programs_are_the_gates_own() -> Result<(), String> {
    let mut python = Command::new("/usr/bin/python3");
    let script = "import sys; sys.path.insert(0, 'bin'); import delivery; \
                  print(' '.join(delivery.LANES['full'])); print(' '.join(delivery.LANES['feature']))";
    python.args(["-IBc", script]).current_dir(top());
    let told = support::answer(python)?.done()?.said;
    let ours = [Scope::Full, Scope::Feature].map(|scope| scope.lanes().join(" "));
    if told.trim_end() != ours.join("\n") {
        return Err(format!(
            "bin/delivery.py has the lanes:\n{told}and here: {ours:?}"
        ));
    }
    let mut shell = Command::new("/bin/bash");
    shell
        .args(["bin/tools.sh", "tell", "/dev/null"])
        .current_dir(top());
    let told = support::answer(shell)?.done()?.said;
    let lines: Vec<String> = TOOLS
        .iter()
        .map(|name| format!("gate-tool: {name} unrecorded"))
        .collect();
    if told.lines().eq(lines.iter()) {
        Ok(())
    } else {
        Err(format!(
            "with no lane that ran, bin/tools.sh must tell {lines:#?}, and told {told}"
        ))
    }
}
