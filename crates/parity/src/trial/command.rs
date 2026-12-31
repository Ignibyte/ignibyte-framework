//! The command line, `ignibyte-parity trial`.
//!
//! Exit 0 is done, 1 a check that found a difference or an act that failed, and 2 a refusal
//! with nothing changed. All that is printed is looked through first, for what may not be
//! kept.

use std::fs;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;
use std::process::Stdio;
use std::thread;
use std::time::Duration;

use clap::Arg;
use clap::ArgAction;
use clap::ArgMatches;
use clap::Command;
use clap::value_parser;
use jiff::Timestamp;

use crate::error::Error;
use crate::output;
use crate::output::Reader;
use crate::results;
use crate::results::Results;
use crate::trial::build;
use crate::trial::cases;
use crate::trial::cases::Asked;
use crate::trial::copy;
use crate::trial::copy::Copy;
use crate::trial::copy::Gone;
use crate::trial::copy::Halt;
use crate::trial::copy::Made;
use crate::trial::copy::Ran;
use crate::trial::fixture;
use crate::trial::fixture::Fixture;
use crate::trial::owned::Act;
use crate::trial::owned::Clock;
use crate::trial::owned::Stage;
use crate::trial::owned::Start;
use crate::trial::owned::Verdict;
use crate::trial::process;
use crate::trial::record;
use crate::trial::round;
use crate::trial::round::Probe;
use crate::trial::scan;
use crate::trial::set::Set;
use crate::trial::snapshot;
use crate::trial::snapshot::Snapshot;

/// How long a server has to answer.
const SERVED: Duration = Duration::from_secs(30);

/// How long is waited between two questions of a server's time.
const APART: Duration = Duration::from_secs(3);

/// The cases of the contract `testing`.
const CASES: [&str; 8] = [
    "status",
    "header",
    "redirect",
    "contains",
    "json",
    "form",
    "form-invalid",
    "json-body",
];

/// The acts of the fixture.
const ACTS: [&str; 4] = ["tasks", "question", "files", "serve"];

/// The stages a making may be cut short at, by the words of `--halt-at`.
const HALTS: [(&str, Halt); 8] = [
    ("intended", Halt::At(Stage::Intended)),
    ("creating", Halt::Creating),
    ("created", Halt::At(Stage::Created)),
    ("started", Halt::At(Stage::Started)),
    ("named", Halt::At(Stage::Named)),
    ("migrated", Halt::At(Stage::Migrated)),
    ("users", Halt::At(Stage::Users)),
    ("seeded", Halt::At(Stage::Seeded)),
];

/// The command line.
#[must_use]
pub fn command() -> Command {
    let word = |name: &'static str| Arg::new(name).required(true);
    let set = || word("set").value_parser(value_parser!(PathBuf));
    let of = |name: &'static str, about: &'static str| {
        Command::new(name).about(about).arg(set()).arg(word("copy"))
    };
    Command::new("trial")
        .about(
            "Makes disposable copies of this repository's trial. On one it runs the frozen cases.",
        )
        .subcommand_required(true)
        .subcommand(
            Command::new("begin")
                .about("Makes a set and builds once, and prints the set's folder")
                .arg(word("fixture").long("fixture")),
        )
        .subcommand(
            of("make", "Makes a copy")
                .arg(
                    word("start")
                        .long("start")
                        .value_parser(["seeded", "users", "migrated"]),
                )
                .arg(
                    Arg::new("clock")
                        .long("clock")
                        .value_parser(["stopped", "running"])
                        .default_value("stopped"),
                )
                .arg(
                    Arg::new("halt")
                        .long("halt-at")
                        .value_parser(HALTS.map(|(word, _)| word))
                        .help("For a check: ends at once there, and leaves all as it is"),
                ),
        )
        .subcommand(
            Command::new("status")
                .about("Says what each copy is, and changes nothing")
                .arg(set())
                .arg(Arg::new("copy")),
        )
        .subcommand(of("seed", "Runs one seed").arg(word("seed")))
        .subcommand(of("act", "Does one of the fixture's acts").arg(word("act").value_parser(ACTS)))
        .subcommand(
            of("run", "Runs one of the app's commands the fixture allows")
                .arg(word("words").num_args(1..).last(true)),
        )
        .subcommand(of("advance", "Moves the clock on").arg(word("to").long("to")))
        .subcommand(
            of("contract", "Runs one case of the contract testing")
                .arg(word("case").value_parser(CASES))
                .arg(Arg::new("wrong").long("wrong").action(ArgAction::SetTrue)),
        )
        .subcommand(of("round", "Runs one browser probe, by its id").arg(word("probe")))
        .subcommand(
            of("snapshot", "Writes the masked state to a new file")
                .arg(word("out").long("out").value_parser(value_parser!(PathBuf)))
                .arg(Arg::new("against").long("against").value_parser(["start"])),
        )
        .subcommand(
            Command::new("cases")
                .about("Runs the frozen cases once, on copies made for them")
                .arg(set())
                .arg(word("out").long("out").value_parser(value_parser!(PathBuf)))
                .arg(
                    Arg::new("control")
                        .long("control")
                        .action(ArgAction::SetTrue)
                        .help(
                            "Runs three instead: one as it is, one that must fail, one cut short",
                        ),
                )
                .arg(
                    Arg::new("after")
                        .long("after")
                        .value_parser(value_parser!(PathBuf))
                        .help("The folder of the attempt before this one"),
                ),
        )
        .subcommand(of("reset", "Removes a copy and makes it anew"))
        .subcommand(
            of("remove", "Removes a copy").arg(
                Arg::new("stopped")
                    .long("stopped")
                    .action(ArgAction::SetTrue),
            ),
        )
        .subcommand(
            Command::new("scan")
                .about("Looks through a folder for what no kept file may hold")
                .arg(set())
                .arg(word("folder").value_parser(value_parser!(PathBuf))),
        )
        .subcommand(
            Command::new("end")
                .about("Removes every copy and the set, or nothing")
                .arg(set()),
        )
}

/// Runs what `given` asks, for the checkout at `root`.
///
/// # Errors
///
/// [`Error::Failed`] when an act went wrong, and any other when it was refused.
pub fn run(given: &ArgMatches, root: &Path) -> Result<ExitCode, Error> {
    let Some((name, given)) = given.subcommand() else {
        return Err(Error::Refused("command: there is none".to_owned()));
    };
    if name == "begin" {
        return begin(root, text(given, "fixture"));
    }
    let set = Set::open(root, &path(given, "set"))?;
    match name {
        "status" => return status(&set, given),
        "scan" => return look_through(&set, &path(given, "folder")),
        "end" => return end(&set),
        "remove" => return let_go(&set, given),
        _ => set.current()?,
    }
    if name == "cases" {
        return frozen(&set, given);
    }
    let copy = Copy::new(&set, text(given, "copy"))?;
    match name {
        "make" => make(&copy, given),
        "seed" => seed(&copy, text(given, "seed")),
        "act" if text(given, "act") == "serve" => serve(&copy),
        "act" => {
            let words = ["parity:act", text(given, "act"), copy.name()];
            shown(&copy, &copy.run(Act::Write, &words, None)?)
        }
        "run" => app(&copy, given),
        "advance" => advance(&copy, text(given, "to")),
        "contract" => contract(&copy, given),
        "round" => probed(&copy, text(given, "probe")),
        "snapshot" => state(&copy, given),
        "reset" => copy.reset().map(|()| {
            println!("{}: reset", copy.name());
            ExitCode::SUCCESS
        }),
        _ => Err(Error::Refused(format!("command: there is no {name}"))),
    }
}

/// Removes the copy that is named, or records why it is left.
fn let_go(set: &Set, given: &ArgMatches) -> Result<ExitCode, Error> {
    let copy = Copy::new(set, text(given, "copy"))?;
    let done = remove(&copy, given.get_flag("stopped"));
    if let Err(Error::Refused(fact)) = &done
        && copy.folder.symlink_metadata().is_ok()
    {
        copy.left(fact)?;
    }
    done
}

/// Makes a set.
fn begin(root: &Path, name: &str) -> Result<ExitCode, Error> {
    let fixture = Fixture::named(name)?;
    let app = fixture.app(root)?;
    let mut faults = fixture.faults(&app);
    let altered = fixture.altered(&app);
    faults.extend(altered.iter().map(|path| format!("{path} is another")));
    if !faults.is_empty() {
        return Err(Error::Refused(format!("fixture: {}", faults.join("; "))));
    }
    let set = Set::begin(root, &fixture)?;
    // Printed first, so that a set whose build fails can be ended.
    println!("{}", set.path.display());
    build::build(&set)?;
    Ok(ExitCode::SUCCESS)
}

/// Makes a copy.
fn make(copy: &Copy<'_>, given: &ArgMatches) -> Result<ExitCode, Error> {
    let start = match text(given, "start") {
        "seeded" => Start::Seeded,
        "users" => Start::Users,
        _ => Start::Migrated,
    };
    let moment = copy.set.fixture.start;
    let clock = if text(given, "clock") == "running" {
        copy::behind(moment)?
    } else {
        Clock::Stopped(moment.to_string())
    };
    let halt = given.get_one::<String>("halt");
    let halt = halt.and_then(|word| HALTS.iter().find(|(name, _)| name == word));
    let made = copy.make(start, clock, halt.map(|(_, halt)| *halt))?;
    let word = match made {
        Made::Ready => "ready",
        Made::Halted => "halted",
    };
    println!("{}: {word}", copy.name());
    Ok(ExitCode::SUCCESS)
}

/// Says what each copy is, or the one that is named.
fn status(set: &Set, given: &ArgMatches) -> Result<ExitCode, Error> {
    let names = match given.get_one::<String>("copy") {
        Some(name) => vec![name.clone()],
        None => set.copies()?,
    };
    let mut code = ExitCode::SUCCESS;
    if let Err(Error::Refused(fact)) = set.current() {
        println!("the set: {fact}");
        code = ExitCode::from(2);
    }
    for name in names {
        let copy = Copy::new(set, &name)?;
        let about = copy.record().map(|record| {
            let clock = match record.clock {
                Clock::Stopped(moment) => format!("stopped at {moment}"),
                Clock::Behind(_) => "running".to_owned(),
            };
            format!("{:?}, {:?}, {clock}", record.stage, record.start).to_lowercase()
        });
        let word = match copy.judged(Act::Remove) {
            Ok(Verdict::Owned(_)) => "every fact due: ok".to_owned(),
            Ok(Verdict::Adopt { .. }) => "its container is not recorded, and is its own".to_owned(),
            Ok(Verdict::Bare) => "no container".to_owned(),
            Ok(Verdict::Absent) => "its container is gone".to_owned(),
            Err(Error::Refused(fact)) => {
                code = ExitCode::from(2);
                format!("refused: {fact}")
            }
            Err(error) => return Err(error),
        };
        match about {
            Ok(about) => println!("{name}: {about}; {word}"),
            Err(_) => println!("{name}: {word}"),
        }
    }
    Ok(code)
}

/// Runs one seed of the fixture's.
fn seed(copy: &Copy<'_>, name: &str) -> Result<ExitCode, Error> {
    if !copy.set.fixture.seeds.iter().any(|seed| seed.name == name) {
        return Err(Error::Refused("seed: the fixture has none such".to_owned()));
    }
    shown(copy, &copy.run(Act::Write, &["db:seed", name], None)?)
}

/// Runs one of the app's commands, if the fixture allows it.
fn app(copy: &Copy<'_>, given: &ArgMatches) -> Result<ExitCode, Error> {
    let words: Vec<&str> = given
        .get_many::<String>("words")
        .unwrap_or_default()
        .map(String::as_str)
        .collect();
    let is_known = |word: &&str| copy.set.fixture.commands.iter().any(|one| one == word);
    let is_whole = match words.as_slice() {
        ["jobs:run", job] => !job.starts_with('-'),
        ["jobs:run", job, "--for", moment] => {
            !job.starts_with('-') && moment.parse::<Timestamp>().is_ok()
        }
        ["queue:work", "--stop-when-empty"] => true,
        _ => false,
    };
    if !is_whole || !words.first().is_some_and(is_known) {
        return Err(Error::Refused(
            "command: it is not one the fixture allows".to_owned(),
        ));
    }
    shown(copy, &copy.run(Act::Write, &words, None)?)
}

/// Moves a copy's clock on.
fn advance(copy: &Copy<'_>, to: &str) -> Result<ExitCode, Error> {
    let moment = to
        .parse()
        .map_err(|_| Error::Refused(format!("clock: `{to}` is no moment")))?;
    copy.advance(moment)?;
    println!("{}: it is {moment} there", copy.name());
    Ok(ExitCode::SUCCESS)
}

/// Runs one case of the contract `testing`. The words of a wrong expectation are Laravel's
/// own, as far as its first empty line: an answer's text comes after it.
fn contract(copy: &Copy<'_>, given: &ArgMatches) -> Result<ExitCode, Error> {
    let expects = if given.get_flag("wrong") {
        "wrong"
    } else {
        "right"
    };
    let words = ["parity:contract", text(given, "case"), expects];
    let ran = copy.run(Act::Write, &words, None)?;
    if ran.is_done {
        return shown(copy, &ran);
    }
    let after = ran
        .log
        .lines()
        .skip_while(|line| !line.contains("panicked at"));
    let why: Vec<&str> = after
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .collect();
    let why = if why.is_empty() {
        "the app failed, and no expectation did".to_owned()
    } else {
        why.join("\n")
    };
    say(copy, &why)?;
    Ok(ExitCode::FAILURE)
}

/// Serves the app, asks it the time twice, and stops it.
fn serve(copy: &Copy<'_>) -> Result<ExitCode, Error> {
    copy.owned(Act::Write)?;
    let port = copy::free_port()?;
    let socket = copy.folder.join("tmp/clock.sock");
    if socket.symlink_metadata().is_ok() {
        fs::remove_file(&socket).map_err(Error::io("remove", &socket))?;
    }
    let mut settings = copy.settings("UTC")?;
    let own = [
        ("SERVER_HOST", "127.0.0.1".to_owned()),
        ("SERVER_PORT", port.to_string()),
        ("APP_URL", format!("http://127.0.0.1:{port}")),
        ("SCENARIO_CLOCK", socket.display().to_string()),
    ];
    settings.extend(own.map(|(name, value)| (name.to_owned(), value)));
    let program = copy.set.program();
    let mut command = process::command(&program, &settings, &copy.folder.join("app"));
    command.stderr(Stdio::null());
    let mut child = copy.spawned(command, &copy.new_log("server")?)?;
    let is_up = process::until(SERVED, || asked(&socket, "now").is_some());
    let first = asked(&socket, "now");
    if is_up {
        thread::sleep(APART);
    }
    let (second, zone) = (asked(&socket, "now"), asked(&socket, "zone"));
    copy.halt(&mut child)?;
    let (Some(first), Some(second), Some(zone)) = (first, second, zone) else {
        return Err(Error::Failed("the server did not answer".to_owned()));
    };
    println!("server: {first}, and three seconds later {second}; zone {zone}");
    Ok(ExitCode::SUCCESS)
}

/// What the clock at `socket` answers to `word`.
fn asked(socket: &Path, word: &str) -> Option<String> {
    let mut stream = UnixStream::connect(socket).ok()?;
    stream.set_read_timeout(Some(SERVED)).ok()?;
    writeln!(stream, "{word}").ok()?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).ok()?;
    Some(line.trim().to_owned())
}

/// Runs a browser probe.
fn probed(copy: &Copy<'_>, id: &str) -> Result<ExitCode, Error> {
    let probe = Probe::named(id)?;
    let told = round::run(copy, probe)?;
    let is_told = told.said.is_empty() || say(copy, &told.said)?;
    for fault in &told.faults {
        say(copy, &format!("{id}: {fault}"))?;
    }
    if !is_told || !told.faults.is_empty() {
        return Ok(ExitCode::FAILURE);
    }
    println!("{id}: held");
    Ok(ExitCode::SUCCESS)
}

/// Runs the frozen cases, and says of each what came of it.
fn frozen(set: &Set, given: &ArgMatches) -> Result<ExitCode, Error> {
    let folder = cases::run(
        set,
        &Asked {
            out: path(given, "out"),
            is_control: given.get_flag("control"),
            after: given.get_one::<PathBuf>("after").cloned(),
        },
    )?;
    let results = Results::read(&folder)?;
    print!("{results}");
    Ok(if results.is_passed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Writes a copy's state to a new file, and compares it with the starting one when asked.
fn state(copy: &Copy<'_>, given: &ArgMatches) -> Result<ExitCode, Error> {
    copy.owned(Act::Write)?;
    let lines = copy.ask(snapshot::QUESTIONS)?;
    let app = copy.folder.join("app");
    let set = copy.set;
    record::held(&app, set.owner)?;
    let files = snapshot::stored(&app)?;
    let state = Snapshot::new(&set.fixture, &fixture::inputs(), &lines, files)?;
    let text = state.text()?;
    if let Some(what) = scan::found(&text, &secrets(set)?) {
        return Err(Error::Failed(format!(
            "the state holds {what}, and is not kept"
        )));
    }
    let out = path(given, "out");
    output::write(&out, &text, Reader::Owner, &set.root)?;
    if given.get_one::<String>("against").is_none() {
        println!("{}: {}", copy.name(), out.display());
        return Ok(ExitCode::SUCCESS);
    }
    let start: Snapshot = serde_json::from_str(fixture::START)
        .map_err(|error| Error::Failed(format!("the starting state cannot be read: {error}")))?;
    let found = start.differences(&state);
    if found.is_empty() {
        println!(
            "{}: the starting state, sha256:{}",
            copy.name(),
            fixture::digest()
        );
        return Ok(ExitCode::SUCCESS);
    }
    for one in found {
        println!("{}: {one}", copy.name());
    }
    Ok(ExitCode::FAILURE)
}

/// Removes a copy.
fn remove(copy: &Copy<'_>, is_stopped: bool) -> Result<ExitCode, Error> {
    let act = if is_stopped {
        Act::RemoveStopped
    } else {
        Act::Remove
    };
    let word = match copy.remove(act)? {
        Gone::Removed => "removed",
        Gone::Bare => "no container was made; its folder is removed",
        Gone::Absent => "absent: its container was gone; its folder is removed",
    };
    println!("{}: {word}", copy.name());
    Ok(ExitCode::SUCCESS)
}

/// Looks through every file of `folder` for what may not be kept.
fn look_through(set: &Set, folder: &Path) -> Result<ExitCode, Error> {
    let secrets = secrets(set)?;
    let mut folders = vec![folder.to_path_buf()];
    let (mut count, mut code) = (0_usize, ExitCode::SUCCESS);
    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(&at).map_err(Error::io("read", &at))? {
            let entry = entry.map_err(Error::io("read", &at))?;
            let (path, kind) = (entry.path(), entry.file_type());
            let kind = kind.map_err(Error::io("read", &path))?;
            if kind.is_dir() {
                folders.push(path);
                continue;
            }
            if !kind.is_file() {
                println!("{}: a link, or no file", path.display());
                code = ExitCode::FAILURE;
                continue;
            }
            let bytes = fs::read(&path).map_err(Error::io("read", &path))?;
            count += 1;
            let text = String::from_utf8_lossy(&bytes);
            let text = if entry.file_name() == results::RUN {
                scan::known(&text, &set.fixture.commit)
            } else {
                text.into_owned()
            };
            if let Some(what) = scan::found(&text, &secrets) {
                println!("{}: {what}", path.display());
                code = ExitCode::FAILURE;
            }
        }
    }
    println!("{count} files, {} private values looked for", secrets.len());
    Ok(code)
}

/// Removes every copy and the set's folder. Each copy is looked at first, and when one may
/// not be removed, or a program of the build still runs, none is.
fn end(set: &Set) -> Result<ExitCode, Error> {
    if set.is_building()? {
        return Err(Error::Refused(
            "build: a program of it still runs".to_owned(),
        ));
    }
    let copies: Result<Vec<Copy<'_>>, Error> = set
        .copies()?
        .iter()
        .map(|name| Copy::new(set, name))
        .collect();
    let copies = copies?;
    let mut refused = Vec::new();
    for copy in &copies {
        if let Err(error) = copy.judged(Act::Remove) {
            let Error::Refused(fact) = error else {
                return Err(error);
            };
            copy.left(&fact)?;
            refused.push(format!("{}: {fact}", copy.name()));
        }
    }
    if !refused.is_empty() {
        return Err(Error::Refused(refused.join("; ")));
    }
    for copy in &copies {
        remove(copy, /* is_stopped */ false)?;
    }
    record::held(&set.path, set.owner)?;
    // The build first, which takes the time: what says whose the set is goes with the rest.
    let base = set.path.join("base");
    if base.symlink_metadata().is_ok() {
        record::held(&base, set.owner)?;
        fs::remove_dir_all(&base).map_err(Error::io("remove", &base))?;
    }
    fs::remove_dir_all(&set.path).map_err(Error::io("remove", &set.path))?;
    let is_there = set.path.symlink_metadata().is_ok();
    set.note(
        "",
        "the set's folder",
        &serde_json::json!({ "is_there": is_there }),
    )?;
    println!("ended: {} copies", copies.len());
    Ok(ExitCode::SUCCESS)
}

/// Prints what a command of the app said and mailed, and gives its exit code. Words that were
/// withheld are no success.
fn shown(copy: &Copy<'_>, ran: &Ran) -> Result<ExitCode, Error> {
    // The app's console speaks on the log's stream, in lines of its own: a line of the log is
    // JSON, and is not told.
    let is_word = |line: &&str| !line.trim().is_empty() && !line.starts_with('{');
    let words = ran.log.lines().filter(is_word).map(str::to_owned);
    let mails = ran.mails.iter().map(ToString::to_string);
    let said = Some(ran.said.trim_end().to_owned()).filter(|said| !said.trim().is_empty());
    let all: Vec<String> = said.into_iter().chain(mails).chain(words).collect();
    let mut is_told = true;
    for text in &all {
        is_told &= say(copy, text)?;
    }
    if !ran.is_done && all.is_empty() {
        println!("it failed, and said nothing");
    }
    Ok(if ran.is_done && is_told {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Prints `text`, or that it was withheld, and says whether it was told. Nothing is printed,
/// and it is an error, when a private value it must be held to cannot be read.
fn say(copy: &Copy<'_>, text: &str) -> Result<bool, Error> {
    let secrets = secrets(copy.set)
        .map_err(|error| Error::Failed(format!("its words are withheld: {error}")))?;
    let what = scan::found(text, &secrets);
    match what {
        None => println!("{text}"),
        Some(what) => println!("withheld: it holds {what}"),
    }
    Ok(what.is_none())
}

/// Each private value of the set. One that cannot be read is a refusal: it would not be
/// looked for, and nothing would say so.
fn secrets(set: &Set) -> Result<Vec<String>, Error> {
    let mut all = Vec::new();
    for name in set.copies()? {
        all.extend(Copy::new(set, &name)?.secrets()?);
    }
    Ok(all)
}

/// The word given for `name`, which the command line requires.
fn text<'given>(given: &'given ArgMatches, name: &str) -> &'given str {
    given.get_one::<String>(name).map_or("", String::as_str)
}

/// The path given for `name`, which the command line requires.
fn path(given: &ArgMatches, name: &str) -> PathBuf {
    given.get_one::<PathBuf>(name).cloned().unwrap_or_default()
}
