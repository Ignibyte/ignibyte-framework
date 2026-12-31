//! A run of the fictional engine `reed`, made up and written as a real one is.

use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_parity::plain;
use ignibyte_parity::plain::Kept;
use ignibyte_parity::results;
use ignibyte_parity::results::Assertion;
use ignibyte_parity::results::Begun;
use ignibyte_parity::results::Bytes;
use ignibyte_parity::results::Closed;
use ignibyte_parity::results::Control;
use ignibyte_parity::results::Done;
use ignibyte_parity::results::Edge;
use ignibyte_parity::results::Effects;
use ignibyte_parity::results::End;
use ignibyte_parity::results::Expected;
use ignibyte_parity::results::Fault;
use ignibyte_parity::results::File;
use ignibyte_parity::results::Line;
use ignibyte_parity::results::Mail;
use ignibyte_parity::results::Named;
use ignibyte_parity::results::Ran;
use ignibyte_parity::results::Reported;
use ignibyte_parity::results::Round;
use ignibyte_parity::results::Rows;
use ignibyte_parity::results::Run;
use ignibyte_parity::results::Scope;
use ignibyte_parity::results::Seen;
use ignibyte_parity::results::Step;
use ignibyte_parity::results::Verdict;
use jiff::Timestamp;

use crate::support;

/// The cases, in their order.
pub(crate) const CASES: [&str; 4] = [
    "send/a-parcel.spec.ts",
    "send/no-address.spec.ts",
    "send/a-late-one.spec.ts",
    "send/the-last.spec.ts",
];

/// The day of the run, up to its hours.
const DAY: &str = "2026-10-24T";

/// The one round.
const ROUND: &str = "shared";

/// A run, before it is written.
#[derive(Debug, Clone)]
pub(crate) struct Made {
    /// What it stands on.
    pub(crate) run: Run,
    /// The text of the state it began with.
    pub(crate) start: String,
    /// The files of each case, which are the same for all.
    pub(crate) helpers: BTreeMap<String, String>,
    /// The cases that ended.
    pub(crate) seen: Vec<Seen>,
    /// The step the next one was cut short in.
    pub(crate) cut: Option<String>,
    /// What went wrong of its harness.
    pub(crate) fault: Option<String>,
}

/// A text as it is kept.
pub(crate) fn text(text: &str) -> Kept {
    Kept::Text(text.to_owned())
}

/// The moment at `clock` of the day.
pub(crate) fn at(clock: &str) -> Result<Timestamp, String> {
    let text = format!("{DAY}{clock}Z");
    text.parse().map_err(|error| format!("{text}: {error}"))
}

/// What the case `name` is made of: its file's own text.
pub(crate) fn source(name: &str) -> String {
    format!("the spec {name}\n")
}

/// Texts by names.
pub(crate) fn words(all: &[(&str, &str)]) -> BTreeMap<String, String> {
    all.iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

/// The case `name`, the `nth` of the run, which passed and did a little of everything.
pub(crate) fn seen(name: &str, nth: u32) -> Result<Seen, String> {
    let id = nth.to_string();
    let when = format!("{DAY}12:0{nth}:30.5Z");
    let steps = ["a sender is there", "send it", "it is on its way"];
    let row = |status: &str| {
        let columns = [("id", id.as_str()), ("status", status), ("made_at", &when)];
        let columns = columns.map(|(name, value)| (name.to_owned(), Some(text(value))));
        BTreeMap::from(columns)
    };
    let rows = Rows {
        added: BTreeMap::from([(id.clone(), row("sent"))]),
        removed: BTreeMap::new(),
        changed: BTreeMap::from([(
            "9".to_owned(),
            BTreeMap::from([("left".to_owned(), [Some(text("4")), Some(text("3"))])]),
        )]),
    };
    let columns = [
        ("id", text(&id)),
        ("payload.job", text("send_label")),
        (
            "payload.data",
            Kept::Digest(plain::Digest {
                words: plain::declared(b"a parcel"),
                marks: Vec::new(),
                signatures: 0,
            }),
        ),
    ];
    let job = columns.map(|(name, value)| (name.to_owned(), Some(value)));
    let jobs = Rows {
        added: BTreeMap::from([(id.clone(), BTreeMap::from(job))]),
        ..Rows::default()
    };
    let bytes = Bytes {
        size: 5,
        digest: plain::declared(b"photo"),
    };
    let mail = |to: &str| Mail {
        to: text(to),
        cc: text(""),
        bcc: text(""),
        subject: text("On its way"),
        attachments: 0,
        text: Kept::Digest(plain::Digest {
            words: plain::declared(b"it left at"),
            marks: vec![when.clone(), format!("<name {nth}>")],
            signatures: 1,
        }),
    };
    Ok(Seen {
        case: name.to_owned(),
        within: [at(&format!("12:0{nth}:00"))?, at(&format!("12:0{nth}:59"))?],
        verdict: Verdict::Pass,
        status: "passed".to_owned(),
        ms: 40,
        expected: Expected {
            starts: steps[0].to_owned(),
            steps: vec![steps[1].to_owned()],
            outcome: steps[2].to_owned(),
        },
        steps: steps
            .map(|name| Done {
                name: name.to_owned(),
                held: true,
                ms: 10,
            })
            .to_vec(),
        assertions: vec![Assertion {
            step: Some(steps[2].to_owned()),
            said: "Expect \"toBeVisible\"".to_owned(),
            held: true,
        }],
        errors: Vec::new(),
        notes: Vec::new(),
        commands: vec![Ran {
            words: vec![text("parcels:send"), text(&format!("<name {nth}>"))],
            input: 0,
            exit: Some(0),
            ms: 8,
            said: vec![text("sent 1")],
            logged: Vec::new(),
            mails: vec![mail("ann@example.test"), mail("bob@example.test")],
        }],
        effects: Effects {
            tables: BTreeMap::from([("jobs".to_owned(), jobs), ("parcels".to_owned(), rows)]),
            counts: BTreeMap::from([("sessions".to_owned(), [0, 1])]),
            sequences: BTreeMap::from([("parcels_id_seq".to_owned(), [None, Some(1)])]),
            files: BTreeMap::from([(format!("local:labels/{id}.png"), [None, Some(bytes)])]),
        },
        artifacts: Vec::new(),
        unread: Vec::new(),
    })
}

impl Made {
    /// A whole run in which each case passed.
    pub(crate) fn new() -> Result<Self, String> {
        let mut all = Vec::new();
        for (nth, name) in (1..).zip(CASES) {
            all.push(seen(name, nth)?);
        }
        let run = Run {
            format: results::FORMAT.to_owned(),
            engine: "reed".to_owned(),
            scope: Scope::Application,
            manifest: plain::declared(b"a manifest"),
            revision: format!("git:{}", "a1".repeat(20)),
            attempt: 1,
            after: None,
            at: at("09:00:00")?,
            control: None,
            conditions: words(&[
                ("browser", "one browser"),
                ("clock of a command", "runs from noon, UTC"),
                ("clock of node", "runs from noon, UTC"),
                ("clock of the app", "runs from noon, UTC"),
                ("clock of the browser", "the host's"),
                ("clock of the database", "the host's"),
                ("database", "one image"),
                ("drivers", "mail log"),
                ("fixture", "a yard"),
                ("fixture inputs", "one digest"),
                ("limits", "one worker, no retry"),
                ("locale of the database", "C"),
                ("node", "v26"),
                ("runner", "one runner"),
            ]),
            own: words(&[
                ("compiler", "one compiler"),
                ("environment", "PATH"),
                ("host", "one host"),
                ("program", "one build"),
                ("tool", "one tool"),
            ]),
            settles: BTreeMap::new(),
            records: [
                "steps",
                "assertions",
                "commands",
                "mails",
                "rows",
                "sequences",
                "files",
            ]
            .map(str::to_owned)
            .to_vec(),
            aside: words(&[
                ("sessions", "tokens; how many rows is held"),
                ("times", "how long anything took"),
            ]),
            order: vec![Round {
                name: ROUND.to_owned(),
                cases: CASES.map(str::to_owned).to_vec(),
            }],
        };
        Ok(Self {
            run,
            start: "{\"parcels\": []}\n".to_owned(),
            helpers: words(&[("reed.config.ts", "the config\n")]),
            seen: all,
            cut: None,
            fault: None,
        })
    }

    /// The control that goes with [`Made::new`]: its first case passes, its second fails by
    /// what is planted, its third is cut short, and its last is never reached.
    pub(crate) fn control() -> Result<Self, String> {
        let mut made = Self::new()?;
        let [sound, planted, stopped, _] = CASES;
        made.run.control = Some(Control {
            sound: sound.to_owned(),
            planted: planted.to_owned(),
            was: "toHaveText('sent')".to_owned(),
            is: "toHaveText('lost')".to_owned(),
            told: "lost".to_owned(),
            stopped: stopped.to_owned(),
        });
        made.seen.truncate(2);
        fail(made.case(1)?, "Expected: \"lost\"");
        made.cut = Some("send it".to_owned());
        Ok(made)
    }

    /// The case that ended at the place `nth`, from 0.
    pub(crate) fn case(&mut self, nth: usize) -> Result<&mut Seen, String> {
        let seen = self.seen.get_mut(nth);
        seen.ok_or_else(|| format!("no case is at {nth}"))
    }

    /// Writes it to the new folder `name` in `root`, and gives the folder.
    pub(crate) fn put(&self, root: &Path, name: &str) -> Result<PathBuf, String> {
        let folder = root.join(name);
        support::made(&folder)?;
        let file = |path: &str, text: &str| {
            support::put(&folder.join(path), text)?;
            Ok::<File, String>(File {
                path: path.to_owned(),
                digest: plain::declared(text.as_bytes()),
            })
        };
        let edge = |path: &str| {
            Ok::<Edge, String>(Edge {
                round: ROUND.to_owned(),
                file: file(path, &self.start)?,
            })
        };
        let mut lines = vec![
            Line::Run(Box::new(self.run.clone())),
            Line::Round(edge("rounds/shared-before.json")?),
        ];
        let begun = |case: &str| {
            let digest = |text: &str| plain::declared(text.as_bytes());
            let helpers = self.helpers.iter();
            let mut files: BTreeMap<String, String> = helpers
                .map(|(name, text)| (name.clone(), digest(text)))
                .collect();
            files.insert(case.to_owned(), digest(&source(case)));
            Line::Begun(Begun {
                case: case.to_owned(),
                files,
            })
        };
        let step = |case: &str, name: &str| {
            Line::Step(Step {
                case: case.to_owned(),
                name: name.to_owned(),
            })
        };
        for one in &self.seen {
            lines.push(begun(&one.case));
            lines.extend(one.steps.iter().map(|done| step(&one.case, &done.name)));
            let json = serde_json::to_string_pretty(one).map_err(|error| error.to_string())?;
            let name = one.case.trim_end_matches(".spec.ts");
            lines.push(Line::Case(Named {
                case: one.case.clone(),
                file: file(&format!("cases/{name}.json"), &json)?,
            }));
        }
        if let Some(fault) = &self.fault {
            lines.push(Line::Fault(Fault {
                said: fault.clone(),
            }));
        }
        if let (Some(name), Some(case)) = (&self.cut, CASES.get(self.seen.len())) {
            lines.extend([begun(case), step(case, name)]);
        } else if self.fault.is_none() {
            let mut reported = Vec::new();
            for one in &self.seen {
                reported.push(Reported {
                    case: one.case.clone(),
                    status: one.status.clone(),
                    retry: 0,
                    began: one.within[0],
                    ms: one.ms,
                });
            }
            let json = serde_json::to_string(&reported).map_err(|error| error.to_string())?;
            let edge = edge("rounds/shared-after.json")?;
            lines.push(Line::Closed(Closed {
                round: edge.round,
                file: edge.file,
                runner: file("rounds/shared-runner.json", &json)?,
            }));
            lines.push(Line::End(End {
                at: at("09:30:00")?,
                cases: self.seen.len(),
            }));
        }
        let mut text = String::new();
        for line in &lines {
            text.push_str(&serde_json::to_string(line).map_err(|error| error.to_string())?);
            text.push('\n');
        }
        support::put(&folder.join(results::RUN), &text)?;
        Ok(folder)
    }
}

/// Makes `seen` a case that failed at its end, by `error`.
pub(crate) fn fail(seen: &mut Seen, error: &str) {
    seen.verdict = Verdict::Fail;
    "failed".clone_into(&mut seen.status);
    seen.errors = vec![error.to_owned()];
    if let Some(one) = seen.steps.last_mut() {
        one.held = false;
    }
    for one in &mut seen.assertions {
        one.held = false;
    }
}
