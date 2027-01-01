//! `ignibyte`, one command for every engine. It exits 0 when it did what was asked, 2 with one
//! word when it refused and wrote nothing, and 1 for the rest. A word that is not its own is the
//! project's release's, and the exit is then that program's.

use std::ffi::OsString;
use std::io;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Arg;
use clap::ArgAction;
use clap::ArgGroup;
use clap::ArgMatches;
use clap::Command;
use clap::value_parser;
use ignibyte_platform::Browser;
use ignibyte_platform::Caller;
use ignibyte_platform::Choice;
use ignibyte_platform::Fault;
use ignibyte_platform::Finding;
use ignibyte_platform::Given;
use ignibyte_platform::Handed;
use ignibyte_platform::Home;
use ignibyte_platform::New;
use ignibyte_platform::Task;
use ignibyte_platform::Told;
use ignibyte_platform::Trial;
use ignibyte_platform::Verdict;
use ignibyte_platform::carry;
use ignibyte_platform::configure;
use ignibyte_platform::doctor;
use ignibyte_platform::flavors;
use ignibyte_platform::hook;
use ignibyte_platform::install;
use ignibyte_platform::make;
use ignibyte_platform::pass;
use ignibyte_platform::pending;
use ignibyte_platform::qualify;
use ignibyte_platform::reconcile;
use ignibyte_platform::relock;
use ignibyte_platform::serve;
use ignibyte_platform::shell;
use ignibyte_platform::work;
use ignibyte_project::Refusal;
use ignibyte_project::Word;
use serde::Serialize;

fn main() -> ExitCode {
    let matches = match command().try_get_matches() {
        Ok(matches) => matches,
        Err(error) if error.use_stderr() => {
            let said = error.to_string();
            let said = said.strip_prefix("error: ").unwrap_or(&said);
            return refused(&Refusal::new(Word::Usage, said.trim_end()).into());
        }
        Err(error) => {
            // Nothing is left to say it with, when the terminal is gone.
            let _ = error.print();
            return ExitCode::SUCCESS;
        }
    };
    match matches.subcommand() {
        // These two are asked by a program, and find their releases by what it says.
        Some(("adapter", given)) => {
            let prefix = path(given, "prefix").unwrap_or_default();
            serve(&prefix, handed(given))
        }
        Some(("hook", given)) => {
            let event = text(given, "event").unwrap_or_default();
            let refusal = match Home::of(&path(given, "prefix").unwrap_or_default()) {
                Ok(home) => hook(&home, event),
                Err(refusal) => Some(refusal.into()),
            };
            // Once the call is over there is no one to refuse.
            refusal
                .filter(|_| event != "after")
                .map_or(ExitCode::SUCCESS, |refusal| refused(&refusal))
        }
        Some((word, given)) => asked(word, given).unwrap_or_else(|fault| refused(&fault)),
        None => refused(&Refusal::new(Word::Usage, "ask for a command").into()),
    }
}

/// Does what `word` asks for.
fn asked(word: &str, given: &ArgMatches) -> Result<ExitCode, Fault> {
    if word == "install" {
        return Ok(print(install(&installing(given))?.join("\n").as_bytes()));
    }
    let home = Home::here()?;
    match word {
        "configure" => Ok(print(configure(&home, &choice(given)?)?.as_bytes())),
        "doctor" => told(
            &doctor(&home, text(given, "engine"))?,
            given.get_flag("json"),
        ),
        "env" => Ok(print(shell(&home)?.as_bytes())),
        "relock" => {
            let was = text(given, "was").unwrap_or_default();
            Ok(print(relock(&home, was)?.as_bytes()))
        }
        "flavors" => Ok(answered(&flavors(&home)?, given.get_flag("json"))),
        "qualify" => {
            let trial = Trial {
                folder: path(given, "folder").unwrap_or_default(),
                engine: text(given, "engine").unwrap_or_default().to_owned(),
                release: text(given, "release").map(str::to_owned),
                starter: path(given, "starter"),
                is_offline: given.get_flag("offline"),
            };
            let say = |step: &str| eprintln!("qualify: {step}");
            Ok(print(qualify(&home, &trial, &say)?.as_bytes()))
        }
        "reconcile" => {
            let said = text(given, "as").zip(text(given, "because"));
            let verdict = said.map(|(how, because)| Verdict {
                is_done: how == "done",
                because: because.to_owned(),
            });
            let told = match text(given, "id") {
                Some(id) => reconcile(&home, id, verdict.as_ref())?,
                None => pending(&home)?,
            };
            Ok(answered(&told, given.get_flag("json")))
        }
        // Asked by this command alone.
        "carry" => {
            let words = given.get_many::<OsString>("arguments");
            let arguments: Vec<OsString> = words.into_iter().flatten().cloned().collect();
            let given = handed(given).ok_or_else(|| {
                Refusal::new(Word::Usage, "`carry` is asked by this command alone")
            })?;
            Err(carry(&home, given, &arguments))
        }
        "new" => {
            let new = New {
                folder: path(given, "folder").unwrap_or_default(),
                engine: text(given, "engine").unwrap_or_default().to_owned(),
                release: text(given, "release").map(str::to_owned),
                starter: path(given, "starter"),
                is_offline: given.get_flag("offline"),
                caller: caller(given),
            };
            Ok(answered(&make(&home, &new)?, given.get_flag("json")))
        }
        "build" | "check" | "scaffold" | "flow" => Ok(answered(
            &work(&home, &task(word, given))?,
            given.get_flag("json"),
        )),
        // A word of the project's release, as it was typed.
        _ => {
            let mut arguments = vec![OsString::from(word)];
            let rest = given.get_many::<OsString>("").into_iter().flatten();
            arguments.extend(rest.cloned());
            pass(&home, &arguments).map(ExitCode::from)
        }
    }
}

/// Says why, and gives the code to end with.
fn refused(fault: &Fault) -> ExitCode {
    eprintln!("ignibyte: {fault}");
    ExitCode::from(fault.exit())
}

/// Prints `said`, with one line end.
fn print(said: &[u8]) -> ExitCode {
    let said = said.strip_suffix(b"\n").unwrap_or(said);
    let mut output = io::stdout().lock();
    if said.is_empty() {
        return ExitCode::SUCCESS;
    }
    match output
        .write_all(said)
        .and_then(|()| output.write_all(b"\n"))
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ignibyte: cannot say what was done: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Says what came of a request, as it came when `is_raw`.
fn answered(told: &Told, is_raw: bool) -> ExitCode {
    let said = if is_raw { &told.text } else { &told.summary };
    let printed = print(said.as_bytes());
    told.fault.as_ref().map_or(printed, refused)
}

/// Every finding, as it is printed for a program.
#[derive(Serialize)]
struct Found<'findings> {
    schema: &'static str,
    ok: bool,
    findings: &'findings [Finding],
}

/// Says what was found, and whether all of it is sound.
fn told(findings: &[Finding], is_raw: bool) -> Result<ExitCode, Fault> {
    let ok = findings.iter().all(|one| one.ok);
    let said = if is_raw {
        serde_json::to_string_pretty(&Found {
            schema: "ignibyte.doctor/1",
            ok,
            findings,
        })
        .map_err(|error| Refusal::new(Word::Malformed, error.to_string()))?
    } else {
        let lines: Vec<String> = findings
            .iter()
            .map(|one| {
                let mark = if one.ok { "ok   " } else { "fault" };
                format!("{mark} {}: {}", one.what, one.says)
            })
            .collect();
        lines.join("\n")
    };
    let printed = print(said.as_bytes());
    Ok(if ok { printed } else { ExitCode::FAILURE })
}

/// The path of the argument `name`, if it was given.
fn path(given: &ArgMatches, name: &str) -> Option<PathBuf> {
    given.get_one::<PathBuf>(name).cloned()
}

/// The text of the argument `name`, if it was given.
fn text<'given>(given: &'given ArgMatches, name: &str) -> Option<&'given str> {
    given.get_one::<String>(name).map(String::as_str)
}

/// Who asks, and by what id.
fn caller(given: &ArgMatches) -> Caller {
    Caller {
        id: text(given, "id").map(str::to_owned),
        asked_by: text(given, "asked-by").map(str::to_owned),
    }
}

/// The request that this command handed to this process of it, if it did.
fn handed(given: &ArgMatches) -> Option<Handed<'_>> {
    Some(Handed {
        key: text(given, "begun")?,
        parent: *given.get_one::<u32>("parent")?,
    })
}

/// What `install` was given.
fn installing(given: &ArgMatches) -> Given {
    let tools = given.get_many::<(String, PathBuf)>("tool");
    Given {
        home: path(given, "home"),
        link: path(given, "link"),
        provider: path(given, "provider").unwrap_or_default(),
        tools: tools.into_iter().flatten().cloned().collect(),
        adapter: path(given, "adapter"),
        lock: path(given, "lock"),
    }
}

/// What `configure` was given.
fn choice(given: &ArgMatches) -> Result<Choice, Fault> {
    let browser = text(given, "browser")
        .map(str::parse::<Browser>)
        .transpose()?;
    let engine = text(given, "engine").map(str::to_owned);
    Ok(Choice {
        browser,
        release: engine.zip(text(given, "release").map(str::to_owned)),
    })
}

/// The request that the portable word `word` is.
fn task(word: &str, given: &ArgMatches) -> Task {
    let flag = |name: &str| matches!(given.try_get_one::<bool>(name), Ok(Some(true)));
    let words = given.try_get_many::<String>("arguments").ok().flatten();
    let (operation, has_words) = match word {
        "build" => ("build", false),
        "check" => ("check", false),
        "scaffold" => ("scaffold", true),
        _ => ("workflow", true),
    };
    Task {
        operation,
        engine: text(given, "engine").map(str::to_owned),
        arguments: has_words.then(|| words.into_iter().flatten().cloned().collect()),
        is_preview: flag("preview"),
        is_offline: flag("offline"),
        caller: caller(given),
    }
}

/// Reads `NAME=FILE`.
fn named(text: &str) -> Result<(String, PathBuf), String> {
    text.split_once('=')
        .filter(|(name, path)| !name.is_empty() && !path.is_empty())
        .map(|(name, path)| (name.to_owned(), PathBuf::from(path)))
        .ok_or_else(|| "write it as NAME=FILE".to_owned())
}

/// An option that is a path.
fn file(name: &'static str, help: &'static str) -> Arg {
    Arg::new(name)
        .long(name)
        .value_name("PATH")
        .value_parser(value_parser!(PathBuf))
        .help(help)
}

/// An option that is a text.
fn word(name: &'static str, value: &'static str, help: &'static str) -> Arg {
    Arg::new(name).long(name).value_name(value).help(help)
}

/// An option that is there or not.
fn flag(name: &'static str, help: &'static str) -> Arg {
    Arg::new(name)
        .long(name)
        .action(ArgAction::SetTrue)
        .help(help)
}

/// The words given to the release.
fn words(help: &'static str) -> Arg {
    Arg::new("arguments")
        .num_args(1..)
        .required(true)
        .trailing_var_arg(true)
        .allow_hyphen_values(true)
        .help(help)
}

/// The command line.
fn command() -> Command {
    Command::new("ignibyte")
        .about(
            "Ignibyte Framework: makes a project of the application flavor you name, and works on \
             it by the release it is recorded with.\n\nAn application flavor is what a project is \
             built on, such as `rust`: its recipes, its build and its checks. `flavors` lists \
             those that can be chosen here and now, `--flavor` chooses one, and `--engine` is the \
             older spelling of that option. Nothing is installed for a flavor by choosing it.\n\n\
             A word that is not below is the project's own release's, as `make:entity`.",
        )
        .version(env!("CARGO_PKG_VERSION"))
        .subcommand_required(true)
        .allow_external_subcommands(true)
        .external_subcommand_value_parser(value_parser!(OsString))
        .subcommand(install_command())
        .subcommand(
            Command::new("configure")
                .about("Keeps a choice for later calls, and says what is chosen")
                .arg(word(
                    "browser",
                    "agent|manual|system",
                    "Which browser an agent's work is shown in",
                ))
                .arg(
                    flavor("Whose release is chosen for new projects, once it is qualified")
                        .requires("release"),
                )
                .arg(word("release", "COMMIT", "That release").requires("engine")),
        )
        .subcommand(
            Command::new("doctor")
                .about("Says whether the installation, its releases and this project are sound")
                .arg(meant())
                .arg(json()),
        )
        .subcommands(policy())
        .subcommands(portable())
        .subcommand(
            Command::new("relock")
                .about("Records this project's lock as it is now, once you reviewed the change")
                .arg(
                    word(
                        "was",
                        "SHA256",
                        "The record that was reviewed, as `doctor` says it",
                    )
                    .required(true),
                ),
        )
        .subcommand(Command::new("env").about(
            "Prints what makes a shell, and a client started there, ask this installation; for \
             `eval`",
        ))
        .subcommand(hook_command())
        .subcommand(
            Command::new("adapter")
                .about("Answers one request of `crates/adapter/PROTOCOL.md`")
                .hide(true)
                .arg(file("prefix", "The folder of the releases").required(true))
                .args(hands())
                .group(
                    ArgGroup::new("handed")
                        .args(["begun", "parent"])
                        .multiple(true)
                        .requires_all(["begun", "parent"]),
                ),
        )
        .subcommand(
            Command::new("carry")
                .about("Runs a word of the release's for this command, which waits for it")
                .hide(true)
                .args(hands().map(|one| one.required(true)))
                .arg(
                    words("The word and what it is given")
                        .last(true)
                        .trailing_var_arg(false)
                        .value_parser(value_parser!(OsString)),
                ),
        )
}

/// How this command hands a request that it began to a process of its own.
fn hands() -> [Arg; 2] {
    [
        word("begun", "SHA256", "This command's own").hide(true),
        word("parent", "PID", "This command's own")
            .hide(true)
            .value_parser(value_parser!(u32)),
    ]
}

/// The application flavor, by both of its spellings.
fn flavor(help: &'static str) -> Arg {
    Arg::new("engine")
        .long("flavor")
        .visible_alias("engine")
        .value_name("FLAVOR")
        .help(help)
}

/// Who asks for what may write.
fn callers() -> [Arg; 2] {
    [
        word(
            "id",
            "ID",
            "Your own id for this request. Asked again by it, it is not done again",
        ),
        word(
            "asked-by",
            "NAME",
            "Who asks, kept beside the request; nothing is chosen by it",
        ),
    ]
}

/// The words for which flavors can be chosen, and for what nobody knows the outcome of.
fn policy() -> [Command; 3] {
    [
        Command::new("flavors")
            .about("Lists the application flavors that a new project can be made of here and now")
            .arg(json()),
        Command::new("qualify")
            .about(
                "Sees whether an installed release does all its work on this machine, in a new \
                 project and a database of its own, and qualifies it for local development here",
            )
            .arg(
                Arg::new("folder")
                    .required(true)
                    .value_parser(value_parser!(PathBuf))
                    .help("A new folder for it, which stays"),
            )
            .arg(flavor("The application flavor").required(true))
            .arg(word(
                "release",
                "COMMIT",
                "Another release than the chosen one",
            ))
            .arg(file(
                "starter",
                "A checkout of the starter, in place of the download",
            ))
            .arg(flag("offline", OFFLINE)),
        Command::new("reconcile")
            .about("Lists what nobody knows the outcome of, or settles one of them")
            .arg(Arg::new("id").help("Its id; without one, all are listed"))
            .arg(
                word("as", "OUTCOME", "What came of it, as you saw it")
                    .value_parser(["done", "not-done"])
                    .requires_all(["id", "because"]),
            )
            .arg(word("because", "WHY", "How you know").requires("as"))
            .arg(json()),
    ]
}

/// Whether the answer is printed as it came.
fn json() -> Arg {
    flag("json", "Print the answer as it came, for a program")
}

/// The engine that is meant.
fn meant() -> Arg {
    flavor("The flavor you mean; another is refused")
}

/// What `--offline` does, and what it does not.
const OFFLINE: &str =
    "cargo and npm ask no network. What they start, the app and a browser are not kept from it";

/// The words that every engine answers.
fn portable() -> [Command; 5] {
    let offline = || flag("offline", OFFLINE);
    [
        Command::new("new")
            .about("Makes a project, recorded with its release")
            .arg(
                Arg::new("folder")
                    .required(true)
                    .value_parser(value_parser!(PathBuf))
                    .help("Its folder, which is not there yet"),
            )
            .arg(
                flavor("Its application flavor, which is always said: one that `flavors` lists")
                    .required(true),
            )
            .arg(word(
                "release",
                "COMMIT",
                "Another release than the chosen one",
            ))
            .arg(file(
                "starter",
                "A checkout of the starter, in place of the download",
            ))
            .arg(offline())
            .args(callers())
            .arg(json()),
        Command::new("build")
            .about("Builds this project")
            .arg(meant())
            .arg(offline())
            .args(callers())
            .arg(json()),
        Command::new("check")
            .about("Runs this project's own gate")
            .arg(meant())
            .args(callers())
            .arg(json()),
        Command::new("scaffold")
            .about("Runs a recipe of this project's release")
            .arg(meant())
            .arg(flag(
                "preview",
                "Write nothing, and say what would be written",
            ))
            .args(callers())
            .arg(json())
            .arg(words(
                "The recipe and what it is given, as `make:page Reports`",
            )),
        Command::new("flow")
            .about("Works a change as a run, by this project's release")
            .arg(meant())
            .args(callers())
            .arg(json())
            .arg(words("As `start <name>`, `status` or `pass`")),
    ]
}

/// `ignibyte install`.
fn install_command() -> Command {
    Command::new("install")
        .about("Puts this command and a release in a folder of their own, and replaces nothing")
        .arg(file(
            "home",
            "The folder. Without it, the installation this command stands in. There is no default",
        ))
        .arg(file("link", "A folder to put a link to the command in"))
        .arg(file("provider", "The release's document").required(true))
        .arg(
            Arg::new("tool")
                .long("tool")
                .value_name("NAME=FILE")
                .action(ArgAction::Append)
                .value_parser(named)
                .help("A program of a release of the Rust engine; each one it has"),
        )
        .arg(file("adapter", "The adapter of another engine"))
        .arg(file(
            "lock",
            "The lock of a release that has one for all its projects",
        ))
}

/// `ignibyte hook`, as `ignibyte-pair` has it, for the hooks of a recorded app.
fn hook_command() -> Command {
    Command::new("hook")
        .about("Answers a client's hook by the release of the app in this folder")
        .hide(true)
        .arg(
            Arg::new("event")
                .required(true)
                .value_parser(["guard", "after"]),
        )
        .arg(file("prefix", "The folder of the releases, by its whole path").required(true))
}
