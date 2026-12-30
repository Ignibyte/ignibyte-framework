//! A copy: made step by step, used, reset and removed.
//!
//! Each act that writes looks at the copy anew and asks [`owned::judge`], and the record is
//! written before the act and after it.

use std::fs;
use std::net::TcpListener;
use std::path::Path;
use std::path::PathBuf;
use std::process::Child;
use std::process::Command;
use std::process::Stdio;
use std::time::Duration;

use jiff::Timestamp;
use serde_json::json;

use crate::error::Error;
use crate::trial::build;
use crate::trial::fixture::START_SH;
use crate::trial::instance;
use crate::trial::mail;
use crate::trial::mail::Mail;
use crate::trial::owned;
use crate::trial::owned::Act;
use crate::trial::owned::Clock;
use crate::trial::owned::Docker;
use crate::trial::owned::Labeled;
use crate::trial::owned::Owned;
use crate::trial::owned::Place;
use crate::trial::owned::Process;
use crate::trial::owned::Record;
use crate::trial::owned::Seen;
use crate::trial::owned::Stage;
use crate::trial::owned::Start;
use crate::trial::owned::Verdict;
use crate::trial::process;
use crate::trial::process::Settings;
use crate::trial::process::Signal;
use crate::trial::record;
use crate::trial::set::Set;
use crate::trial::text;

/// The most copies a set has at once.
const MOST: usize = 3;

/// The folders a copy has from its beginning.
const FOLDERS: [&str; 6] = ["home", "init", "logs", "secret", "sock", "tmp"];

/// The one line of `/etc/passwd` in a copy's container, made for it.
const PASSWD: &str = "postgres:x:1000:1000::/var/lib/postgresql:/bin/bash\n";

/// How the name of a process's log ends.
const LOG: &str = ".out";

/// Node, which runs a probe.
pub(super) const NODE: &str = "/usr/local/bin/node";

/// How long a command of the app has.
const COMMAND: Duration = Duration::from_secs(120);

/// How long a process has to end after it was asked to.
const ENDING: Duration = Duration::from_secs(10);

/// How long a connection has to go once the processes are gone.
const LEAVING: Duration = Duration::from_secs(5);

/// Where a making is cut short, for a check of what is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Halt {
    /// Once docker made the container, before the record has its id.
    Creating,
    /// Once this stage is recorded.
    At(Stage),
}

/// Whether what a copy starts from was made whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Made {
    /// It was, and may be used.
    Ready,
    /// It was cut short, as asked.
    Halted,
}

/// How a copy went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Gone {
    /// Its container was removed, and is shown to be gone.
    Removed,
    /// Docker had made none.
    Bare,
    /// Its container was gone already, by no act of ours.
    Absent,
}

/// What a command of the app did.
#[derive(Debug)]
pub(super) struct Ran {
    /// Whether it ended well.
    pub(super) is_done: bool,
    /// What it printed.
    pub(super) said: String,
    /// What it logged, which may hold a mail.
    pub(super) log: String,
    /// Its mails, with none of their text.
    pub(super) mails: Vec<Mail>,
}

/// One step of a making.
type Step<'set> = fn(&Copy<'set>) -> Result<(), Error>;

/// One copy of a set.
#[derive(Debug)]
pub(super) struct Copy<'set> {
    /// Its set.
    pub(super) set: &'set Set,
    /// Where it must be.
    place: Place,
    /// Its folder.
    pub(super) folder: PathBuf,
}

impl<'set> Copy<'set> {
    /// The copy `name` of `set`, which may not be there yet.
    pub(super) fn new(set: &'set Set, name: &str) -> Result<Self, Error> {
        if !owned::is_copy(name) {
            return Err(Error::Refused(
                "copy: a name is one to eight letters".to_owned(),
            ));
        }
        let folder = set.path.join("copies").join(name);
        let place = Place {
            set: set.id.clone(),
            copy: name.to_owned(),
            folder: folder.display().to_string(),
        };
        Ok(Self { set, place, folder })
    }

    /// Its name.
    pub(super) fn name(&self) -> &str {
        &self.place.copy
    }

    /// Its instance.
    pub(super) fn instance(&self) -> instance::Of<'set> {
        instance::Of::new(self.set, self.folder.clone())
    }

    /// Its record, once its folder is held to be ours.
    pub(super) fn record(&self) -> Result<Record, Error> {
        record::read(&self.folder, self.set.owner)
    }

    /// Writes its record with `change` made to it.
    fn write(&self, change: impl FnOnce(&mut Record)) -> Result<(), Error> {
        let mut record = self.record()?;
        change(&mut record);
        record::write(&self.folder, &record)
    }

    // --- whose it is

    /// Looks at it, and says whether `act` may be done.
    pub(super) fn judged(&self, act: Act) -> Result<Verdict, Error> {
        let record = self.record()?;
        let seen = self.seen(&record)?;
        owned::judge(&self.place, &record, &seen, act)
            .map_err(|fault| Error::Refused(fault.to_string()))
    }

    /// The proof that `act` may be done to its container, which the act uses up.
    pub(super) fn owned(&self, act: Act) -> Result<Owned, Error> {
        match self.judged(act)? {
            Verdict::Owned(target) => Ok(target),
            Verdict::Adopt { .. } | Verdict::Bare => {
                Err(Error::Refused("stage: its making was cut short".to_owned()))
            }
            Verdict::Absent => Err(Error::Refused(
                "container: docker does not know it".to_owned(),
            )),
        }
    }

    /// What is seen of it now. Its instance is asked only when docker's own facts are the
    /// copy's, so that no other container is ever entered.
    fn seen(&self, record: &Record) -> Result<Seen, Error> {
        // The logs come first: a client of docker's that ends just after has made its
        // container, and the label finds it.
        let there = |all: &[Process]| all.iter().filter(|one| process::is_there(one)).count();
        let watched = there(&record.watched);
        let running = there(&record.processes) + watched;
        let every = record.processes.iter().chain(&record.watched);
        let known: Vec<&Process> = every.filter(|one| process::is_there(one)).collect();
        let is_known = |log: &String| known.iter().any(|one| one.log == *log);
        let logs = self.folder.join("logs");
        let strangers = record::held_logs(&logs, LOG, self.set.owner)?
            .iter()
            .filter(|log| !is_known(log))
            .count();
        let instance = self.instance();
        let docker = match &record.id {
            Some(id) => instance.inspect(id)?,
            None => Docker::Silent,
        };
        let labeled = if record.id.is_none() || docker == Docker::Unknown {
            instance.labeled(&record.label)?
        } else {
            Labeled::Unasked
        };
        let mut live = None;
        if let (Docker::Found(one), Some(id)) = (&docker, &record.id)
            && one.status == "running"
            && owned::is_contained(&self.place, record, one)
        {
            // One that has just ended may be connected a moment longer.
            process::until(LEAVING, || {
                live = instance.live(id, &record.database, &record.label).ok();
                live.as_ref()
                    .is_none_or(|live| live.others == 0 && (live.labeled == 0 || running > 0))
            });
        }
        Ok(Seen {
            cid: instance.cid()?,
            docker,
            labeled,
            live,
            journal: self.set.journal(self.name())?,
            running: instance::count(running),
            watched: instance::count(watched),
            strangers: instance::count(strangers),
        })
    }

    // --- making it

    /// Makes it, from `start` and with `clock`, as far as `halt` says.
    pub(super) fn make(
        &self,
        start: Start,
        clock: Clock,
        halt: Option<Halt>,
    ) -> Result<Made, Error> {
        if self.folder.symlink_metadata().is_ok() {
            return Err(Error::Refused("copy: it is there already".to_owned()));
        }
        if self.set.copies()?.len() >= MOST {
            return Err(Error::Refused(format!("copy: {MOST} are there already")));
        }
        self.begin(start, clock)?;
        if halt == Some(Halt::At(Stage::Intended)) {
            return Ok(Made::Halted);
        }
        let label = self.record()?.label;
        let log = self.new_log("docker")?;
        let id = self.instance().create(&self.place, &label, &log)?;
        if halt == Some(Halt::Creating) {
            return Ok(Made::Halted);
        }
        match self.judged(Act::Make)? {
            Verdict::Adopt { id: found, made } if found == id => self.adopt(&found, &made)?,
            _ => return Err(Error::Refused("container id".to_owned())),
        }
        let steps: [(Stage, Step<'set>); 5] = [
            (Stage::Started, Self::start),
            (Stage::Named, Self::name_it),
            (Stage::Migrated, Self::migrate),
            (Stage::Users, Self::add_users),
            (Stage::Seeded, Self::seed_all),
        ];
        let last = match start {
            Start::Migrated => Stage::Migrated,
            Start::Users => Stage::Users,
            Start::Seeded => Stage::Seeded,
        };
        if halt == Some(Halt::At(Stage::Created)) {
            return Ok(Made::Halted);
        }
        for (stage, step) in steps {
            if stage > last {
                break;
            }
            step(self)?;
            // An instance's start is recorded with its stage, in one write.
            if stage != Stage::Started {
                self.reached(stage)?;
            }
            if halt == Some(Halt::At(stage)) {
                return Ok(Made::Halted);
            }
        }
        self.owned(Act::Make)?;
        self.reached(Stage::Ready)?;
        Ok(Made::Ready)
    }

    /// Makes its folders, its secrets and its record, all beside the copies, and moves them
    /// there whole.
    fn begin(&self, start: Start, clock: Clock) -> Result<(), Error> {
        let aside = self.set.aside()?;
        record::folder(&aside)?;
        for name in FOLDERS {
            record::folder(&aside.join(name))?;
        }
        let keep = |name: &str, text: &str| record::file(&aside.join(name), text.as_bytes());
        let database = self.place.database();
        let password = text::random_hex(24)?;
        let line = format!("*:*:*:{database}:{password}\n");
        keep("init/start.sh", START_SH)?;
        keep("init/passwd", PASSWD)?;
        keep("secret/password", &line)?;
        let key = format!("base64:{}", text::base64(&text::random(32)?));
        keep("secret/key", &key)?;
        for user in &self.set.fixture.users {
            keep(&format!("secret/{}", user.name), &text::random_hex(16)?)?;
        }
        let label = text::random_hex(16)?;
        let record = Record {
            set: self.set.id.clone(),
            copy: self.name().to_owned(),
            start,
            clock,
            stage: Stage::Intended,
            label: label.clone(),
            intended: Timestamp::now().to_string(),
            image: owned::IMAGE.to_owned(),
            memory: owned::MEMORY,
            comment: self.place.comment(),
            database,
            id: None,
            made: None,
            started: None,
            instance: None,
            processes: Vec::new(),
            watched: Vec::new(),
        };
        record::write(&aside, &record)?;
        self.note("intended", &json!({ "label": label }))?;
        fs::rename(&aside, &self.folder).map_err(Error::io("move", &self.folder))
    }

    /// Records that `stage` was reached.
    fn reached(&self, stage: Stage) -> Result<(), Error> {
        self.write(|record| record.stage = stage)?;
        self.note("stage", &json!({ "stage": stage }))
    }

    /// Adds a line about it to what outlives the set.
    fn note(&self, what: &str, more: &serde_json::Value) -> Result<(), Error> {
        self.set.note(self.name(), what, more)
    }

    /// Records that its container is `id`, which docker made for it at the time `made`.
    fn adopt(&self, id: &str, made: &str) -> Result<(), Error> {
        record::file(&self.folder.join("cid"), id.as_bytes())?;
        self.write(|record| {
            record.id = Some(id.to_owned());
            record.made = Some(made.to_owned());
            record.stage = Stage::Created;
        })?;
        self.note("created", &json!({ "id": id }))
    }

    /// Starts its instance, and records which it is.
    fn start(&self) -> Result<(), Error> {
        let target = self.owned(Act::Make)?;
        let instance = self.instance();
        instance.start(target.id())?;
        self.began(target.id())?;
        instance.answers(target.id())?;
        let which = instance.identity()?;
        self.write(|record| {
            record.instance = Some(which);
            record.stage = Stage::Started;
        })?;
        self.note("stage", &json!({ "stage": Stage::Started }))
    }

    /// Records when its container `id` started, as docker says it.
    fn began(&self, id: &str) -> Result<(), Error> {
        let started = self.instance().started(id)?;
        self.write(|record| record.started = Some(started))
    }

    /// Makes its role and its database, which says whose it is.
    fn name_it(&self) -> Result<(), Error> {
        self.owned(Act::Make)?;
        let (name, comment) = (self.place.database(), self.place.comment());
        let password = self.password()?;
        let version = self.instance().sql(
            "postgres",
            "SHOW server_version; SELECT datcollate FROM pg_database WHERE datname = 'postgres';",
        )?;
        let fixture = &self.set.fixture;
        let expected = [fixture.postgres.as_str(), fixture.locale.as_str()];
        let found: Vec<&str> = version.lines().collect();
        let is_same = found.len() == expected.len()
            && found
                .iter()
                .zip(expected)
                .all(|(found, expected)| found.split(' ').next() == Some(expected));
        if !is_same {
            return Err(Error::Failed(
                "the instance has another version or locale than the fixture".to_owned(),
            ));
        }
        let statements = format!(
            "CREATE ROLE {name} LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE PASSWORD '{password}';\n\
             CREATE DATABASE {name} OWNER {name};\n\
             REVOKE CONNECT, TEMPORARY ON DATABASE {name} FROM PUBLIC;\n\
             COMMENT ON DATABASE {name} IS '{comment}';\n"
        );
        self.instance().sql("postgres", &statements).map(|_| ())
    }

    /// Sets out its own tree, runs the migrations, twice, and settles the row the database
    /// gave the host's time.
    fn migrate(&self) -> Result<(), Error> {
        self.owned(Act::Make)?;
        let app = self.folder.join("app");
        let passing = self.folder.join("tmp/tree");
        record::folder(&passing)?;
        build::tree(self.set, &passing)?;
        fs::rename(passing.join("trial"), &app).map_err(Error::io("move", &app))?;
        fs::remove_dir_all(&passing).map_err(Error::io("remove", &passing))?;
        let tests = app.join("tests");
        fs::remove_dir_all(&tests).map_err(Error::io("remove", &tests))?;
        let style = self.set.path.join("base/trial/public/build");
        copied(&style, &app.join("public/build"))?;
        let expected = self.set.fixture.migrations.len().to_string();
        let count = "SELECT count(*) FROM migrations;";
        for turn in ["first", "second"] {
            self.must(Act::Make, &["migrate", "--force"], None)?;
            if self.ask(count)?.trim() != expected {
                return Err(Error::Failed(format!(
                    "the {turn} run did not leave {expected} migrations"
                )));
            }
        }
        self.owned(Act::Make)?;
        let settle = &self.set.fixture.settle;
        let start = self.set.fixture.start;
        let columns: Vec<String> = settle
            .columns
            .iter()
            .map(|column| format!("{column} = '{start}'"))
            .collect();
        self.ask(&format!(
            "UPDATE {} SET {} WHERE id = 1;",
            settle.table,
            columns.join(", ")
        ))
        .map(|_| ())
    }

    /// Makes the fixture's users.
    fn add_users(&self) -> Result<(), Error> {
        for user in &self.set.fixture.users {
            let password = self.secret(&user.name)?;
            let mut words = vec!["user:create", &user.email, "--name", &user.name];
            words.extend(user.role.iter().flat_map(|role| ["--role", role.as_str()]));
            self.must(Act::Make, &words, Some(&password))?;
        }
        Ok(())
    }

    /// Runs the fixture's seeds, each of which must leave its rows.
    fn seed_all(&self) -> Result<(), Error> {
        for seed in &self.set.fixture.seeds {
            self.must(Act::Make, &["db:seed", &seed.name], None)?;
            let count = self.ask(&format!("SELECT count(*) FROM {};", seed.table))?;
            if count.trim() != seed.rows.to_string() {
                return Err(Error::Failed(format!(
                    "the seed {} left {} rows, and not {}",
                    seed.name,
                    count.trim(),
                    seed.rows
                )));
            }
        }
        Ok(())
    }

    // --- using it

    /// What `statements` answer in its database, as the instance's superuser.
    pub(super) fn ask(&self, statements: &str) -> Result<String, Error> {
        self.instance().sql(&self.place.database(), statements)
    }

    /// One of its secrets.
    pub(super) fn secret(&self, name: &str) -> Result<String, Error> {
        let path = self.folder.join("secret").join(name);
        Ok(record::text(&path, self.set.owner)?.trim().to_owned())
    }

    /// Its role's password.
    fn password(&self) -> Result<String, Error> {
        let line = self.secret("password")?;
        let password = line.rsplit_once(':').map(|(_, password)| password);
        password
            .map(str::to_owned)
            .ok_or_else(|| Error::Refused("password: it cannot be read".to_owned()))
    }

    /// Each value of it that no kept file may hold.
    pub(super) fn secrets(&self) -> Result<Vec<String>, Error> {
        let record = self.record()?;
        let mut all = vec![record.label, self.password()?, self.secret("key")?];
        for user in &self.set.fixture.users {
            all.push(self.secret(&user.name)?);
        }
        all.extend(record.id);
        all.extend(record.instance.map(|one| one.system));
        Ok(all)
    }

    /// The environment of a process of its app, in `zone`.
    pub(super) fn settings(&self, zone: &str) -> Result<Settings, Error> {
        record::held(&self.folder.join("app"), self.set.owner)?;
        let database = self.place.database();
        let password = self.password()?;
        // The folder's own path has no letter a query must write otherwise but the slash.
        let sock = self.folder.join("sock").display().to_string();
        let host = sock.replace('/', "%2F");
        let record = self.record()?;
        // Its connections say whose they are.
        let label = record.label;
        let url = format!(
            "postgres://{database}:{password}@localhost/{database}?host={host}&application_name={label}"
        );
        let clock = match record.clock {
            Clock::Stopped(moment) => format!("stopped:{moment}"),
            Clock::Behind(distance) => format!("behind:{distance}"),
        };
        let mut settings =
            process::settings(&self.folder.join("home"), &self.folder.join("tmp"), zone);
        let own = [
            ("APP_NAME", "Ignibyte Trial".to_owned()),
            ("APP_ENV", "local".to_owned()),
            ("APP_DEBUG", "false".to_owned()),
            ("APP_KEY", self.secret("key")?),
            (
                "APP_BASE_PATH",
                self.folder.join("app").display().to_string(),
            ),
            ("DB_CONNECTION", "postgres".to_owned()),
            ("DATABASE_URL", url),
            ("SESSION_DRIVER", "database".to_owned()),
            ("CACHE_STORE", "database".to_owned()),
            ("QUEUE_CONNECTION", "database".to_owned()),
            ("MAIL_MAILER", "log".to_owned()),
            ("LOG_CHANNEL", "stderr".to_owned()),
            ("LOG_LEVEL", "info".to_owned()),
            ("FILESYSTEM_DISK", "local".to_owned()),
            ("PARITY_CLOCK", clock),
        ];
        settings.extend(own.map(|(name, value)| (name.to_owned(), value)));
        Ok(settings)
    }

    /// Runs the app's command `words`, with `sent` on its standard input, once the copy is
    /// held to be ours for `act`.
    pub(super) fn run(&self, act: Act, words: &[&str], sent: Option<&str>) -> Result<Ran, Error> {
        self.owned(act)?;
        let mut settings = self.settings("UTC")?;
        // A mail is a line of the log, which is read as JSON.
        settings.insert("LOG_FORMAT".to_owned(), "json".to_owned());
        let mut command =
            process::command(&self.set.program(), &settings, &self.folder.join("app"));
        command.args(words).stdin(Stdio::piped());
        let (said, log) = (self.new_log("app")?, self.new_log("mail")?);
        command.stderr(record::log(&log, self.set.owner)?);
        let mut child = self.spawned(command, &said)?;
        let line = sent.map(|sent| format!("{sent}\n")).unwrap_or_default();
        let given = process::sent(&mut child, line.as_bytes());
        let status = process::ended(&mut child, COMMAND)?;
        self.halt(&mut child)?;
        let status =
            status.ok_or_else(|| Error::Failed("the app's command did not end".to_owned()))?;
        if status.success() {
            given.map_err(|error| {
                Error::Failed(format!("the app's command did not take its input: {error}"))
            })?;
        }
        let read = |path: &Path| record::text(path, self.set.owner);
        let log = read(&log)?;
        Ok(Ran {
            is_done: status.success(),
            said: read(&said)?,
            mails: mail::read(&log, &self.set.fixture.reminder),
            log,
        })
    }

    /// Runs a command of the app that must end well.
    fn must(&self, act: Act, words: &[&str], sent: Option<&str>) -> Result<(), Error> {
        if self.run(act, words, sent)?.is_done {
            return Ok(());
        }
        let word = words.first().unwrap_or(&"");
        Err(Error::Failed(format!(
            "the app's `{word}` failed: see the copy's logs"
        )))
    }

    /// A new log of it for a process, which `what` is the word for.
    pub(super) fn new_log(&self, what: &str) -> Result<PathBuf, Error> {
        let folder = self.folder.join("logs");
        record::held(&folder, self.set.owner)?;
        let many = fs::read_dir(&folder).map_err(Error::io("read", &folder))?;
        let path = folder.join(format!("{}-{what}{LOG}", many.count()));
        record::file(&path, b"")?;
        Ok(path)
    }

    /// Starts `command` for it, which writes to the new log `log`, and records the process.
    /// The log is locked first, so that the process is found by it if this program ends
    /// before the record has it.
    pub(super) fn spawned(&self, mut command: Command, log: &Path) -> Result<Child, Error> {
        let file = record::log(log, self.set.owner)?;
        file.try_lock()
            .map_err(|_| Error::Refused("process: its log is held".to_owned()))?;
        let child = command
            .stdout(file)
            .spawn()
            .map_err(Error::io("run", command.get_program()))?;
        // From here on the child alone holds the log.
        drop(command);
        let name = log.file_name().unwrap_or_default().display().to_string();
        // One that has ended already is no process to stop.
        if let Some(one) = process::look(child.id(), &name) {
            if !self.may_signal(&one)? {
                // It is never signaled, and it is waited for before the copy goes.
                self.write(|record| record.watched.push(one))?;
                return Err(Error::Failed(
                    "a process is not the one that was started".to_owned(),
                ));
            }
            self.write(|record| record.processes.push(one))?;
        }
        Ok(child)
    }

    /// Whether `one`, a process of ours or a child of one, may ever be signaled: it runs in
    /// the copy's folder, and it is the set's program, node, the shell a server is started
    /// with, or the browser.
    fn may_signal(&self, one: &Process) -> Result<bool, Error> {
        let real = |path: &str| fs::canonicalize(path).map_err(Error::io("read", path));
        let program = Path::new(&one.program);
        let is_ours = program == self.set.program()
            || program == real(NODE)?
            || program == real("/bin/sh")?
            || program.starts_with(browsers()?);
        Ok(is_ours && Path::new(&one.folder).starts_with(&self.folder))
    }

    /// Records what the recorded processes have started since, child by child, and what one
    /// has become since it was recorded.
    pub(super) fn known(&self) -> Result<(), Error> {
        let record = self.record()?;
        let before = [record.processes.as_slice(), &record.watched].concat();
        let (processes, watched) = process::sorted(&before, |one| self.may_signal(one))?;
        // One whose parent ended first stays, by the record it has already.
        if (&processes, &watched) == (&record.processes, &record.watched) {
            return Ok(());
        }
        self.write(|record| (record.processes, record.watched) = (processes, watched))
    }

    /// Stops `child`, if it still runs, and what it started.
    pub(super) fn halt(&self, child: &mut Child) -> Result<(), Error> {
        self.known()?;
        if process::ended(child, Duration::ZERO)?.is_none() {
            self.judged(Act::Signal)?;
            let ours = self.record()?.processes;
            if let Some(one) = ours.iter().find(|one| one.pid == child.id()) {
                process::send(one, Signal::Term)?;
            }
            // Waited for here, since one that ended is there until its parent has asked.
            process::ended(child, ENDING)?;
        }
        self.quiet()?;
        process::ended(child, ENDING).map(|_| ())
    }

    /// Stops each recorded process that still runs, and leaves none in the record. Each is
    /// stopped only while it is the one recorded, and the copy is ours. One that may not be
    /// signaled is waited for.
    fn quiet(&self) -> Result<(), Error> {
        self.known()?;
        let record = self.record()?;
        for one in &record.processes {
            for signal in [Signal::Term, Signal::Kill] {
                if process::is_gone(one, Duration::ZERO) {
                    break;
                }
                self.judged(Act::Signal)?;
                process::send(one, signal)?;
                process::is_gone(one, ENDING);
            }
        }
        let mut all = record.processes.iter().chain(&record.watched);
        if !all.all(|one| process::is_gone(one, ENDING)) {
            return Err(Error::Failed("a process does not end".to_owned()));
        }
        self.write(|record| {
            record.processes.clear();
            record.watched.clear();
        })
    }

    /// Moves its clock to `moment`, which is later than the one it has.
    pub(super) fn advance(&self, moment: Timestamp) -> Result<(), Error> {
        self.owned(Act::Write)?;
        let now = self.now()?;
        if moment <= now {
            return Err(Error::Refused(format!("clock: it is {now} there already")));
        }
        let clock = match self.record()?.clock {
            Clock::Stopped(_) => Clock::Stopped(moment.to_string()),
            Clock::Behind(_) => behind(moment)?,
        };
        self.write(|record| record.clock = clock)
    }

    /// The time it is there.
    pub(super) fn now(&self) -> Result<Timestamp, Error> {
        let unread = |error| Error::Refused(format!("record: its clock cannot be read: {error}"));
        match self.record()?.clock {
            Clock::Stopped(moment) => moment.parse().map_err(unread),
            Clock::Behind(distance) => {
                let now = Timestamp::now().as_millisecond();
                Timestamp::from_millisecond(now.saturating_sub(distance)).map_err(unread)
            }
        }
    }

    // --- letting it go

    /// Removes it, and makes it anew from the same start.
    pub(super) fn reset(&self) -> Result<(), Error> {
        self.owned(Act::Write)?;
        let record = self.record()?;
        let clock = match record.clock {
            Clock::Stopped(_) => Clock::Stopped(self.set.fixture.start.to_string()),
            Clock::Behind(_) => behind(self.set.fixture.start)?,
        };
        self.remove(Act::Remove)?;
        self.make(record.start, clock, None).map(|_| ())
    }

    /// Removes its processes, its container and its folder, each once it is held to be ours.
    pub(super) fn remove(&self, act: Act) -> Result<Gone, Error> {
        let mut verdict = self.judged(act)?;
        if let Verdict::Adopt { id, made } = &verdict {
            self.adopt(id, made)?;
            verdict = self.judged(act)?;
        }
        self.quiet()?;
        let gone = match verdict {
            Verdict::Bare => Gone::Bare,
            Verdict::Absent => Gone::Absent,
            Verdict::Adopt { .. } => {
                return Err(Error::Refused("container id".to_owned()));
            }
            Verdict::Owned(_) => {
                let instance = self.instance();
                let mut target = self.owned(act)?;
                if target.is_running() {
                    // One started just before a kill: what is stopped now is what is removed.
                    if self.record()?.started.is_none() {
                        self.began(target.id())?;
                    }
                    instance.stop(target)?;
                    target = self.owned(Act::RemoveStopped)?;
                }
                let id = target.id().to_owned();
                instance.remove(target)?;
                self.note("removed", &json!({ "id": id, "docker_knows_it": false }))?;
                Gone::Removed
            }
        };
        match gone {
            Gone::Bare => self.note("no container was made", &json!({}))?,
            Gone::Absent => self.note("absent", &json!({ "id": self.record()?.id }))?,
            Gone::Removed => {}
        }
        // By its own path, held once more, and out of the copies whole; a link in it is
        // removed and not followed.
        record::held(&self.folder, self.set.owner)?;
        let aside = self.set.aside()?;
        fs::rename(&self.folder, &aside).map_err(Error::io("move", &self.folder))?;
        fs::remove_dir_all(&aside).map_err(Error::io("remove", &aside))?;
        let is_there = [&self.folder, &aside].map(|one| one.symlink_metadata().is_ok());
        let is_there = is_there.contains(&true);
        self.note("folder", &json!({ "is_there": is_there }))?;
        Ok(gone)
    }

    /// Records that it is left as it is, with why and all that is known to find it by.
    pub(super) fn left(&self, why: &str) -> Result<(), Error> {
        // Nothing is read of a folder that is not ours, or of a record that is a link.
        let record = self.record().ok();
        let id = record.as_ref().and_then(|record| record.id.clone());
        let label = record.map(|record| record.label);
        let found = match (&id, &label) {
            (None, Some(label)) => match self.instance().labeled(label)? {
                Labeled::One(one) => vec![one.id],
                Labeled::Many(ids) => ids,
                Labeled::Unasked | Labeled::Silent | Labeled::Nowhere => Vec::new(),
            },
            _ => Vec::new(),
        };
        self.note(
            "left",
            &json!({ "why": why, "id": id, "label": label, "with_the_label": found }),
        )
    }
}

/// The clock that runs, and is at `moment` now.
pub(super) fn behind(moment: Timestamp) -> Result<Clock, Error> {
    let distance = Timestamp::now().as_millisecond() - moment.as_millisecond();
    if distance < 0 {
        return Err(Error::Refused(
            "clock: a copy is never ahead of the host".to_owned(),
        ));
    }
    Ok(Clock::Behind(distance))
}

/// The folder of the browsers Playwright has fetched before.
pub(super) fn browsers() -> Result<PathBuf, Error> {
    let home =
        std::env::home_dir().ok_or_else(|| Error::Failed("this user has no home".to_owned()))?;
    Ok(home.join(".cache/ms-playwright"))
}

/// A port of this machine's own that is free now.
pub(super) fn free_port() -> Result<u16, Error> {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .map_err(|error| Error::Failed(format!("no port is free: {error}")))
}

/// Copies the folder `from`, whose files are the build's own, to the new folder `into`.
fn copied(from: &Path, into: &Path) -> Result<(), Error> {
    record::folder(into)?;
    let entries = fs::read_dir(from).map_err(Error::io("read", from))?;
    for entry in entries {
        let path = entry.map_err(Error::io("read", from))?.path();
        let to = into.join(path.file_name().unwrap_or_default());
        if path.is_dir() {
            copied(&path, &to)?;
        } else {
            fs::copy(&path, &to).map_err(Error::io("copy", &path))?;
        }
    }
    Ok(())
}
