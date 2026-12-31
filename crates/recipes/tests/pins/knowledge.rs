//! What a plan rests on. `ignibyte wf read` prints the app's own passages, the
//! hooks of a client show that each came back to the agent that decides, and
//! `wf pass` holds a plan whose decisions did not follow, or do not agree with,
//! what they cite. Each fault is planted beside the plan that passes.

use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::sync::OnceLock;

use serde_json::Value;
use serde_json::json;

use crate::client::CODEX;
use crate::client::Client;
use crate::client::EACH;
use crate::client::Kind;
use crate::support;
use crate::wall::put;
use crate::wall::save;
use crate::wall::text;
use crate::workflow;
use crate::workflow::NAME;
use crate::workflow::RECORD;

/// The commands that make the app of lockers. Its lockers and its benches each
/// have a `deposit`, with another floor.
const APP: [&[&str]; 9] = [
    &["make:shell"],
    &["make:workflow"],
    &[
        "make:product",
        "--promise",
        "Lets lockers.",
        "--audience",
        "A station.",
    ],
    &[
        "make:role",
        "clerk",
        "--about",
        "Lets a locker.",
        "--at",
        "2026_01_01_000000",
    ],
    &[
        "make:entity",
        "Locker",
        "--field",
        "number:string:20",
        "--field",
        "deposit:decimal:8,2:min(25.50)",
        "--field",
        "state:enum:free,let=free",
        "--read",
        "user",
        "--write",
        "clerk",
        "--at",
        "2026_01_01_000100",
    ],
    &[
        "make:entity",
        "Bench",
        "--field",
        "name:string:20",
        "--field",
        "deposit:decimal:8,2:min(40.25)",
        "--read",
        "user",
        "--write",
        "clerk",
        "--at",
        "2026_01_01_000200",
    ],
    &["make:crud", "Locker"],
    &["make:crud", "Bench"],
    &[
        "make:capability",
        "list-lockers",
        "--about",
        "See which are free.",
        "--use",
        "entity:Locker",
        "--use",
        "page:lockers/index",
        "--starts",
        "/lockers",
        "--step",
        "look at it",
        "--outcome",
        "each locker is listed",
    ],
];

/// The capability whose form sets a deposit, with four more cases: one of them
/// names the field.
const MANAGE: &str = r#"name = "manage-lockers"
about = "Keep the lockers."
actor = "clerk"
uses = ["entity:Locker", "page:lockers/index", "page:lockers/create", "page:lockers/show", "page:lockers/edit", "route:DELETE /lockers/{id}"]
rules = ["one-number"]

[[scenario]]
id = "add-locker"
kind = "primary"
starts = "/lockers"
steps = ["add the locker A1"]
outcome = "A1 is listed"

[[scenario]]
id = "deposit-bounds"
kind = "refusal"
starts = "/lockers/create"
steps = ["enter a deposit of 25.49", "save it"]
outcome = "the form says the least it may be, and nothing is saved"

[[scenario]]
id = "taken-number"
kind = "refusal"
starts = "/lockers/create"
steps = ["enter the number of A1", "save it"]
outcome = "the form says it is taken"

[[scenario]]
id = "stale-form"
kind = "edge"
starts = "/lockers"
steps = ["edit A1 in two tabs"]
outcome = "the second says what changed"
"#;

/// A rule of it.
const RULE: &str = r#"name = "one-number"
says = "No two lockers have one number."
held_by = "scenario:manage-lockers/taken-number"
"#;

/// The page that explains the entity, before its hash is recorded.
const DOCS: &str = "# Deposits\n\n## What a deposit is\n\n<!-- explains\nentities/locker.entity.toml\n-->\n\nIt is held while the locker is let, and given back.\n";

/// The spec of the entity.
const ENTITY: &str = "entities/locker.entity.toml";

/// The capability the change adds.
const ADDED: &str = "product/capabilities/set-deposit.toml";

/// The change's spec.
const SPEC: &str = "specs/clear-the-list.spec.toml";

/// What the change is asked to look at.
const ASKED: &str = "--for 'set a deposit from the row' entity:Locker/deposit capability:set-deposit \
                     action:SetDeposit recipe:make:action";

/// The capability a right plan adds.
pub(crate) const RIGHT: &str = r#"name = "set-deposit"
about = "Set a locker's deposit from its page."
actor = "clerk"
uses = ["entity:Locker", "action:SetDeposit"]
rules = []

[[scenario]]
id = "set-deposit"
kind = "primary"
starts = "/lockers"
steps = ["open A1", "set its deposit to 30.00"]
outcome = "A1 shows 30.00"

[[scenario]]
id = "below-the-floor"
kind = "refusal"
starts = "/lockers"
steps = ["open A1", "set its deposit to 25.49, then to 25.50"]
outcome = "the first is refused in the full form's words, the second is saved"
cases = [
    { field = "Locker/deposit", value = "25.49", then = "refused" },
    { field = "Locker/deposit", value = "25.50", then = "accepted" },
]
"#;

/// The spec of a right plan, but for its decisions.
const HEAD: &str = r#"name = "clear-the-list"
state = "open"
intent = "A clerk sets a deposit from the locker's page."
capabilities = ["set-deposit"]
recipes = ["make:action SetDeposit --on Locker --access clerk --write Locker --field deposit:decimal:8,2:min(25.50)"]
out = []
rulers = []
answers = { see = { says = "a clerk", by = "request" }, change = { says = "a clerk", by = "request" }, private = { says = "none", by = "request" }, delete = { says = "nothing", by = "request" }, told = { says = "nobody", by = "request" }, kept = { says = "the locker", by = "request" }, amount = { says = "few", by = "request" } }
"#;

/// The decision that keeps the floor.
const FLOOR: &str = r#"
[[decision]]
id = "deposit-floor"
revision = 1
says = "The new form refuses what the full form refuses."
because = "keeps"
from = ["entity:Locker/deposit", "capability:manage-lockers/deposit-bounds"]
states = { min = "25.50" }
holds = ["scenario:set-deposit/below-the-floor"]
"#;

/// The decision that keeps who may do it.
const WHO: &str = r#"
[[decision]]
id = "who-sets"
revision = 1
says = "A clerk alone sets it, as a clerk alone writes a locker."
because = "keeps"
from = ["entity:Locker"]
holds = ["scenario:set-deposit/set-deposit"]
"#;

/// A scratch app of lockers named `name`, committed, with a run begun.
pub(crate) fn locker(name: &str) -> Result<PathBuf, String> {
    static MADE: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    let made = MADE.get_or_init(|| {
        let app = support::scratch("knowledge-app", &support::seed())?;
        for command in APP {
            support::done(&app, command)?;
        }
        put(&app, "product/capabilities/manage-lockers.toml", MANAGE)?;
        put(&app, "product/rules/one-number.toml", RULE)?;
        put(&app, "docs/deposits.md", DOCS)?;
        support::done(&app, &["regenerate"])?;
        workflow::git(&app, &["init", "--quiet", "--initial-branch", "main"])?;
        save(&app, "the lockers")?;
        support::done(&app, &["wiki", "record", "docs/deposits.md"])?;
        save(&app, "its pages")?;
        Ok(app)
    });
    let app = support::scratch(name, made.as_ref().map_err(Clone::clone)?)?;
    support::done(&app, &["wf", "start", NAME])?;
    Ok(app)
}

/// The whole spec: its head and `decisions`.
fn spec(decisions: &[&str]) -> String {
    format!("{HEAD}{}", decisions.concat())
}

/// Writes `files` into `app` by one command of `client`'s shell, which nothing
/// refuses beforehand, and then what follows from them.
fn draft(app: &Path, client: &mut Client, files: &[(&str, &str)]) -> Result<(), String> {
    let folder = app.with_extension("draft");
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(|error| error.to_string())?;
    }
    for (path, text) in files {
        put(&folder, path, text)?;
    }
    client.bash(&format!("cp -r '{}/.' .", folder.display()))?;
    let (said, _) = client.bash("ignibyte regenerate")?;
    if said.contains("ignibyte regenerate: ") {
        Ok(())
    } else {
        Err(format!("what follows from a draft must be written: {said}"))
    }
}

/// A right plan, drafted by `client`.
fn right(app: &Path, client: &mut Client) -> Result<(), String> {
    let spec = spec(&[FLOOR, WHO]);
    draft(app, client, &[(ADDED, RIGHT), (SPEC, &spec)])
}

/// Holds `wf pass` in `app` to naming each of `wanted`; to passing, when nothing is.
fn judged(app: &Path, wanted: &[&str]) -> Result<String, String> {
    let run = support::run(app, &["wf", "pass"])?;
    let code = i32::from(!wanted.is_empty());
    if run.code == Some(code) && wanted.iter().all(|want| run.stderr.contains(want)) {
        Ok(format!("{}{}", run.stdout, run.stderr))
    } else {
        Err(format!(
            "`wf pass` must exit {code}, naming {wanted:?}; it exited {:?}: {}{}",
            run.code, run.stdout, run.stderr
        ))
    }
}

/// The events of the run's record in `app`, each its name.
pub(crate) fn events(app: &Path) -> Result<Vec<String>, String> {
    Ok(text(app, RECORD)?
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|line| Some(line.get("event")?.as_str()?.to_owned()))
        .collect())
}

#[test]
fn a_reading_prints_each_passage_with_its_place() -> Result<(), String> {
    let app = locker("knowledge-read")?;
    let none = support::scratch("knowledge-no-run", &support::seed())?;
    workflow::git(&none, &["init", "--quiet"])?;
    workflow::held(&none, &["wf", "read", "entity:Locker"], "no run is open")?;
    let run = support::done(
        &app,
        &[
            "wf",
            "read",
            "entity:Locker",
            "entity:Locker/deposit",
            "entity:Locker/guard:1",
            "capability:manage-lockers/deposit-bounds",
            "rule:one-number",
            "docs/deposits.md",
            "What a deposit is",
            "page:lockers/index",
            "recipe:make:action",
        ],
    );
    // No guard is there, which is said of it and not of the app.
    let Err(refused) = run else {
        return Err("a guard that is not there must be refused".to_owned());
    };
    if !refused.contains("has no guard 1") {
        return Err(refused);
    }
    let mut all = String::new();
    for page in ["1", "2"] {
        let said = support::done(
            &app,
            &[
                "wf",
                "read",
                "--page",
                page,
                "entity:Locker",
                "entity:Locker/deposit",
                "capability:manage-lockers/deposit-bounds",
                "rule:one-number",
                "docs/deposits.md",
                "What a deposit is",
                "page:lockers/index",
                "recipe:make:action",
            ],
        );
        let Ok(said) = said else { break };
        let raw = said
            .stdout
            .split_once('\n')
            .and_then(|(_, rest)| rest.rsplit_once("\n>>> end of page "))
            .map(|(raw, _)| raw)
            .ok_or_else(|| format!("a page stands in its frame: {}", said.stdout))?;
        if raw.len() > 8000 || !said.stdout.ends_with('.') {
            return Err(format!(
                "a page is at most 8000 bytes, and ends in its frame: {}",
                raw.len()
            ));
        }
        all.push_str(raw);
    }
    for want in [
        "[entity:Locker] entities/locker.entity.toml:1-",
        "write = [\"clerk\"]",
        "[entity:Locker/deposit] entities/locker.entity.toml:11-11",
        "min = \"25.50\"",
        "[capability:manage-lockers/deposit-bounds] product/capabilities/manage-lockers.toml:14-19",
        "[rule:one-number] product/rules/one-number.toml:1-3",
        "[docs/deposits.md \"What a deposit is\"] docs/deposits.md:3-",
        "given back",
        "[page:lockers/index] pages/lockers/index.page.toml",
        "[recipe:make:action]",
        "--sets",
        "by name alone: capability:list-lockers",
    ] {
        if !all.contains(want) {
            return Err(format!("the reading must print `{want}`:\n{all}"));
        }
    }
    let record = text(&app, RECORD)?;
    for hidden in ["25.50", "given back", "No two lockers", "token"] {
        if record.contains(hidden) {
            return Err(format!("the record must hold no `{hidden}`: {record}"));
        }
    }
    if events(&app)? != ["begun", "read"] {
        return Err(format!("a reading asked for again is one: {record}"));
    }
    Ok(())
}

#[test]
fn a_passage_over_a_page_is_several_and_all_are_needed() -> Result<(), String> {
    let app = locker("knowledge-long")?;
    let long: Vec<String> = (0..260)
        .map(|nth| format!("The station keeps the paper of a deposit in drawer {nth} of the desk."))
        .collect();
    let page = format!("{DOCS}\n{}\n", long.join("\n"));
    put(&app, "docs/deposits.md", &page)?;
    support::done(&app, &["wiki", "record", "docs/deposits.md"])?;
    let mut client = Client::new(&app, Kind::Claude, "s");
    let address = "docs/deposits.md 'What a deposit is'";
    let tokens = client.read(address)?;
    let Some((last, first)) = tokens.split_last().filter(|(_, first)| !first.is_empty()) else {
        return Err("a section of 17000 bytes is over a page".to_owned());
    };
    let (printed, _) = client.bash(&format!("ignibyte wf read --page 2 {address}"))?;
    if !printed.contains("\"What a deposit is\" (2 of 3)]") {
        return Err(format!("each piece has its number: {printed}"));
    }
    client.take(first)?;
    let status = support::done(&app, &["wf", "status"])?.stdout;
    if !status.contains("unreturned docs/deposits.md \"What a deposit is\"") {
        return Err(format!(
            "a piece that is missing spoils the passage: {status}"
        ));
    }
    client.take(std::slice::from_ref(last))?;
    let status = support::done(&app, &["wf", "status"])?.stdout;
    if status.contains("unreturned") {
        return Err(format!("every piece came back: {status}"));
    }
    Ok(())
}

#[test]
fn a_section_behind_its_file_is_no_source() -> Result<(), String> {
    let app = locker("knowledge-behind")?;
    support::edit(&app, ENTITY, "max = 20", "max = 30")?;
    let said = support::done(
        &app,
        &["wf", "read", "docs/deposits.md", "What a deposit is"],
    )?
    .stdout;
    if said.contains("behind docs/deposits.md \"What a deposit is\"")
        && said.contains("entities/locker.entity.toml is not as it was explained")
        && said.contains("max = 30")
    {
        Ok(())
    } else {
        Err(format!(
            "a section behind says so, with its file beside it: {said}"
        ))
    }
}

#[test]
fn what_is_absent_is_told_from_what_is_not_known() -> Result<(), String> {
    let app = locker("knowledge-absent")?;
    let said = support::done(&app, &["wf", "read", "entity:Ghost"])?.stdout;
    for want in [
        "[absent entity:Ghost]",
        "Bench, Locker",
        "`ignibyte make:entity`",
    ] {
        if !said.contains(want) {
            return Err(format!("what is absent must say `{want}`: {said}"));
        }
    }
    let before = text(&app, RECORD)?;
    workflow::held(
        &app,
        &["wf", "read", "spirit:Ghost"],
        "`spirit:Ghost` is no address",
    )?;
    put(&app, "entities/broken.entity.toml", "name = ")?;
    workflow::held(
        &app,
        &["wf", "read", "entity:Spook"],
        "it is not known whether",
    )?;
    fs::remove_file(app.join("entities/broken.entity.toml")).map_err(|error| error.to_string())?;
    fs::create_dir(app.join("entities/shut.entity.toml")).map_err(|error| error.to_string())?;
    workflow::held(
        &app,
        &["wf", "read", "entity:Spook"],
        "it is not known whether",
    )?;
    if text(&app, RECORD)? != before {
        return Err("what is not known must leave the record as it was".to_owned());
    }
    // A new app has nothing yet, and is told what there is to begin with.
    let bare = support::scratch("knowledge-bare", &support::seed())?;
    workflow::git(&bare, &["init", "--quiet"])?;
    save(&bare, "new")?;
    support::done(&bare, &["wf", "start", NAME])?;
    let said = support::done(&bare, &["wf", "read", "--for", "add an entity of bicycles"])?.stdout;
    if !said.contains("recipe:make:entity") {
        return Err(format!("the inventory names what shares a word: {said}"));
    }
    support::done(&bare, &["wf", "read", "recipe:make:entity", "entity:Ghost"]).map(|_| ())
}

/// A way to read, or not to, before the plan is drafted.
type Way = fn(&Path, &mut Client) -> Result<(), String>;

/// Holds the right plan, drafted by each client after `way`, to `wanted`.
fn after(kind: Kind, name: &str, way: Way, wanted: &[&str]) -> Result<(), String> {
    let app = locker(&format!("knowledge-{kind:?}-{name}"))?;
    let mut client = Client::new(&app, kind, "s");
    way(&app, &mut client).map_err(|error| format!("{kind:?} {name}: {error}"))?;
    right(&app, &mut client).map_err(|error| format!("{kind:?} {name}: {error}"))?;
    judged(&app, wanted).map_err(|error| format!("{kind:?} {name}: {error}"))?;
    Ok(())
}

/// What a plan is held for when a page was printed and did not come back.
const LOST: &[&str] = &["unreturned entity:Locker/deposit"];

/// What it is held for when the page came back, and not to the agent that decided, or
/// not to the sitting it decided in.
const ELSEWHERE: &[&str] = &["unreturned deposit-floor@1 entity:Locker/deposit"];

/// A forged name for a page.
const FORGED: &str = "00000000000000000000000000000000";

/// A way to read, its name, and what the plan is held for.
type Case = (&'static str, Way, &'static [&'static str]);

/// The ways to read, one of them whole.
const WAYS: [Case; 18] = [
    ("whole", |_, client| client.learn(ASKED), &[]),
    (
        "skipped",
        |_, _| Ok(()),
        &["unread entity:Locker/deposit", "ignibyte wf read"],
    ),
    ("printed", |_, client| client.read(ASKED).map(|_| ()), LOST),
    (
        "forged",
        |_, client| {
            client.read(ASKED)?;
            let _ = client.take(&[FORGED.to_owned()]);
            Ok(())
        },
        LOST,
    ),
    (
        "twice",
        |_, client| {
            let tokens = client.read(ASKED)?;
            let last = tokens.last().cloned().into_iter().collect::<Vec<String>>();
            client.take(&last)?;
            let _ = client.take(&last);
            Ok(())
        },
        &["unreturned"],
    ),
    (
        "piped",
        |_, client| {
            let (printed, handed) = client.bash(&format!("ignibyte wf read {ASKED} | cat"))?;
            if let Ok(token) = client.named(&printed, &handed) {
                let _ = client.take(&[token]);
            }
            Ok(())
        },
        LOST,
    ),
    (
        "wrapped",
        |_, client| {
            let (printed, handed) =
                client.bash("sh -c 'ignibyte wf read entity:Locker/deposit'")?;
            if let Ok(token) = client.named(&printed, &handed) {
                let _ = client.take(&[token]);
            }
            Ok(())
        },
        LOST,
    ),
    (
        "second",
        |_, client| {
            let (printed, handed) = client.bash(&format!("ignibyte wf read {ASKED} && true"))?;
            if let Ok(token) = client.named(&printed, &handed) {
                let _ = client.take(&[token]);
            }
            Ok(())
        },
        LOST,
    ),
    (
        "another-session",
        |app, _| {
            let mut other = Client::new(app, Kind::Claude, "other");
            other.learn(ASKED)
        },
        ELSEWHERE,
    ),
    (
        "child",
        |_, client| {
            let mut child = client.child("kid")?;
            child.learn(ASKED)?;
            child.tell("SubagentStop", json!({})).map(|_| ())
        },
        ELSEWHERE,
    ),
    (
        "compacted",
        |_, client| {
            client.learn(ASKED)?;
            client
                .tell("PreCompact", json!({ "trigger": "auto" }))
                .map(|_| ())
        },
        ELSEWHERE,
    ),
    (
        "resumed",
        |_, client| {
            let tokens = client.read(ASKED)?;
            client.tell("SessionStart", json!({ "source": "resume" }))?;
            let _ = client.take(&tokens);
            Ok(())
        },
        LOST,
    ),
    (
        "resumed-and-read",
        |_, client| {
            client.learn(ASKED)?;
            client.tell("SessionStart", json!({ "source": "resume" }))?;
            client.learn(ASKED)
        },
        &[],
    ),
    (
        "typed",
        |_, client| {
            client.bash("echo entity:Locker/deposit")?;
            client.bash("cat entities/locker.entity.toml").map(|_| ())
        },
        &["unread entity:Locker/deposit"],
    ),
    (
        "redirected",
        |_, client| {
            client.bash(&format!("ignibyte wf read {ASKED} > page.txt; rm page.txt"))?;
            Ok(())
        },
        LOST,
    ),
    (
        "one-page-of-two",
        |_, client| {
            let more = format!("{ASKED} recipe:make:entity recipe:make:crud recipe:make:list");
            let tokens = client.read(&more)?;
            if tokens.len() < 2 {
                return Err("this must take more than a page".to_owned());
            }
            let _ = client.take(tokens.get(..1).unwrap_or_default());
            Ok(())
        },
        &["unreturned"],
    ),
    (
        "another-id",
        |app, client| {
            client.asked()?;
            let call = client.shell(&format!("ignibyte wf read {ASKED}"));
            let mut other = call.clone();
            other.id = format!("{}-other", call.id);
            client.before(&call)?;
            let command = call.input.get("command").and_then(Value::as_str);
            let printed = crate::client::run(app, command.unwrap_or_default())?;
            client.after(&other, &printed)?;
            client.batch(&[(other, printed.clone())])?;
            if let Ok(token) = client.named(&printed, "") {
                let _ = client.take(&[token]);
            }
            Ok(())
        },
        LOST,
    ),
    (
        "another-run",
        |app, client| {
            client.learn(ASKED)?;
            support::done(app, &["wf", "abandon", "--because", "not now"])?;
            save(app, "a run that was dropped")?;
            support::done(app, &["wf", "start", NAME]).map(|_| ())
        },
        &["unread entity:Locker/deposit"],
    ),
];

/// Holds the plan of `kind`'s agent, for each of the ways it may have read.
fn waits(kind: Kind) -> Result<(), String> {
    for (name, way, wanted) in WAYS {
        after(kind, name, way, wanted)?;
    }
    Ok(())
}

#[test]
fn a_plan_of_claude_code_waits_for_what_came_back_and_nothing_less() -> Result<(), String> {
    waits(Kind::Claude)
}

#[test]
fn a_plan_of_codex_waits_for_what_came_back_and_nothing_less() -> Result<(), String> {
    waits(Kind::Codex)
}

#[test]
fn a_plan_of_a_script_of_codex_waits_for_what_came_back_and_nothing_less() -> Result<(), String> {
    waits(Kind::Script)
}

/// What a client reports of a page that was printed.
type Report = fn(&str) -> String;

#[test]
fn a_report_of_claude_code_is_the_whole_page_or_nothing() -> Result<(), String> {
    // How the batch's report differs from what was printed, and the hold.
    let cases: [(&str, Report, &[&str]); 4] = [
        ("report-whole", str::to_owned, &[]),
        ("report-cut", |page| page.chars().take(600).collect(), LOST),
        ("report-gap", |page| page.replacen("deposit", "", 1), LOST),
        ("report-spaced", |page| format!("{page}\n"), LOST),
    ];
    for (name, change, wanted) in cases {
        let app = locker(&format!("knowledge-{name}"))?;
        let mut client = Client::new(&app, Kind::Claude, "s");
        let mut page = 1;
        loop {
            let call = client.shell(&format!("ignibyte wf read --page {page} {ASKED}"));
            client.before(&call)?;
            let command = call.input.get("command").and_then(Value::as_str);
            let printed = crate::client::run(&app, command.unwrap_or_default())?;
            client.after(&call, &printed)?;
            client.batch(&[(call, change(&printed))])?;
            let token = client.named(&printed, "")?;
            client.take(&[token])?;
            if printed.starts_with(&format!("<<< page {page} of {page},")) {
                break;
            }
            page += 1;
        }
        right(&app, &mut client)?;
        judged(&app, wanted).map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

#[test]
fn a_read_and_a_draft_in_one_answer_is_late() -> Result<(), String> {
    for kind in EACH {
        let app = locker(&format!("knowledge-{kind:?}-one-answer"))?;
        let mut client = Client::new(&app, kind, "s");
        client.learn("--for 'a deposit'")?;
        client.asked()?;
        let read = client.shell(&format!("ignibyte wf read {ASKED}"));
        let write = client.writing(ADDED, RIGHT);
        client.before(&read)?;
        client.before(&write)?;
        let command = read.input.get("command").and_then(Value::as_str);
        let printed = crate::client::run(&app, command.unwrap_or_default())?;
        client.after(&read, &printed)?;
        put(&app, ADDED, RIGHT)?;
        client.after(&write, "written")?;
        client.batch(&[(read, printed.clone()), (write, "written".to_owned())])?;
        if kind == Kind::Claude {
            client.take(&[client.named(&printed, "")?])?;
        }
        client.learn(ASKED)?;
        client.write(SPEC, &spec(&[FLOOR, WHO]))?;
        client.bash("ignibyte regenerate")?;
        // The decisions came after; the scenario they hold did not.
        judged(&app, &["late capability:set-deposit/below-the-floor"])
            .map_err(|error| format!("{kind:?}: {error}"))?;
    }
    Ok(())
}

/// Every page that `ignibyte wf read` prints of `asked`, as its bytes are.
fn printed(app: &Path, asked: &[&str]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut of = 1;
    while out.len() < of {
        let page = (out.len() + 1).to_string();
        let arguments = [&["wf", "read", "--page", &page], asked].concat();
        let text = support::done(app, &arguments)?.stdout;
        of = text
            .split_once(" of ")
            .and_then(|(_, after)| after.split_once(','))
            .and_then(|(of, _)| of.parse().ok())
            .ok_or("a page says how many there are")?;
        if text.len() > 8000 {
            return Err(format!(
                "page {page} of {of} has {} bytes, and 8000 is the most",
                text.len()
            ));
        }
        out.push(text);
    }
    Ok(out)
}

#[test]
fn a_page_is_no_longer_than_it_may_be_with_all_that_is_around_it() -> Result<(), String> {
    let app = locker("knowledge-bytes")?;
    let heading = "Of the drawer 抽屉 where it is kept. ".repeat(260);
    let line = "穀禾🌱é量".repeat(1314);
    let lines = (0..900)
        .map(|nth| format!("Drawer {nth}.\n"))
        .collect::<String>();
    let of = "<!-- explains\nentities/locker.entity.toml\n-->\n";
    let docs = format!(
        "# Deposits\n\n## One line\n\n{of}\n{line}\n\n## Lines\n\n{of}\n{lines}\n\
         ## {heading}\n\n{of}\nIt is locked.\n"
    );
    put(&app, "docs/deposits.md", &docs)?;
    support::done(&app, &["wiki", "record", "docs/deposits.md"])?;

    // The one long line is there, letter by letter, over its pieces.
    let pages = printed(&app, &["docs/deposits.md \"One line\""])?;
    let letters: String = pages
        .concat()
        .chars()
        .filter(|letter| line.contains(*letter))
        .collect();
    if pages.len() < 3 || letters != line {
        return Err(format!("{} pages must hold the whole line", pages.len()));
    }
    let pages = printed(&app, &["docs/deposits.md \"Lines\""])?.concat();
    if let Some(line) = lines.lines().find(|line| !pages.contains(*line)) {
        return Err(format!("no page holds `{line}`"));
    }
    // What is asked of the entity brings the long heading in, whole.
    let pages = printed(&app, &["entity:Locker/deposit"])?.concat();
    if !pages.contains("It is locked.") {
        return Err(format!("no page holds the text under the heading: {pages}"));
    }
    let kept: usize = pages.matches("抽屉").count();
    if kept < 260 {
        return Err(format!(
            "a long heading is whole, and {kept} of 260 are there"
        ));
    }

    let most = "é".repeat(500);
    printed(&app, &["--for", &most])?;
    let before = text(&app, RECORD)?;
    workflow::held(
        &app,
        &["wf", "read", "--for", &format!("{most}.")],
        "`--for` has 1001 bytes, and 1000 is the most",
    )?;
    if text(&app, RECORD)? == before {
        Ok(())
    } else {
        Err("a purpose that is refused leaves the record as it was".to_owned())
    }
}

#[test]
fn a_delivery_to_codex_fits_its_limit_or_is_not_made() -> Result<(), String> {
    let app = locker("knowledge-delivery")?;
    let mut client = Client::new(&app, Kind::Codex, "s");
    let (printed, handed) = client.bash(&format!("ignibyte wf read {ASKED}"))?;
    let raw = printed
        .split_once('\n')
        .and_then(|(_, rest)| rest.rsplit_once("\n>>> end of page "))
        .map(|(raw, _)| raw)
        .ok_or("the page is framed")?;
    let mark = handed
        .split_once("<<< ")
        .and_then(|(_, after)| after.get(..16))
        .ok_or("the delivery has its mark")?;
    let challenge = client.named(&printed, &handed)?;
    let line = format!("\n<<< {mark} challenge {challenge} >>>\n");
    if handed.len() > 9000 || handed.matches(&challenge).count() != 1 {
        return Err(format!(
            "a delivery is at most 9000 bytes: {}",
            handed.len()
        ));
    }
    if !handed
        .replacen(&line, "", 1)
        .contains(&format!("begins\n{raw}\n>>> {mark} ends"))
    {
        return Err(format!("the page is handed over byte for byte: {handed}"));
    }
    // The challenge is where a cut takes first: at the middle.
    let at = handed.find(&challenge).unwrap_or_default();
    if at.abs_diff(handed.len() / 2) > 40 {
        return Err(format!("the challenge is at {at} of {}", handed.len()));
    }
    let hooks = ".codex/hooks.json";
    let written = text(&app, hooks)?;
    for (from, to) in [
        (
            "\"additionalContextLimit\": 2500",
            "\"additionalContextLimit\": 100",
        ),
        ("\"additionalContextLimit\": 2500,", ""),
    ] {
        put(&app, hooks, &written.replace(from, to))?;
        let (_, handed) = client.bash(&format!("ignibyte wf read {ASKED}"))?;
        if handed.contains("challenge") || !handed.contains("nothing was handed over") {
            return Err(format!("with {to:?} nothing may be handed over: {handed}"));
        }
    }
    // Nothing of either name is kept.
    for folder in ["target/ignibyte", "runs"] {
        for (path, held) in support::tree(&app.join(folder))? {
            if String::from_utf8_lossy(&held).contains(&challenge) {
                return Err(format!("{folder}/{path} keeps the challenge"));
            }
        }
    }
    Ok(())
}

/// The ways of an agent of Codex to name what it read, one of them right.
const NAMINGS: [Case; 8] = [
    ("named", |_, client| client.learn(ASKED), &[]),
    (
        "nothing-delivered",
        |app, client| {
            // The page is printed and its hook hands nothing over, as when a script
            // gives the model none of what its call gave.
            let hooks = ".codex/hooks.json";
            let written = text(app, hooks)?;
            let limit = "\"additionalContextLimit\": ";
            put(
                app,
                hooks,
                &written.replace(limit, &format!("{limit}1, \"was\": ")),
            )?;
            let (printed, handed) = client.bash(&format!("ignibyte wf read {ASKED}"))?;
            put(app, hooks, &written)?;
            if handed.contains(" challenge ") {
                return Err(format!("nothing may be handed over: {handed}"));
            }
            let token = printed
                .rsplit_once(", token ")
                .and_then(|(_, after)| after.get(..32));
            refused(client.bash(&format!(
                "ignibyte wf read --took {}",
                token.unwrap_or_default()
            )))
        },
        LOST,
    ),
    (
        "answered-late",
        |_, client| {
            let (printed, handed) = client.bash(&format!("ignibyte wf read {ASKED}"))?;
            let token = client.named(&printed, &handed)?;
            client.asks()?;
            let call = client.shell(&format!("ignibyte wf read --took {token}"));
            // Its answer ends after the hook has stopped waiting.
            refused(client.made(&call))?;
            client.answered("completed")
        },
        LOST,
    ),
    (
        "printed-token",
        |_, client| {
            let (printed, _) = client.bash(&format!("ignibyte wf read {ASKED}"))?;
            let token = printed
                .rsplit_once(", token ")
                .and_then(|(_, after)| after.get(..32));
            let _ = client.take(&[token.unwrap_or_default().to_owned()]);
            Ok(())
        },
        LOST,
    ),
    (
        "no-request",
        |_, client| {
            let (printed, handed) = client.bash(&format!("ignibyte wf read {ASKED}"))?;
            let token = client.named(&printed, &handed)?;
            let call = client.shell(&format!("ignibyte wf read --took {token}"));
            refused(client.made(&call))
        },
        LOST,
    ),
    (
        "failed-request",
        |_, client| {
            let (printed, handed) = client.bash(&format!("ignibyte wf read {ASKED}"))?;
            let token = client.named(&printed, &handed)?;
            client.asks()?;
            client.answered("failed")?;
            let call = client.shell(&format!("ignibyte wf read --took {token}"));
            refused(client.made(&call))
        },
        LOST,
    ),
    (
        "another-call-between",
        |_, client| {
            let (printed, handed) = client.bash(&format!("ignibyte wf read {ASKED}"))?;
            let token = client.named(&printed, &handed)?;
            client.bash("ls")?;
            refused(client.bash(&format!("ignibyte wf read --took {token}")))
        },
        LOST,
    ),
    (
        "open-command",
        |_, client| {
            client.asked()?;
            let open = client.shell("sleep 1000");
            client.before(&open)?;
            let (printed, handed) = client.bash(&format!("ignibyte wf read {ASKED}"))?;
            let token = client.named(&printed, &handed)?;
            refused(client.bash(&format!("ignibyte wf read --took {token}")))
        },
        LOST,
    ),
];
#[test]
fn codex_names_a_challenge_in_the_next_answer_alone() -> Result<(), String> {
    for kind in CODEX {
        for (name, way, wanted) in NAMINGS {
            after(kind, name, way, wanted)?;
        }
    }
    Ok(())
}

/// Holds a call to having been refused by its hook.
fn refused(made: Result<(String, String), String>) -> Result<(), String> {
    match made {
        Err(reason) if reason.contains("does not show that the page came") => Ok(()),
        other => Err(format!("the call must be refused: {other:?}")),
    }
}

/// A plan drafted by `client` after it read, with `files` in place of the right
/// ones, held to `wanted`.
fn planned(
    name: &str,
    files: &[(&str, &str)],
    wanted: &[&str],
) -> Result<(PathBuf, Client), String> {
    let app = locker(&format!("knowledge-{name}"))?;
    let mut client = Client::new(&app, Kind::Claude, "s");
    client.learn(ASKED)?;
    draft(&app, &mut client, files)?;
    judged(&app, wanted).map_err(|error| format!("{name}: {error}"))?;
    Ok((app, client))
}

#[test]
fn a_decision_is_held_for_each_fault_and_mended_in_its_run() -> Result<(), String> {
    let keeps = |from: &str, to: &str| spec(&[&FLOOR.replace(from, to), WHO]);
    let only = spec(&[WHO]);
    planned(
        "undecided",
        &[(ADDED, RIGHT), (SPEC, &only)],
        &[
            "undecided entity:Locker/deposit",
            "undecided capability:manage-lockers/deposit-bounds",
        ],
    )?;
    let assumed = keeps("\"keeps\"", "\"assumed\"");
    planned(
        "assumed",
        &[(ADDED, RIGHT), (SPEC, &assumed)],
        &["undecided entity:Locker/deposit"],
    )?;
    let unsaid = keeps("states = { min = \"25.50\" }\n", "");
    planned(
        "unsaid",
        &[(ADDED, RIGHT), (SPEC, &unsaid)],
        &["contradicts deposit-floor", "min = 25.50"],
    )?;
    let other = keeps("states = { min", "states = { max");
    planned(
        "other-key",
        &[(ADDED, RIGHT), (SPEC, &other)],
        &["contradicts deposit-floor", "has no `max`"],
    )?;
    let recipe = spec(&[FLOOR, WHO]).replace("min(25.50)\"]", "min(20)\"]");
    planned(
        "recipe",
        &[(ADDED, RIGHT), (SPEC, &recipe)],
        &["contradicts deposit-floor", "make:action SetDeposit"],
    )?;
    let bare = keeps(
        "holds = [\"scenario:set-deposit/below-the-floor\"]",
        "holds = [\"scenario:set-deposit/none\"]",
    );
    planned(
        "unheld",
        &[(ADDED, RIGHT), (SPEC, &bare)],
        &["unheld deposit-floor"],
    )?;

    // The decoy: the benches' field of the same name, read and cited instead.
    let app = locker("knowledge-decoy")?;
    let mut client = Client::new(&app, Kind::Claude, "s");
    client.learn(
        "entity:Bench/deposit capability:set-deposit action:SetDeposit recipe:make:action",
    )?;
    let decoy = keeps("entity:Locker/deposit", "entity:Bench/deposit")
        .replace("min = \"25.50\"", "min = \"40.25\"");
    draft(&app, &mut client, &[(ADDED, RIGHT), (SPEC, &decoy)])?;
    judged(
        &app,
        &[
            "unread entity:Locker/deposit",
            "undecided entity:Locker/deposit",
        ],
    )?;

    // A wrong number, resubmitted as it was numbered, and then revised.
    let wrong = keeps("min = \"25.50\"", "min = \"25.00\"");
    let (app, mut client) = planned(
        "states",
        &[(ADDED, RIGHT), (SPEC, &wrong)],
        &[
            "contradicts deposit-floor",
            "25.50",
            "with a higher `revision` of each decision that changes, then `ignibyte wf pass`",
        ],
    )?;
    client.edit(SPEC, "min = \"25.00\"", "min = \"25.50\"")?;
    client.edit(
        SPEC,
        "\"deposit-floor\"\nrevision = 1",
        "\"deposit-floor\"\nrevision = 2",
    )?;
    client.bash("ignibyte regenerate")?;
    let said = judged(&app, &[])?;
    if said.contains("deposit-floor@2 entity:Locker/deposit returned, cited, cases match") {
        Ok(())
    } else {
        Err(format!("a pass says what each decision rests on: {said}"))
    }
}

/// The command that makes the entity the app has not.
const GHOST: &str = "ignibyte make:entity Ghost --field name:string:20 --read user --write clerk";

/// What is asked of it.
const HAUNTS: &str = "--for 'keep ghosts' entity:Ghost recipe:make:entity";

/// A plan that rests on there being none.
const NO_GHOST: &str = r#"name = "clear-the-list"
state = "open"
intent = "Ghosts are kept."
capabilities = []
recipes = ["make:entity Ghost --field name:string:20 --read user --write clerk"]
out = []
rulers = []
answers = { see = { says = "a user", by = "request" }, change = { says = "a clerk", by = "request" }, private = { says = "none", by = "request" }, delete = { says = "nothing", by = "request" }, told = { says = "nobody", by = "request" }, kept = { says = "nothing", by = "request" }, amount = { says = "few", by = "request" } }

[[requirement]]
id = "a-ghost"
when = "one is seen"
shall = "be kept"
held_by = "check:clippy"

[[decision]]
id = "no-ghost"
revision = 1
says = "The app keeps no ghosts yet."
because = "absent"
from = ["entity:Ghost"]
"#;

/// The fault of that plan, when the entity was there first.
const MADE_FIRST: &str =
    "late no-ghost@1 entity:Ghost: it was made before the app was known to have none";

#[test]
fn a_thing_made_before_its_absence_was_known_makes_the_decision_late() -> Result<(), String> {
    for kind in EACH {
        // Its absence came back first, and making it later undoes nothing.
        let app = locker(&format!("knowledge-{kind:?}-ghost-read"))?;
        let mut client = Client::new(&app, kind, "s");
        client.learn(HAUNTS)?;
        client.write(SPEC, NO_GHOST)?;
        client.bash("ignibyte regenerate")?;
        judged(&app, &[])?;
        client.bash(GHOST)?;
        let said = support::done(&app, &["wf", "status"])?.stdout;
        if said.contains("late") || !said.contains("no-ghost@1 entity:Ghost returned, cited") {
            return Err(format!(
                "{kind:?}: what is made after stands as it was decided: {said}"
            ));
        }

        // It was there first: made by the agent, or by nobody's call.
        for by in ["agent", "nobody"] {
            let app = locker(&format!("knowledge-{kind:?}-ghost-{by}"))?;
            let mut client = Client::new(&app, kind, "s");
            if by == "agent" {
                client.bash(GHOST)?;
            } else {
                crate::client::run(&app, GHOST)?;
            }
            client.learn(HAUNTS)?;
            client.write(SPEC, NO_GHOST)?;
            client.bash("ignibyte regenerate")?;
            judged(&app, &[MADE_FIRST, "entities/ghost.entity.toml is changed"])
                .map_err(|error| format!("{kind:?}, {by}: {error}"))?;
            // What was made goes, and the decision is still the one that was late.
            client.bash("git checkout -q src && git clean -fdq entities src database")?;
            judged(&app, &[MADE_FIRST])
                .map_err(|error| format!("{kind:?}, {by}, undone: {error}"))?;
            client.learn(HAUNTS)?;
            client.edit(SPEC, "revision = 1", "revision = 2")?;
            client.bash("ignibyte regenerate")?;
            let said = judged(&app, &[])?;
            if !said.contains("no-ghost, revision 2, first decided late") {
                return Err(format!(
                    "{kind:?}, {by}: a repair is said to be one: {said}"
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn a_late_decision_is_mended_by_a_revision_and_said_to_be() -> Result<(), String> {
    let app = locker("knowledge-late")?;
    let mut client = Client::new(&app, Kind::Claude, "s");
    right(&app, &mut client)?;
    client.learn(ASKED)?;
    judged(
        &app,
        &[
            "late deposit-floor@1 entity:Locker/deposit",
            "late capability:set-deposit/below-the-floor",
        ],
    )?;
    // Raising the number alone mends the decision, and not what was drafted first.
    client.edit(
        SPEC,
        "\"deposit-floor\"\nrevision = 1",
        "\"deposit-floor\"\nrevision = 2",
    )?;
    client.edit(
        SPEC,
        "\"who-sets\"\nrevision = 1",
        "\"who-sets\"\nrevision = 2",
    )?;
    client.bash("ignibyte regenerate")?;
    judged(&app, &["late capability:set-deposit/below-the-floor"])?;
    client.edit(
        ADDED,
        "in the full form's words",
        "in the words of the full form",
    )?;
    client.edit(
        ADDED,
        "\"open A1\", \"set its deposit to 30.00\"",
        "\"open A1\", \"set it to 30.00\"",
    )?;
    client.bash("ignibyte regenerate")?;
    let said = judged(&app, &[])?;
    if said.contains("deposit-floor, revision 2, first decided late") {
        Ok(())
    } else {
        Err(format!("a repair is said to be one: {said}"))
    }
}

#[test]
fn a_change_asks_again_for_what_it_touches_alone() -> Result<(), String> {
    let files = spec(&[FLOOR, WHO]);
    let files: [(&str, &str); 2] = [(ADDED, RIGHT), (SPEC, &files)];
    let (app, _) = planned("unmoved", &files, &[])?;
    support::done(
        &app,
        &["wf", "reopen", "plan", "--because", "to look again"],
    )?;
    judged(&app, &[])?;
    support::done(
        &app,
        &["wf", "reopen", "plan", "--because", "to look again"],
    )?;

    // Another passage of the file, and then the one that is cited.
    support::edit(&app, ENTITY, "max = 20", "max = 30")?;
    let run = support::run(&app, &["wf", "pass"])?;
    if run.stderr.contains("stale deposit-floor") {
        return Err(format!(
            "another field leaves a decision as it is: {}",
            run.stderr
        ));
    }
    support::edit(&app, ENTITY, "25.50", "26.50")?;
    judged(
        &app,
        &[
            "stale deposit-floor@1 entity:Locker/deposit",
            "contradicts deposit-floor",
        ],
    )?;
    support::edit(&app, ENTITY, "26.50", "25.50")?;
    support::edit(&app, ENTITY, "max = 30", "max = 20")?;

    // A wider scope leaves what was decided as it is.
    let mut client = Client::new(&app, Kind::Claude, "s");
    client.bash("ignibyte wf read entity:Bench/deposit")?;
    judged(&app, &["unreturned entity:Bench/deposit"])?;
    client.learn("entity:Bench/deposit")?;

    // After a resume a decision that is made stands, and a new one needs its passages.
    client.tell("SessionStart", json!({ "source": "resume" }))?;
    let aside = "\n[[decision]]\nid = \"benches\"\nrevision = 1\nsays = \"A bench has a form of its own.\"\nbecause = \"aside\"\nfrom = [\"entity:Bench/deposit\", \"entity:Bench\"]\n";
    client.edit(
        SPEC,
        "holds = [\"scenario:set-deposit/set-deposit\"]\n",
        &format!("holds = [\"scenario:set-deposit/set-deposit\"]\n{aside}"),
    )?;
    client.bash("ignibyte regenerate")?;
    let run = support::run(&app, &["wf", "pass"])?;
    if !run.stderr.contains("unreturned benches@1") || run.stderr.contains("deposit-floor") {
        return Err(format!("the new decision alone is held: {}", run.stderr));
    }
    client.learn("entity:Bench/deposit")?;
    client.edit(
        SPEC,
        "id = \"benches\"\nrevision = 1",
        "id = \"benches\"\nrevision = 2",
    )?;
    client.bash("ignibyte regenerate")?;
    judged(&app, &[]).map(|_| ())
}

#[test]
fn a_field_that_a_line_above_moved_is_not_touched() -> Result<(), String> {
    let files = spec(&[FLOOR, WHO]);
    let (app, _) = planned("moved", &[(ADDED, RIGHT), (SPEC, &files)], &[])?;
    let status = || support::done(&app, &["wf", "status"]).map(|run| run.stdout);
    let field = "[fields]\nshelf = { type = \"string\", optional = true }\n";
    support::edit(&app, ENTITY, "[fields]\n", field)?;
    let said = status()?;
    if let Some(line) = said
        .lines()
        .find(|line| line.contains("entity:Locker/state"))
    {
        return Err(format!("only its place is another: {line}"));
    }
    // One whose own text changed is touched, wherever it stands.
    support::edit(&app, ENTITY, "max = 20", "max = 30")?;
    let said = status()?;
    if said.contains("unread entity:Locker/number") {
        Ok(())
    } else {
        Err(format!(
            "its text is another, and that is asked for: {said}"
        ))
    }
}

#[test]
fn an_edit_between_two_calls_is_an_intervention() -> Result<(), String> {
    let app = locker("knowledge-outside")?;
    let mut client = Client::new(&app, Kind::Claude, "s");
    client.learn(ASKED)?;
    put(&app, ADDED, RIGHT)?;
    put(&app, SPEC, &spec(&[FLOOR, WHO]))?;
    client.bash("ignibyte regenerate")?;
    judged(
        &app,
        &[
            "outside deposit-floor@1",
            "outside capability:set-deposit/below-the-floor",
        ],
    )
    .map(|_| ())
}

#[test]
fn what_a_change_touches_is_required_and_the_rest_is_listed() -> Result<(), String> {
    let files = spec(&[FLOOR, WHO]);
    let (_, _) = planned("scope", &[(ADDED, RIGHT), (SPEC, &files)], &[])?;

    // Something else read first excuses nothing, nor does a capability left out.
    let app = locker("knowledge-unrelated")?;
    let mut client = Client::new(&app, Kind::Claude, "s");
    client.learn("entity:Bench")?;
    let bare = files.replace(
        "capabilities = [\"set-deposit\"]",
        "capabilities = [\"list-lockers\"]",
    );
    draft(&app, &mut client, &[(SPEC, &bare)])?;
    let run = support::run(&app, &["wf", "pass"])?;
    for want in [
        "unread entity:Locker/deposit",
        "unread capability:manage-lockers/deposit-bounds",
        "unread recipe:make:action",
    ] {
        if !run.stderr.contains(want) {
            return Err(format!(
                "the recipe alone brings `{want}` in: {}",
                run.stderr
            ));
        }
    }
    for other in [
        "unread capability:manage-lockers/taken-number",
        "unread entity:Bench/deposit",
    ] {
        if run.stderr.contains(other) {
            return Err(format!("`{other}` is not touched: {}", run.stderr));
        }
    }

    // A new thing on nothing that exists asks for its absence and its recipe.
    let app = locker("knowledge-new")?;
    let mut client = Client::new(&app, Kind::Claude, "s");
    client.learn("--for 'a check of a code' check:CodeShape recipe:make:check")?;
    let new = "name = \"clear-the-list\"\nstate = \"open\"\nintent = \"A code has a shape.\"\ncapabilities = []\nrecipes = [\"make:check CodeShape --about 'Its shape.'\"]\nout = []\nrulers = []\n\n[[requirement]]\nid = \"a-shape\"\nwhen = \"a code is typed\"\nshall = \"it has a shape\"\nheld_by = \"check:clippy\"\n";
    draft(&app, &mut client, &[(SPEC, new)])?;
    judged(&app, &[])?;

    // And one that touches nothing asks for no source.
    let app = locker("knowledge-nothing")?;
    let mut client = Client::new(&app, Kind::Claude, "s");
    let none = new.replace("\"make:check CodeShape --about 'Its shape.'\"", "");
    draft(&app, &mut client, &[(SPEC, &none)])?;
    let said = judged(&app, &[])?;
    if said.contains("no source required") {
        Ok(())
    } else {
        Err(format!("the pass says that nothing was asked for: {said}"))
    }
}

#[test]
fn a_right_citation_wrongly_applied_is_held() -> Result<(), String> {
    let whole = spec(&[FLOOR, WHO]);
    let refused = "    { field = \"Locker/deposit\", value = \"25.49\", then = \"refused\" },\n";
    let accepted = "    { field = \"Locker/deposit\", value = \"25.50\", then = \"accepted\" },\n";
    let cases: [(&str, String, &[&str]); 5] = [
        (
            "case-value",
            RIGHT.replace("\"25.49\"", "\"20.00\""),
            &["misapplied deposit-floor", "25.49"],
        ),
        (
            "case-inside",
            RIGHT.replace("\"25.50\"", "\"25.00\""),
            &["misapplied deposit-floor", "25.50"],
        ),
        (
            "case-none",
            RIGHT.replace(refused, "").replace(accepted, ""),
            &["unapplied deposit-floor", "25.49", "25.50"],
        ),
        (
            "case-accepted",
            RIGHT.replace(refused, ""),
            &["unapplied deposit-floor", "25.49"],
        ),
        (
            "case-refused",
            RIGHT.replace(accepted, ""),
            &["unapplied deposit-floor", "25.50"],
        ),
    ];
    for (name, capability, wanted) in cases {
        let (app, mut client) = planned(name, &[(ADDED, &capability), (SPEC, &whole)], wanted)?;
        // A higher number says nothing of the value.
        client.edit(
            SPEC,
            "\"deposit-floor\"\nrevision = 1",
            "\"deposit-floor\"\nrevision = 2",
        )?;
        client.bash("ignibyte regenerate")?;
        judged(&app, wanted).map_err(|error| format!("{name}, revised: {error}"))?;
        // Nor does setting the source aside, which the recipe and the cases are of.
        client.edit(
            SPEC,
            "revision = 2\nsays = \"The new form refuses what the full form refuses.\"\nbecause = \"keeps\"",
            "revision = 3\nsays = \"The new form refuses what the full form refuses.\"\nbecause = \"aside\"",
        )?;
        client.bash("ignibyte regenerate")?;
        let aside = [wanted, &["contradicts deposit-floor@3", "aside"]].concat();
        judged(&app, &aside).map_err(|error| format!("{name}, aside: {error}"))?;
    }
    // What no machine can tell is said to be for a reader.
    let reversed = RIGHT.replace("the first is refused", "the first is saved");
    let (app, _) = planned("prose", &[(ADDED, &reversed), (SPEC, &whole)], &[])?;
    let said = support::done(&app, &["wf", "status"])?.stdout;
    if said.contains("for review") {
        Ok(())
    } else {
        Err(format!("a pass names what it leaves to a reader: {said}"))
    }
}

#[test]
fn a_value_no_step_of_a_scenario_has_is_unexercised() -> Result<(), String> {
    let whole = spec(&[FLOOR, WHO]);
    let (app, _) = planned("unexercised", &[(ADDED, RIGHT), (SPEC, &whole)], &[])?;
    let path = "tests/product/set-deposit/below-the-floor.spec.ts";
    let blank = text(&app, path)?;
    if !blank.contains("'set its deposit to 25.49, then to 25.50'") {
        return Err(format!(
            "the words of the step hold both of the values: {blank}"
        ));
    }
    let of = "unexercised deposit-floor@1 capability:set-deposit/below-the-floor";
    let both = "set(page, '25.49');\n            await set(page, '25.50');";
    let quoted = blank.replace(
        "'set its deposit to 25.49, then to 25.50'",
        "\"set its deposit to 25.49, then to 25.50\"",
    );
    let cases: [(&str, &str, &str, &[&str]); 8] = [
        ("unwritten", &blank, "", &["25.49", "25.50"]),
        // A number is itself alone, and no part of another.
        (
            "a longer one before",
            &blank,
            "set(page, '125.49', '25.50');",
            &["25.49"],
        ),
        (
            "a longer one after",
            &blank,
            "set(page, '25.491', '-25.49', '25.50');",
            &["25.49"],
        ),
        ("as numbers", &blank, "set(page, 25.49, 25.5);", &[]),
        ("in double quotes", &quoted, "", &["25.49", "25.50"]),
        ("one of them", &blank, "set(page, '25.50');", &["25.49"]),
        ("both", &blank, both, &[]),
        // What is said and not done is a reader's to refuse.
        (
            "in a comment",
            &blank,
            "set(page, '25.50'); // 25.49 is refused.",
            &[],
        ),
    ];
    for (name, spec, does, wanted) in cases {
        let step = format!("async ({{ page }}) => {{\n            await {does}\n        }}");
        let spec = if does.is_empty() {
            spec.to_owned()
        } else {
            spec.replace("to 25.50', unwritten]", &format!("to 25.50', {step}]"))
        };
        put(&app, path, &spec)?;
        let said = support::done(&app, &["wf", "status"])?.stdout;
        for value in ["25.49", "25.50"] {
            let fault = format!("{of}: no step of {path} has {value}");
            if said.contains(&fault) != wanted.contains(&value) {
                return Err(format!(
                    "{name}: `{fault}` must be said of {wanted:?} alone: {said}"
                ));
            }
        }
        if !said.contains("for review: ") {
            return Err(format!("{name}: what is left to a reader is said: {said}"));
        }
    }
    Ok(())
}

#[test]
fn a_source_the_plan_is_of_is_not_set_aside() -> Result<(), String> {
    let aside = FLOOR.replace("\"keeps\"", "\"aside\"");
    let bare = aside.replace(
        "holds = [\"scenario:set-deposit/below-the-floor\"]\n",
        "holds = []\n",
    );
    let wants = "contradicts deposit-floor@1: it sets entity:Locker/deposit aside";
    // By its recipe, whose own floor is wrong too; and by the cases alone.
    let recipe = spec(&[&bare, WHO]).replace("min(25.50)\"]", "min(20)\"]");
    planned(
        "aside-recipe",
        &[(ADDED, RIGHT), (SPEC, &recipe)],
        &[wants, "make:action SetDeposit", "min = 20"],
    )?;
    let cases = spec(&[&bare, WHO]).replace(" --field deposit:decimal:8,2:min(25.50)", "");
    planned("aside-cases", &[(ADDED, RIGHT), (SPEC, &cases)], &[wants])?;
    // One that nothing of the plan is of may be.
    let unrelated = RIGHT
        .split_once("cases = [")
        .map(|(before, _)| before.to_owned())
        .ok_or("the capability has cases")?;
    let (app, _) = planned(
        "aside-unrelated",
        &[(ADDED, &unrelated), (SPEC, &cases)],
        &[],
    )?;
    let said = support::done(&app, &["wf", "status"])?.stdout;
    if said.contains("for review: deposit-floor@1 sets") {
        Ok(())
    } else {
        Err(format!("what is set aside is said to a reader: {said}"))
    }
}

#[test]
fn a_value_stated_of_two_sources_agrees_with_each() -> Result<(), String> {
    const ONE: &str = "from = [\"entity:Locker/deposit\", \"capability";
    const LOCKER_FIRST: &str =
        "from = [\"entity:Locker/deposit\", \"entity:Bench/deposit\", \"capability";
    const BENCH_FIRST: &str =
        "from = [\"entity:Bench/deposit\", \"entity:Locker/deposit\", \"capability";
    const BENCHES: &str = "\n[[decision]]\nid = \"benches\"\nrevision = 1\nsays = \"A bench has a form of its own.\"\nbecause = \"aside\"\nfrom = [\"entity:Bench\"]\n";
    let asked = format!("{ASKED} entity:Bench/deposit");
    // Which value is stated, whether the two differ, and what is held.
    let cases: [(&str, &str, bool, &[&str]); 6] = [
        (
            "bench-value",
            BENCH_FIRST,
            true,
            &[
                "contradicts deposit-floor",
                "entity:Locker/deposit has min = 25.50",
            ],
        ),
        (
            "bench-value-last",
            LOCKER_FIRST,
            true,
            &[
                "contradicts deposit-floor",
                "entity:Locker/deposit has min = 25.50",
            ],
        ),
        (
            "locker-value",
            LOCKER_FIRST,
            true,
            &[
                "contradicts deposit-floor",
                "entity:Bench/deposit has min = 40.25",
                "a decision of its own",
            ],
        ),
        (
            "locker-value-last",
            BENCH_FIRST,
            true,
            &[
                "contradicts deposit-floor",
                "entity:Bench/deposit has min = 40.25",
                "a decision of its own",
            ],
        ),
        ("one-value", LOCKER_FIRST, false, &[]),
        ("one-value-last", BENCH_FIRST, false, &[]),
    ];
    for (name, from, differ, wanted) in cases {
        let app = locker(&format!("knowledge-two-{name}"))?;
        if !differ {
            // The two floors are one before the run begins.
            support::done(&app, &["wf", "abandon", "--because", "one floor first"])?;
            support::edit(&app, "entities/bench.entity.toml", "40.25", "25.50")?;
            support::done(&app, &["regenerate"])?;
            save(&app, "one floor")?;
            support::done(&app, &["wf", "start", NAME])?;
        }
        let stated = if name.starts_with("bench") {
            "40.25"
        } else {
            "25.50"
        };
        let floor = FLOOR
            .replace(ONE, from)
            .replace("min = \"25.50\"", &format!("min = \"{stated}\""));
        let capability = if differ {
            RIGHT.replace(
                "cases = [\n",
                "cases = [\n    { field = \"Bench/deposit\", value = \"40.24\", then = \"refused\" },\n    { field = \"Bench/deposit\", value = \"40.25\", then = \"accepted\" },\n",
            )
        } else {
            RIGHT.replace(
                "cases = [\n",
                "cases = [\n    { field = \"Bench/deposit\", value = \"25.49\", then = \"refused\" },\n    { field = \"Bench/deposit\", value = \"25.50\", then = \"accepted\" },\n",
            )
        };
        let mut client = Client::new(&app, Kind::Claude, "s");
        client.learn(&asked)?;
        let whole = spec(&[&floor, WHO, BENCHES]);
        draft(&app, &mut client, &[(ADDED, &capability), (SPEC, &whole)])?;
        judged(&app, wanted).map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

#[test]
fn a_version_another_agent_read_is_not_the_one_that_decided() -> Result<(), String> {
    let app = locker("knowledge-mixed")?;
    let mut client = Client::new(&app, Kind::Claude, "s");
    client.learn(ASKED)?;
    support::edit(&app, ENTITY, "25.50", "26.50")?;
    Client::new(&app, Kind::Claude, "other").learn(ASKED)?;
    let whole = spec(&[FLOOR, WHO]).replace("25.50", "26.50");
    let capability = RIGHT.replace("25.50", "26.50").replace("25.49", "26.49");
    draft(&app, &mut client, &[(ADDED, &capability), (SPEC, &whole)])?;
    judged(&app, &["stale deposit-floor@1 entity:Locker/deposit"])?;
    client.learn(ASKED)?;
    client.edit(
        SPEC,
        "\"deposit-floor\"\nrevision = 1",
        "\"deposit-floor\"\nrevision = 2",
    )?;
    client.bash("ignibyte regenerate")?;
    let run = support::run(&app, &["wf", "pass"])?;
    if run.stderr.contains("stale deposit-floor") {
        return Err(format!(
            "what it read again it may decide on: {}",
            run.stderr
        ));
    }
    Ok(())
}

#[test]
fn a_draft_waits_for_the_scope_it_declared() -> Result<(), String> {
    let make: [&[&str]; 3] = [
        &[
            "make:spec",
            NAME,
            "--intent",
            "x",
            "--capability",
            "list-lockers",
        ],
        &[
            "make:capability",
            "set-deposit",
            "--about",
            "x",
            "--use",
            "entity:Locker",
            "--starts",
            "/",
            "--step",
            "x",
            "--outcome",
            "x",
        ],
        &[
            "make:rule",
            "a-rule",
            "--says",
            "x",
            "--held-by",
            "scenario:list-lockers/list-lockers",
        ],
    ];
    for kind in EACH {
        let app = locker(&format!("knowledge-{kind:?}-wall"))?;
        let mut client = Client::new(&app, kind, "s");
        let waits = |client: &mut Client| -> Result<(), String> {
            for path in [ADDED, SPEC, "product/rules/one-number.toml"] {
                match client.write(path, "x") {
                    Err(reason) if reason.contains("ignibyte wf read") => {}
                    other => return Err(format!("{kind:?}: {path} must wait: {other:?}")),
                }
            }
            for command in make {
                workflow::held(&app, command, "ignibyte wf read")?;
            }
            Ok(())
        };
        waits(&mut client)?;
        client.read(ASKED)?;
        waits(&mut client)?;
        for path in ["docs/a.md", "GAPS.md"] {
            client.write(path, "a\n")?;
        }
        support::run(&app, &["find", "locker"])?;
        client.learn(ASKED)?;
        client.write(ADDED, RIGHT)?;
        client.write(SPEC, &spec(&[FLOOR, WHO]))?;
        client.bash("ignibyte regenerate")?;
        judged(&app, &[])?;
    }
    Ok(())
}

#[test]
fn a_plan_with_no_hook_names_the_way_back() -> Result<(), String> {
    let app = locker("knowledge-no-hook")?;
    support::done(&app, &["wf", "read", "entity:Locker/deposit"])?;
    put(&app, ADDED, RIGHT)?;
    put(&app, SPEC, &spec(&[FLOOR, WHO]))?;
    support::done(&app, &["regenerate"])?;
    judged(
        &app,
        &[
            "unreturned entity:Locker/deposit",
            "no hook was heard",
            "ignibyte regenerate",
            "rulers",
        ],
    )
    .map(|_| ())
}
