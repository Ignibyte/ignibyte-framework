//! The command line: one command for each recipe in the catalog, and
//! `regenerate`, `surface`, `trace`, `check` and `wf`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Arg, ArgAction, ArgMatches, Command};
use rustal_wf::How;

use crate::action;
use crate::app;
use crate::audit;
use crate::block;
use crate::calculator;
use crate::catalog::{self, Form, Recipe};
use crate::check;
use crate::crud;
use crate::dashboard::Panel;
use crate::engine::Mode;
use crate::entity::{self, Drops, Shared, Spec};
use crate::error::Error;
use crate::explain;
use crate::export;
use crate::feed;
use crate::find;
use crate::form;
use crate::guide;
use crate::handwritten;
use crate::helpers;
use crate::knowledge;
use crate::library;
use crate::likeness;
use crate::list::{self, List};
use crate::look;
use crate::look::Whose;
use crate::members;
use crate::module;
use crate::page;
use crate::part;
use crate::product;
use crate::remove;
use crate::role;
use crate::role::Access;
use crate::row::Show;
use crate::scenarios;
use crate::scenarios::clock;
use crate::seed;
use crate::shell;
use crate::specs;
use crate::surface;
use crate::trace;
use crate::vibe;
use crate::wiki;
use crate::workflow;

/// Runs `ignibyte` with `arguments`, the program's name first. It prints
/// what the command wrote, or `ignibyte: <reason>`, and returns the exit
/// code: 0 when done, 1 when the command refused or failed, and 2 for a
/// command line that is not one, or a call `wf guard` refuses.
pub fn run(arguments: impl IntoIterator<Item = OsString>) -> ExitCode {
    let command = match command() {
        Ok(command) => command,
        Err(error) => return failed(&error),
    };
    let matches = match command.try_get_matches_from(arguments) {
        Ok(matches) => matches,
        Err(error) => {
            // Help and the version go to stdout and exit 0; a usage error
            // goes to stderr and exits 2. Printing can only fail on a
            // closed stream, which leaves nothing to report to.
            let _ = error.print();
            return ExitCode::from(if error.use_stderr() { 2 } else { 0 });
        }
    };
    match dispatch(&matches) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => failed(&error),
    }
}

/// Prints why the command stopped, and answers exit code 1, or the 2 by which
/// a client's hook refuses a call.
fn failed(error: &Error) -> ExitCode {
    eprintln!("ignibyte: {error}");
    match error {
        Error::Blocked(_) => ExitCode::from(2),
        _ => ExitCode::FAILURE,
    }
}

/// The whole command line.
fn command() -> Result<Command, Error> {
    let mut command = Command::new("ignibyte")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Builds a Laravel Rust app by recipes")
        .subcommand_required(true)
        .arg(
            Arg::new("root")
                .long("root")
                .global(true)
                .value_name("DIR")
                .help("The app; the current directory if left out"),
        );
    for recipe in catalog::recipes()? {
        command = command.subcommand(make_command(&recipe));
    }
    Ok(command
        .subcommand(Command::new("check").about(
            "Run the app's gate: what is generated, the detectors, the surface, the product model, the app's own format, lints and types, the scenarios, and the audit of its pages",
        ))
        .subcommand(vibe_command())
        .subcommand(surface_command())
        .subcommand(Command::new("trace").about(
            "Hold the product model in `product/` to the app's surface, both ways",
        ))
        .subcommand(
            Command::new("scenarios")
                .about(
                    "Build the app and run its product's scenarios, on the database `SCENARIO_DATABASE_URL` names, which it empties",
                )
                .arg(
                    Arg::new("name")
                        .value_name("CAPABILITY[/SCENARIO]")
                        .action(ArgAction::Append)
                        .help("Run these alone: every scenario of a capability, or one by its id; with none, all of them"),
                )
                .arg(
                    Arg::new("repeat")
                        .long("repeat")
                        .value_name("N")
                        .help("Run each scenario N times, 1 to 100, to find one that passes only sometimes"),
                ),
        )
        .subcommand(
            Command::new("remove:page")
                .about("Remove a page of the app's own: its spec and handler, then what was generated for it")
                .arg(
                    Arg::new("name")
                        .required(true)
                        .value_name("NAME")
                        .help("The page's name, as `make:page` was given it"),
                ),
        )
        .subcommand(Command::new("handwritten").about(
            "Say what was written into each of the app's seams beyond what its recipe writes, as Markdown",
        ))
        .subcommand(Command::new("audit").about(
            "Open each page of the app's surface in a browser as a guest, as a user with no role and as a user of each role: a page that is for them, light and dark, is held to WCAG 2.1 A and AA and to its layout's regions, and one that is not is refused with 403 or leads where the app says. It runs on the database `SCENARIO_DATABASE_URL` names, which it empties for each",
        ))
        .subcommand(look_command())
        .subcommand(workflow_command())
        .subcommand(wiki_command())
        .subcommand(find_command())
        .subcommand(regenerate_command()))
}

/// `ignibyte look`.
fn look_command() -> Command {
    Command::new("look")
        .about("Whose the app's look is, which `look.toml` says")
        .subcommand_required(true)
        .subcommand(
            Command::new("own")
                .about(
                    "Make the look the app's own: its components, layout and stylesheet \
                     are yours to change, and no command writes over them again",
                )
                .args(dry_run()),
        )
}

/// The subcommand `recipe` documents, with its arguments.
fn make_command(recipe: &Recipe) -> Command {
    let mut make = Command::new(subcommand(recipe)).about(recipe.about.clone());
    for argument in &recipe.arguments {
        let arg = Arg::new(argument.id.clone()).help(argument.help.clone());
        let arg = match argument.form {
            Form::Positional => arg.required(true),
            Form::Option => arg.long(argument.id.clone()).allow_negative_numbers(true),
            Form::Many => arg.long(argument.id.clone()).action(ArgAction::Append),
            Form::Flag => arg.long(argument.id.clone()).action(ArgAction::SetTrue),
        };
        make = make.arg(match &argument.value_name {
            Some(name) => arg.value_name(name.clone()),
            None => arg,
        });
    }
    // An app has no tree to plan against before the starter is there.
    if recipe.starter.is_none() {
        make = make.args(dry_run());
    }
    make
}

/// The two arguments of a dry run.
fn dry_run() -> [Arg; 2] {
    [
        Arg::new("dry-run")
            .long("dry-run")
            .action(ArgAction::SetTrue)
            .help("Print what would be written, and write nothing"),
        Arg::new("json")
            .long("json")
            .action(ArgAction::SetTrue)
            .requires("dry-run")
            .help("Print the dry run as an `ignibyte.writes/1` document"),
    ]
}

/// `ignibyte surface`.
fn surface_command() -> Command {
    Command::new("surface")
        .about(
            "Write the app's surface, `surface.jsonl`, and its wiki, `docs/wiki.md`: its routes, its commands and all the recipes made",
        )
        .arg(
            Arg::new("check")
                .long("check")
                .action(ArgAction::SetTrue)
                .help("Write nothing, and fail when the file is behind the app"),
        )
        .arg(
            Arg::new("bin")
                .long("bin")
                .value_name("PATH")
                .help("The app's built binary; `target/debug/<package>` if left out"),
        )
}

/// `ignibyte vibe`.
fn vibe_command() -> Command {
    let name = |help: &'static str| Arg::new("name").value_name("NAME").help(help);
    Command::new("vibe")
        .about("What is done with the drafts in `vibe/`")
        .subcommand_required(true)
        .subcommand(
            Command::new("check")
                .about("Say what of a draft cannot be rebuilt, and what its page will not keep")
                .arg(name("The draft's page; every draft if left out")),
        )
        .subcommand(
            Command::new("likeness")
                .about(
                    "Hold each page made from a draft to its draft: the same words and parts, \
                     each in its place",
                )
                .arg(name("The page; every page made from a draft if left out")),
        )
}

/// `ignibyte wiki`.
fn wiki_command() -> Command {
    Command::new("wiki")
        .about("Hold the pages of `docs/` to the files each of their sections explains")
        .subcommand_required(true)
        .subcommand(Command::new("check").about(
            "Say which sections are owed new words, and which files that changed are owed a section",
        ))
        .subcommand(
            Command::new("revise")
                .about(
                    "Write the wiki's revision: each rule with its lines and the tests that \
                     showed it, and the guides made of it",
                )
                .arg(
                    Arg::new("check")
                        .long("check")
                        .action(ArgAction::SetTrue)
                        .help("Write nothing, and fail when it is behind the app"),
                ),
        )
        .subcommand(
            Command::new("record")
                .about("Write the hash of each file beside it, once the section says what is so now")
                .arg(
                    Arg::new("page")
                        .required(true)
                        .value_name("PAGE")
                        .action(ArgAction::Append)
                        .num_args(1..)
                        .help("A page, such as `docs/holds.md`"),
                ),
        )
}

/// The argument that says why.
fn because(help: &'static str) -> Arg {
    Arg::new("because")
        .long("because")
        .value_name("WHY")
        .help(help)
}

/// `ignibyte wf`.
fn workflow_command() -> Command {
    Command::new("wf")
        .about("Work one change from plan to complete, each phase passed on checks run here")
        .subcommand_required(true)
        .subcommand(
            Command::new("start")
                .about("Begin a run at plan, from the last commit")
                .arg(
                    Arg::new("name")
                        .required(true)
                        .value_name("NAME")
                        .help("The run's name, and its spec's: lower-case words joined by `-`"),
                ),
        )
        .subcommand(Command::new("status").about("Say where the open run stands"))
        .subcommand(read_command())
        .subcommand(Command::new("guard").about(
            "Judge the call a client's hook sends on stdin: exit 2 refuses it, with the reason",
        ))
        .subcommand(Command::new("after").about(
            "Tell a client's hook, once a call is over, which pages of `docs/` are owed for what changed",
        ))
        .subcommand(
            Command::new("pass")
                .about("Run the checks of the phase the run is at, and record how they went")
                .arg(because("At `document`: why no document changed")),
        )
        .subcommand(wall_command())
        .subcommand(
            Command::new("reopen")
                .about("Go back to plan or code; the passes from there on are void")
                .arg(
                    Arg::new("phase")
                        .required(true)
                        .value_name("PHASE")
                        .help("`plan` or `code`"),
                )
                .arg(because("Why").required(true)),
        )
        .subcommand(review_command())
        .subcommand(
            Command::new("note")
                .about("Keep a line in the run's record")
                .arg(Arg::new("text").required(true).value_name("TEXT")),
        )
        .subcommand(
            Command::new("abandon")
                .about("End the run unfinished, and leave the app's files as they are")
                .arg(because("Why").required(true)),
        )
}

/// `ignibyte wf review`.
fn review_command() -> Command {
    let decision = |name: &'static str, about: &'static str| {
        Command::new(name)
            .about(about)
            .arg(
                Arg::new("request")
                    .required(true)
                    .value_name("REQUEST")
                    .help("What `ignibyte wf review ask` printed"),
            )
            .arg(
                Arg::new("by")
                    .long("by")
                    .required(true)
                    .value_name("WHO")
                    .help("Who decided"),
            )
            .arg(because("Why").required(true))
            .arg(
                Arg::new("scripted")
                    .long("scripted")
                    .action(ArgAction::SetTrue)
                    .help("A program decided: it shows nothing but how a decision is kept"),
            )
    };
    Command::new("review")
        .about("Have somebody else look at what the run made, once its documents passed")
        .subcommand_required(true)
        .subcommand(
            Command::new("ask").about("Ask for a review of the app and its pages as they are now"),
        )
        .subcommand(decision(
            "accept",
            "Accept what was asked for; an agent does not",
        ))
        .subcommand(decision(
            "refuse",
            "Refuse what was asked for; an agent does not",
        ))
}

/// `ignibyte wf wall`.
fn wall_command() -> Command {
    Command::new("wall")
        .about("Hold a commit to the record it carries: its run complete, and of this very app")
        .arg(
            Arg::new("commit")
                .value_name("COMMIT")
                .help("The commit to hold; `HEAD` if left out"),
        )
        .arg(
            Arg::new("since")
                .long("since")
                .value_name("COMMIT")
                .help("Hold each commit after this one: `--since origin/main` before a push"),
        )
}

/// `ignibyte find`.
fn find_command() -> Command {
    Command::new("find")
        .about("Say what the app has of a thing, with its file, and which recipe makes one")
        .arg(
            Arg::new("text")
                .required(true)
                .value_name("TEXT")
                .help("Words the thing's name, file or description has, in any case"),
        )
        .arg(
            Arg::new("kind")
                .long("kind")
                .value_name("KIND")
                .help("One kind alone: `entity`, `page`, `route`, `component`, `recipe`, …"),
        )
}

/// `ignibyte regenerate`.
fn regenerate_command() -> Command {
    Command::new("regenerate")
        .about("Rewrite every generated file from its spec, with an alter migration for each changed spec")
        .arg(
            Arg::new("check")
                .long("check")
                .action(ArgAction::SetTrue)
                .conflicts_with_all(["allow-drop", "at", "dry-run"])
                .help("Write nothing, and fail when anything would be written"),
        )
        .arg(
            Arg::new("allow-drop")
                .long("allow-drop")
                .action(ArgAction::SetTrue)
                .help("Let a removed field drop its column and the column's data"),
        )
        .arg(
            Arg::new("at")
                .long("at")
                .value_name("VERSION")
                .help("The new migration's version, `yyyy_mm_dd_hhmmss` in UTC; now if left out"),
        )
        .args(dry_run())
}

/// The subcommand of `recipe`: the word after `ignibyte` in its command.
fn subcommand(recipe: &Recipe) -> String {
    recipe
        .command
        .split(' ')
        .nth(1)
        .unwrap_or(&recipe.id)
        .to_owned()
}

/// What was given on the command line for one subcommand.
struct Given<'line>(&'line ArgMatches);

impl<'line> Given<'line> {
    /// The text given for `id`; `None` when the command has no such
    /// argument, or it was left out.
    fn one(&self, id: &str) -> Option<&'line str> {
        self.0
            .try_get_one::<String>(id)
            .ok()
            .flatten()
            .map(String::as_str)
    }

    /// The text given for `id`, which the command line requires.
    fn required(&self, id: &str) -> &'line str {
        self.one(id).unwrap_or_default()
    }

    /// Every text given for `id`.
    fn many(&self, id: &str) -> Vec<String> {
        self.0
            .try_get_many::<String>(id)
            .ok()
            .flatten()
            .map(|values| values.cloned().collect())
            .unwrap_or_default()
    }

    /// Whether the flag `id` was given.
    fn flag(&self, id: &str) -> bool {
        self.0.try_get_one::<bool>(id).ok().flatten() == Some(&true)
    }

    /// How the command writes.
    fn mode(&self) -> Mode {
        match (self.flag("dry-run"), self.flag("json")) {
            (true, true) => Mode::DryRunJson,
            (true, false) => Mode::DryRun,
            (false, _) => Mode::Write,
        }
    }
}

/// Has the command `name` held when it runs scenarios that move the clock ([`clock::held`]).
fn hold(root: &Path, name: &str, given: &Given<'_>) -> Result<(), Error> {
    let names = if name == "scenarios" {
        given.many("name")
    } else {
        Vec::new()
    };
    let mut arguments = vec![name.to_owned()];
    match name {
        "scenarios" => {
            arguments.extend(names.iter().cloned());
            arguments.extend(given.one("repeat").map(|times| format!("--repeat={times}")));
        }
        "check" => {}
        "wf" => {
            let Some(("pass", passed)) = given.0.subcommand() else {
                return Ok(());
            };
            arguments.push("pass".to_owned());
            let because = Given(passed).one("because");
            arguments.extend(because.map(|why| format!("--because={why}")));
        }
        _ => return Ok(()),
    }
    clock::held(root, &names, &arguments)
}

/// Runs the subcommand `matches` names, and returns the lines to print.
fn dispatch(matches: &ArgMatches) -> Result<Vec<String>, Error> {
    // The command works in the app: rustfmt then reads the app's own
    // `rustfmt.toml`, wherever `ignibyte` was started.
    // A path is read from where the command was started.
    let path = |id: &str| {
        let (_, given) = matches.subcommand()?;
        let path = Given(given).one(id)?;
        Some(std::path::absolute(path).map(|path| path.to_string_lossy().into_owned()))
    };
    let path = |id: &str| {
        path(id)
            .transpose()
            .map_err(Error::io(format!("find the path `--{id}` gives")))
    };
    let (starter, binary, from) = (path("starter")?, path("bin")?, path("from")?);
    if let Some(app) = matches.get_one::<String>("root") {
        std::env::set_current_dir(app).map_err(Error::io(format!("enter {app}")))?;
    }
    let root = PathBuf::from(".");
    let Some((name, given)) = matches.subcommand() else {
        return Err(Error::Recipe("no subcommand was given".to_owned()));
    };
    let given = Given(given);
    hold(&root, name, &given)?;
    match name {
        "surface" => {
            let mode = if given.flag("check") {
                Mode::Check
            } else {
                Mode::Write
            };
            surface::make(&root, binary.as_deref(), mode)
        }
        "find" => find::run(&root, given.required("text"), given.one("kind")),
        "check" => check::run(&root),
        "wf" => work(&root, &given),
        "wiki" => pages(&root, &given),
        "trace" => trace::run(&root),
        "scenarios" => scenarios::run(&root, &given.many("name"), given.one("repeat")),
        "audit" => audit::run(&root),
        "handwritten" => handwritten::run(&root),
        "remove:page" => remove::page(&root, given.required("name")),
        // `own` is the one thing the subcommand takes.
        "look" => look::own(
            &root,
            given
                .0
                .subcommand()
                .map_or(Mode::Write, |(_, own)| Given(own).mode()),
        ),
        "vibe" => draft(&root, &given),
        "make:vibe" => vibe::make(&root, given.required("name"), from.as_deref(), given.mode()),
        "new" => {
            let arguments = app::Arguments {
                name: given.required("name"),
                starter: starter.as_deref(),
                look: Whose::parse(given.one("look"))?,
                install: !given.flag("no-install"),
            };
            app::make(&root, &arguments)
        }
        "regenerate" => {
            let drops = if given.flag("allow-drop") {
                Drops::Allowed
            } else {
                Drops::Refused
            };
            let mode = if given.flag("check") {
                Mode::Check
            } else {
                given.mode()
            };
            entity::regenerate(&root, drops, given.one("at"), mode)
        }
        _ => make(&root, name, &given),
    }
}

/// Runs the subcommand of `ignibyte vibe` that `given` names.
fn draft(root: &Path, given: &Given<'_>) -> Result<Vec<String>, Error> {
    let Some((subcommand, matches)) = given.0.subcommand() else {
        return Err(Error::Recipe("no subcommand was given".to_owned()));
    };
    let name = Given(matches).one("name");
    match subcommand {
        "likeness" => likeness::run(root, name),
        _ => vibe::check(root, name),
    }
}

/// Runs the subcommand of `ignibyte wiki` that `given` names.
fn pages(root: &Path, given: &Given<'_>) -> Result<Vec<String>, Error> {
    let Some((name, matches)) = given.0.subcommand() else {
        return Err(Error::Recipe("no subcommand was given".to_owned()));
    };
    match name {
        "record" => explain::record(root, &Given(matches).many("page")),
        "revise" => wiki::revise(root, Given(matches).flag("check")),
        _ => {
            let mut lines = explain::check(root)?;
            lines.extend(wiki::told(root)?);
            Ok(lines)
        }
    }
}

/// `ignibyte wf read`.
fn read_command() -> Command {
    Command::new("read")
        .about("Print what the app already says, by address, before a change of it is planned")
        .arg(
            Arg::new("for")
                .long("for")
                .value_name("TEXT")
                .help("What the change is asked to do; alone, it prints the names there are"),
        )
        .arg(
            Arg::new("page")
                .long("page")
                .value_name("N")
                .default_value("1")
                .help("The page to print"),
        )
        .arg(
            Arg::new("took")
                .long("took")
                .value_name("NAME")
                .action(ArgAction::Append)
                .help("The name that stands with a page that came back; it reads nothing"),
        )
        .arg(
            Arg::new("address")
                .value_name("ADDRESS")
                .action(ArgAction::Append)
                .num_args(0..)
                .help("`entity:Locker/deposit`, `capability:let-locker`, `docs/lockers.md` with a heading"),
        )
}

/// Runs the subcommand of `ignibyte wf` that `given` names.
fn work(root: &Path, given: &Given<'_>) -> Result<Vec<String>, Error> {
    let Some((name, matches)) = given.0.subcommand() else {
        return Err(Error::Recipe("no subcommand was given".to_owned()));
    };
    let given = Given(matches);
    match name {
        "guard" => workflow::guard(root),
        "read" => {
            let page = given.required("page");
            let asked = knowledge::Asked {
                purpose: given.one("for"),
                page: page
                    .parse()
                    .map_err(|_| Error::Refused(format!("`{page}` is no page's number")))?,
                took: given.many("took"),
                addresses: given.many("address"),
            };
            // No line's end goes after it: what a client reports is held to this whole.
            print!("{}", knowledge::read(root, &asked)?);
            Ok(Vec::new())
        }
        "after" => workflow::after(root),
        "wall" => workflow::wall(
            root,
            given.one("commit").unwrap_or("HEAD"),
            given.one("since"),
        ),
        "start" => workflow::start(root, given.required("name")),
        "pass" => workflow::pass(root, given.one("because")),
        "reopen" => workflow::reopen(root, given.required("phase"), given.required("because")),
        "review" => review(root, &given),
        "note" => workflow::note(root, given.required("text")),
        "abandon" => workflow::abandon(root, given.required("because")),
        _ => workflow::status(root),
    }
}

/// Runs the subcommand of `ignibyte wf review` that `given` names.
fn review(root: &Path, given: &Given<'_>) -> Result<Vec<String>, Error> {
    let Some((name, matches)) = given.0.subcommand() else {
        return Err(Error::Recipe("no subcommand was given".to_owned()));
    };
    if name == "ask" {
        return workflow::ask(root);
    }
    let given = Given(matches);
    workflow::decide(
        root,
        &workflow::Given {
            request: given.required("request"),
            is_accepted: name == "accept",
            by: given.required("by"),
            how: if given.flag("scripted") {
                How::Scripted
            } else {
                How::Attested
            },
            because: given.required("because"),
        },
    )
}

/// Runs `name`, a `make:*` command, in the app at `root`.
fn make(root: &Path, name: &str, given: &Given<'_>) -> Result<Vec<String>, Error> {
    let mode = given.mode();
    match name {
        "make:product" | "make:capability" | "make:rule" => {
            helpers::after(root, mode, make_product(root, name, given, mode)?)
        }
        "make:workflow" => workflow::make(root, mode),
        "make:spec" => specs::make(
            root,
            specs::Arguments {
                name: given.required("name"),
                intent: given.required("intent"),
                capabilities: given.many("capability"),
                recipes: given.many("recipe"),
                out: given.many("out"),
                rulers: given.many("ruler"),
                review: given.flag("review"),
                answers: given.many("answer"),
                assumed: given.many("assume"),
            },
            mode,
        ),
        "make:module" => make_module(root, given, mode),
        "make:shell" => shell::make(root, Whose::parse(given.one("look"))?, mode),
        "make:role" => role::make(
            root,
            given.required("name"),
            given.required("about"),
            given.one("at"),
            mode,
        ),
        "make:service" | "make:check" | "make:command" | "make:job" | "make:notification"
        | "make:middleware" => {
            let arguments = part::Arguments {
                name: given.required("name"),
                about: given.required("about"),
                command: given.one("command"),
                on: given.one("on"),
                schedule: given.one("schedule"),
                via: given.one("via"),
                to: given.one("to"),
                of: given.one("of"),
                subject: given.one("subject"),
                fields: given.many("field"),
                at: given.one("at"),
            };
            let kind = name.strip_prefix("make:").unwrap_or(name);
            part::make(root, kind, &arguments, mode)
        }
        "make:action" => helpers::after(root, mode, make_action(root, given, mode)?),
        "make:block" => make_block(root, given, mode),
        "make:feed" => make_feed(root, given, mode),
        "make:export" => make_export(root, given, mode),
        "make:calculator" => make_calculator(root, given, mode),
        "make:seed" => make_seed(root, given, mode),
        "make:guide" => make_guide(root, given, mode),
        "make:layout" => library::layout(
            root,
            given.required("name"),
            given.required("about"),
            given.many("region"),
            mode,
        ),
        "make:component" => {
            library::component(root, given.required("name"), given.required("about"), mode)
        }
        "make:crud" => helpers::after(
            root,
            mode,
            crud::make(root, given.required("entity"), mode)?,
        ),
        "make:page" | "make:list" | "make:form" | "make:members" | "make:dashboard" => {
            helpers::after(root, mode, make_page(root, name, given, mode)?)
        }
        "make:entity" => {
            let (fields, indexes, uniques) = (
                given.many("field"),
                given.many("index"),
                given.many("unique"),
            );
            let arguments = entity::Arguments {
                access: shared(given)?,
                name: given.required("name"),
                fields: &fields,
                indexes: &indexes,
                uniques: &uniques,
                table: given.one("table"),
                owner: given.one("owner"),
                about: given.one("about"),
                icon: given.one("icon"),
                group: given.one("group"),
                single: given.flag("single"),
            };
            entity::make(root, &arguments, given.one("module"), given.one("at"), mode)
        }
        other => Err(Error::Recipe(format!(
            "the recipe behind `{other}` has no code"
        ))),
    }
}

/// Runs `make:action` in the app at `root`.
fn make_action(root: &Path, given: &Given<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let arguments = action::Arguments {
        name: given.required("name"),
        about: given.required("about"),
        on: given.one("on"),
        path: given.one("path"),
        label: given.one("label"),
        access: given.one("access"),
        done: given.one("done"),
        writes: given.many("write"),
        fields: given.many("field"),
        sets: given.many("sets"),
        clears: given.many("clears"),
        deletes: given.flag("deletes"),
        at: given.one("at"),
    };
    action::make(root, arguments, mode)
}

/// Runs `make:feed` in the app at `root`.
fn make_feed(root: &Path, given: &Given<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let arguments = feed::Arguments {
        name: given.required("name"),
        about: given.required("about"),
        entity: given.required("entity"),
        fields: given.many("field"),
        filters: given.many("filter"),
        order: given.one("order"),
        when: given.one("when"),
        json: given.one("json-path"),
        xml: given.one("xml-path"),
        per_page: given.one("per-page"),
    };
    feed::make(root, arguments, mode)
}

/// Runs `make:seed` in the app at `root`.
fn make_seed(root: &Path, given: &Given<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let arguments = seed::Arguments {
        name: given.required("name"),
        about: given.required("about"),
        entity: given.required("entity"),
        by: given.many("by"),
        owner: given.one("owner"),
    };
    seed::make(root, arguments, mode)
}

/// Runs `make:guide` in the app at `root`.
fn make_guide(root: &Path, given: &Given<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let arguments = guide::Arguments {
        name: given.required("name"),
        about: given.required("about"),
        reader: guide::Reader::parse(given.required("for"))?,
        capabilities: given.many("capability"),
    };
    guide::make(root, arguments, mode)
}

/// Runs `make:calculator` in the app at `root`.
fn make_calculator(root: &Path, given: &Given<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let arguments = calculator::Arguments {
        name: given.required("name"),
        about: given.required("about"),
        inputs: given.many("input"),
        outputs: given.many("output"),
        says: given.many("says"),
    };
    calculator::make(root, &arguments, mode)
}

/// Runs `make:export` in the app at `root`.
fn make_export(root: &Path, given: &Given<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let arguments = export::Arguments {
        name: given.required("name"),
        about: given.required("about"),
        from: given.required("from"),
        panels: given.many("panel"),
        label: given.one("label"),
        keep: given.one("keep"),
        at: given.one("at"),
    };
    export::make(root, arguments, mode)
}

/// Runs `make:block` in the app at `root`.
fn make_block(root: &Path, given: &Given<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let arguments = block::Arguments {
        name: given.required("name"),
        about: given.required("about"),
        region: given.required("region"),
        pages: given.many("on"),
        except: given.many("except"),
        access: given.one("access"),
        weight: given.one("weight"),
        load: given.one("load"),
        height: given.one("height"),
        refresh: given.one("refresh"),
        live: given.many("live"),
        at: given.one("at"),
    };
    block::make(root, arguments, mode)
}

/// Runs `make:page`, `make:list`, `make:form`, `make:members` or `make:dashboard`,
/// whichever `name` is.
fn make_page(root: &Path, name: &str, given: &Given<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let specs = entity::specs(root)?;
    let all = listed(&specs);
    let list = list::Arguments {
        entity: given.one("entity"),
        columns: given.many("column"),
        search: given.many("search"),
        filters: given.many("filter"),
        sort: given.many("sort"),
        totals: given.many("total"),
        order: given.one("order"),
        per_page: given.one("per-page"),
    };
    // A row of a list for anyone opens its page for anyone, never the crud's.
    let item = if given.one("access") == Some("anyone") {
        list.entity
            .map(|entity| page::opened(root, entity))
            .transpose()?
            .flatten()
    } else {
        crud::with(root, &all)?
            .iter()
            .find(|(_, spec)| list.entity == Some(spec.name.as_str()))
            .map(|(_, spec)| format!("/{}", spec.table))
    };
    let arguments = page::Arguments {
        name: given.required("name"),
        path: given.one("path"),
        label: given.one("label"),
        icon: given.one("icon"),
        group: given.one("group"),
        access: given.one("access"),
        layout: given.one("layout"),
        list: (name == "make:list")
            .then(|| List::from_arguments(&list, &all))
            .transpose()
            .map_err(Error::Specs)?,
        item,
        members: (name == "make:members").then(members::begun),
        panels: if name == "make:dashboard" {
            let panels: Result<Vec<Panel>, String> = given
                .many("panel")
                .iter()
                .map(|line| Panel::from_line(line))
                .collect();
            panels.map_err(|line| Error::Specs(vec![line]))?
        } else {
            Vec::new()
        },
        form: (name == "make:form")
            .then(|| form::Form::from_lines(&given.many("field")))
            .transpose()
            .map_err(Error::Specs)?,
        at: given.one("at"),
        shows: given
            .many("show")
            .iter()
            .map(|text| Show::parse(text))
            .collect(),
        called: given.one("called"),
        for_guests: given.flag("for-guests"),
    };
    if name == "make:page" && given.flag("vibe") {
        return page::rebuilt(root, &arguments, &all, mode);
    }
    page::make(root, &arguments, &all, mode)
}

/// Who `make:entity` says may do what with shared rows; none when it says
/// nothing of it, and the rows are an owner's. Who writes may delete when
/// `--delete` is left out, and who reads may write without `--write`.
fn shared(given: &Given<'_>) -> Result<Option<Shared>, Error> {
    let [read, write, delete] = ["read", "write", "delete"].map(|id| given.one(id));
    let Some(read) = read.map(Access::parse) else {
        if write.or(delete).is_some() {
            return Err(Error::Specs(vec![
                "`--write` and `--delete` say who of those who may read the rows; give `--read` \
                 too"
                .to_owned(),
            ]));
        }
        return Ok(None);
    };
    let write = write.map_or_else(|| read.clone(), Access::parse);
    let delete = delete.map_or_else(|| write.clone(), Access::parse);
    Ok(Some(Shared {
        read,
        write,
        delete,
    }))
}

/// Runs `make:product`, `make:capability` or `make:rule`, whichever `name`
/// is.
fn make_product(
    root: &Path,
    name: &str,
    given: &Given<'_>,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    match name {
        "make:product" => {
            let arguments = product::ProductArguments {
                promise: given.required("promise"),
                audience: given.required("audience"),
                never: given.many("never"),
            };
            product::product(root, &arguments, mode)
        }
        "make:rule" => product::rule(
            root,
            given.required("name"),
            given.required("says"),
            given.required("held-by"),
            mode,
        ),
        _ => {
            let arguments = product::CapabilityArguments {
                name: given.required("name"),
                about: given.required("about"),
                actor: given.one("actor"),
                uses: given.many("use"),
                rules: given.many("rule"),
                scenario: given.one("scenario"),
                starts: given.required("starts"),
                steps: given.many("step"),
                outcome: given.required("outcome"),
            };
            product::capability(root, &arguments, mode)
        }
    }
}

/// `specs` as the recipes read them.
fn listed(specs: &[(String, Spec)]) -> Vec<crud::Listed<'_>> {
    specs
        .iter()
        .map(|(path, spec)| (path.as_str(), spec))
        .collect()
}

/// Runs `make:module`, which is given the app's entities and cruds.
fn make_module(root: &Path, given: &Given<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let specs = entity::specs(root)?;
    let all = listed(&specs);
    let entities: Vec<&str> = all.iter().map(|(path, _)| *path).collect();
    let cruds: Vec<&str> = crud::with(root, &all)?
        .iter()
        .map(|(path, _)| *path)
        .collect();
    module::make(root, given.required("name"), &entities, &cruds, mode)
}
