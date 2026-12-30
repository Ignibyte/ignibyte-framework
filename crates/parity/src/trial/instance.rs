//! Docker and PostgreSQL, asked for one instance at a time.
//!
//! Docker is asked by a whole id or a fresh label, never by a name or a pattern, and for
//! named fields alone. What it says of a fault is made one word and not kept.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use jiff::Timestamp;
use serde_json::json;

use crate::digest;
use crate::error::Error;
use crate::trial::owned;
use crate::trial::owned::Container;
use crate::trial::owned::Database;
use crate::trial::owned::Docker;
use crate::trial::owned::Instance;
use crate::trial::owned::Labeled;
use crate::trial::owned::Live;
use crate::trial::owned::Place;
use crate::trial::process;
use crate::trial::process::Settings;
use crate::trial::record;
use crate::trial::set::Set;

/// The label every container of ours has, with a value of its own.
pub const LABEL: &str = "ignibyte.parity.trial";

/// Where docker listens on this machine.
const SOCKET: &str = "unix:///var/run/docker.sock";

/// How long a call may take before nothing is known of it, for `timeout`.
const PATIENCE: [&str; 2] = ["--kill-after=5s", "60s"];

/// Becomes the program it is given, whose files are then this user's alone: docker writes
/// `cid` itself.
const PRIVATELY: &str = "umask 077 && exec \"$@\"";

/// The exit codes of `timeout` for a call that took too long.
const LATE: [i32; 2] = [124, 137];

/// How long an instance has to answer after its start.
const START: Duration = Duration::from_secs(30);

/// How many hex digits a label has.
const DIGITS: usize = 32;

/// The fields docker is asked for, by the names [`Container`] gives them.
const FIELDS: [(&str, &str); 21] = [
    ("id", ".Id"),
    ("image", ".Image"),
    ("created", ".Created"),
    ("status", ".State.Status"),
    ("started", ".State.StartedAt"),
    ("label", "(index .Config.Labels \"ignibyte.parity.trial\")"),
    ("user", ".Config.User"),
    ("network", ".HostConfig.NetworkMode"),
    ("ports", ".HostConfig.PortBindings"),
    ("restart", ".HostConfig.RestartPolicy.Name"),
    ("read_only", ".HostConfig.ReadonlyRootfs"),
    ("cap_drop", ".HostConfig.CapDrop"),
    ("security", ".HostConfig.SecurityOpt"),
    ("memory", ".HostConfig.Memory"),
    ("swap", ".HostConfig.MemorySwap"),
    ("processors", ".HostConfig.NanoCpus"),
    ("processes", ".HostConfig.PidsLimit"),
    ("tmpfs", ".HostConfig.Tmpfs"),
    ("privileged", ".HostConfig.Privileged"),
    ("auto_remove", ".HostConfig.AutoRemove"),
    ("log", ".HostConfig.LogConfig"),
];

/// What a word in docker's own on a failed start stands for.
const CAUSES: [(&str, &str); 10] = [
    ("logging driver", "the log's settings"),
    ("log driver", "the log's settings"),
    ("no such file", "a missing file"),
    ("permission denied", "a permission"),
    ("read-only file system", "the read-only root"),
    ("mount", "a mount"),
    ("executable", "the program"),
    ("cgroup", "the limits"),
    ("apparmor", "a security profile"),
    ("seccomp", "a security profile"),
];

/// What `start.sh` ends with when PostgreSQL never ran.
const ENDS: [(&str, &str); 8] = [
    ("70", "initdb failed"),
    ("71", "initdb: the locale"),
    ("72", "initdb: the sign-in method"),
    ("73", "initdb: a permission"),
    ("74", "initdb: no space"),
    ("75", "initdb: the user"),
    ("76", "initdb: the memory"),
    ("78", "the sign-in rules could not be written"),
];

/// Which instance it is: asked over the socket, and again in the container.
const IDENTITY: &str =
    "SELECT system_identifier, pg_postmaster_start_time() FROM pg_control_system();";

/// The databases beside PostgreSQL's own, a line of JSON each.
const DATABASES: &str = "SELECT json_build_object('name', datname, 'owner', \
     pg_get_userbyid(datdba), 'comment', shobj_description(oid, 'pg_database')) \
     FROM pg_database WHERE datname NOT IN ('postgres', 'template0', 'template1') \
     ORDER BY datname;";

/// The tables of the app, a line each.
const TABLES: &str = "SELECT tablename FROM pg_tables WHERE schemaname = 'public';";

/// How many users the app has, where it has the table.
const USERS: &str = "SELECT count(*) FROM users;";

/// The name each connection but this one gives itself, a line each.
const CONNECTED: &str = "SELECT coalesce(application_name, '') FROM pg_stat_activity \
     WHERE backend_type = 'client backend' AND pid <> pg_backend_pid();";

/// What docker, or `psql`, answered.
#[derive(Debug)]
pub(super) struct Answer {
    /// Whether it ended well.
    pub(super) is_done: bool,
    /// What it printed.
    pub(super) said: String,
    /// What it said of a fault, which is never printed as it is.
    fault: String,
}

/// One copy's instance.
#[derive(Debug)]
pub(super) struct Of<'set> {
    /// The set.
    set: &'set Set,
    /// The copy's folder.
    folder: PathBuf,
}

/// The arguments a copy's container is created with, after `docker --host …`.
#[must_use]
pub fn creation(place: &Place, label: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    let memory = owned::MEMORY.to_string();
    let mut say = |name: &str, value: &str| all.extend([name.to_owned(), value.to_owned()]);
    say("create", "--pull=never");
    say("--cidfile", &format!("{}/cid", place.folder));
    say("--label", &format!("{LABEL}={label}"));
    say("--network", "none");
    say("--restart", "no");
    say("--user", owned::USER);
    say("--cap-drop", "ALL");
    say("--security-opt", "no-new-privileges");
    say("--memory", &memory);
    say("--memory-swap", &memory);
    say("--cpus", "2");
    say("--pids-limit", &owned::PROCESSES.to_string());
    let log = owned::log();
    say("--log-driver", &log.kind);
    for (name, value) in log.config {
        say("--log-opt", &format!("{name}={value}"));
    }
    for (folder, options) in owned::memory() {
        say("--tmpfs", &format!("{folder}:{options}"));
    }
    for one in place.mounts() {
        let only = if one.is_written { "" } else { ",readonly" };
        let (source, destination) = (one.source, one.destination);
        say(
            "--mount",
            &format!("type=bind,src={source},dst={destination}{only}"),
        );
    }
    say("--read-only", "--entrypoint=bash");
    say(owned::IMAGE, "/fixture/start.sh");
    all.push(place.database());
    all
}

/// The template docker fills in for a container: named fields, as JSON.
#[must_use]
pub fn template() -> String {
    let fields = FIELDS.map(|(name, field)| format!("\"{name}\":{{{{json {field}}}}}"));
    // Only what is read of a mount is asked for.
    let mounts = "\"mounts\":[{{range $at, $one := .Mounts}}{{if $at}},{{end}}\
         {\"Type\":{{json $one.Type}},\"Source\":{{json $one.Source}},\
         \"Destination\":{{json $one.Destination}},\"RW\":{{json $one.RW}}}{{end}}]";
    format!("{{{},{mounts}}}", fields.join(","))
}

impl<'set> Of<'set> {
    /// The instance of the copy in `folder`.
    pub(super) fn new(set: &'set Set, folder: PathBuf) -> Self {
        Self { set, folder }
    }

    /// Makes the container, and gives its whole id. Docker's client holds the copy's new
    /// `log` as long as it runs: it outlives a kill of this program, and may make the
    /// container after it.
    pub(super) fn create(&self, place: &Place, label: &str, log: &Path) -> Result<String, Error> {
        let arguments = creation(place, label);
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let held = record::log(log, self.set.owner)?;
        held.try_lock()
            .map_err(|_| Error::Refused("process: its log is held".to_owned()))?;
        let answer = self.docker_with(&arguments, None, Some(held))?;
        let id = self.cid()?.filter(|id| digest::is_one(id));
        match id.filter(|_| answer.is_done) {
            Some(id) => Ok(id),
            None => Err(Error::Failed(format!(
                "docker made no container: {}",
                cause(&answer.fault)
            ))),
        }
    }

    /// Starts the container `id`.
    pub(super) fn start(&self, id: &str) -> Result<(), Error> {
        if self.docker(&["start", id], None)?.is_done {
            return Ok(());
        }
        let said = self.field(id, ".State.Error")?;
        Err(Error::Failed(format!(
            "the container did not start: {}",
            cause(&said)
        )))
    }

    /// Waits until the instance in the container `id` answers.
    pub(super) fn answers(&self, id: &str) -> Result<(), Error> {
        let mut is_up = false;
        let mut has_ended = false;
        process::until(START, || {
            is_up = self
                .sql("postgres", "SELECT 1;")
                .is_ok_and(|said| said.trim() == "1");
            has_ended = !is_up
                && self
                    .field(id, ".State.Status")
                    .is_ok_and(|status| status == "exited");
            is_up || has_ended
        });
        if is_up {
            return Ok(());
        }
        if !has_ended {
            return Err(Error::Failed("the instance did not answer".to_owned()));
        }
        let code = self.field(id, ".State.ExitCode")?;
        let why = ENDS.iter().find(|(end, _)| *end == code);
        let why = why.map_or("the server ended", |(_, why)| *why);
        Err(Error::Failed(format!("the instance ended: {why}")))
    }

    /// Stops the container of `target`, which its check has just held to the record.
    pub(super) fn stop(&self, target: owned::Owned) -> Result<(), Error> {
        self.end(&["stop", &target.into_id()])
    }

    /// Removes the container of `target`, which its check has just held to the record, and
    /// looks that docker knows it no more.
    pub(super) fn remove(&self, target: owned::Owned) -> Result<(), Error> {
        let id = target.into_id();
        self.end(&["rm", &id])?;
        match self.inspect(&id)? {
            Docker::Unknown => Ok(()),
            Docker::Silent | Docker::Found(_) => Err(Error::Failed(
                "the container is not shown to be gone".to_owned(),
            )),
        }
    }

    /// One call that ends something.
    fn end(&self, arguments: &[&str]) -> Result<(), Error> {
        let answer = self.docker(arguments, None)?;
        if answer.is_done {
            Ok(())
        } else {
            let verb = arguments.first().unwrap_or(&"");
            Err(Error::Failed(format!("docker {verb} failed")))
        }
    }

    /// The id docker wrote in the copy's folder, or none when it wrote none.
    pub(super) fn cid(&self) -> Result<Option<String>, Error> {
        let path = self.folder.join("cid");
        // A link is there, wherever it leads, and is then refused.
        if path.symlink_metadata().is_err() {
            return Ok(None);
        }
        let text = record::text(&path, self.set.owner)?;
        Ok(Some(text.trim().to_owned()))
    }

    /// What docker says of the container `id`.
    pub(super) fn inspect(&self, id: &str) -> Result<Docker, Error> {
        if !digest::is_one(id) {
            return Ok(Docker::Silent);
        }
        let template = template();
        let answer = self.docker(
            &["inspect", "--type=container", "--format", &template, id],
            None,
        )?;
        if answer.is_done {
            let container = serde_json::from_str::<Container>(&answer.said);
            return Ok(container.map_or(Docker::Silent, |one| Docker::Found(Box::new(one))));
        }
        let is_unknown = answer.fault.to_lowercase().contains("no such container");
        Ok(if is_unknown {
            Docker::Unknown
        } else {
            Docker::Silent
        })
    }

    /// The containers that have the fresh label `label`.
    pub(super) fn labeled(&self, label: &str) -> Result<Labeled, Error> {
        if label.len() != DIGITS || !digest::is_hex(label) {
            return Ok(Labeled::Silent);
        }
        let filter = format!("label={LABEL}={label}");
        let format = "{{.ID}}";
        let arguments = [
            "ps",
            "--all",
            "--no-trunc",
            "--filter",
            &filter,
            "--format",
            format,
        ];
        let answer = self.docker(&arguments, None)?;
        if !answer.is_done {
            return Ok(Labeled::Silent);
        }
        let ids: Vec<&str> = answer.said.lines().collect();
        Ok(match ids.as_slice() {
            [] => Labeled::Nowhere,
            [id] => match self.inspect(id)? {
                Docker::Found(one) => Labeled::One(one),
                Docker::Silent | Docker::Unknown => Labeled::Silent,
            },
            [_, _, ..] => Labeled::Many(ids.into_iter().map(str::to_owned).collect()),
        })
    }

    /// One field of the container `id`, as text.
    fn field(&self, id: &str, field: &str) -> Result<String, Error> {
        let format = format!("{{{{{field}}}}}");
        let answer = self.docker(
            &["inspect", "--type=container", "--format", &format, id],
            None,
        )?;
        Ok(answer.said.trim().to_owned())
    }

    /// When the container `id` started, as docker says it.
    pub(super) fn started(&self, id: &str) -> Result<String, Error> {
        self.field(id, ".State.StartedAt")
    }

    /// Which instance answers on the copy's socket.
    pub(super) fn identity(&self) -> Result<Instance, Error> {
        instance(&self.sql("postgres", IDENTITY)?)
    }

    /// What the instance in the container `id` says, whose role is `role` and whose own
    /// processes connect under `label`.
    pub(super) fn live(&self, id: &str, role: &str, label: &str) -> Result<Live, Error> {
        let outside = self.identity()?;
        let asked = [
            "exec",
            "--interactive",
            id,
            "psql",
            "-XwqAt",
            "-F|",
            "-h/sock",
            "-Upostgres",
            "-dpostgres",
        ];
        let inside = self.docker(&asked, Some(IDENTITY))?;
        let databases = self.sql("postgres", DATABASES)?;
        let databases: Result<Vec<Database>, _> =
            databases.lines().map(serde_json::from_str).collect();
        let databases = databases.map_err(|_| unread())?;
        // The app's own database is entered only when it is the one there is.
        let is_there = matches!(databases.as_slice(), [one] if one.name == role);
        let tables = if is_there {
            self.sql(role, TABLES)?
        } else {
            String::new()
        };
        let users = if tables.lines().any(|name| name == "users") {
            let said = self.sql(role, USERS)?;
            said.trim().parse().map_err(|_| unread())?
        } else {
            0
        };
        let mine = self.psql(role, role, "SELECT current_user = current_database();")?;
        let connected = self.sql("postgres", CONNECTED)?;
        let (ours, others): (Vec<&str>, Vec<&str>) =
            connected.lines().partition(|name| *name == label);
        Ok(Live {
            outside,
            inside: instance(&inside.said)?,
            databases,
            tables: count(tables.lines().count()),
            users,
            is_let_in: mine.is_done && mine.said.trim() == "t",
            others: count(others.len()),
            labeled: count(ours.len()),
        })
    }

    /// What `statements` answer in `database`, as the instance's own superuser.
    pub(super) fn sql(&self, database: &str, statements: &str) -> Result<String, Error> {
        let answer = self.psql("postgres", database, statements)?;
        if answer.is_done {
            return Ok(answer.said);
        }
        Err(Error::Failed(format!(
            "a statement failed: {}",
            state(&answer.fault)
        )))
    }

    /// What `psql` answers over the copy's socket. The statements go in on its standard
    /// input, and a password is read from the copy's own file.
    fn psql(&self, user: &str, database: &str, statements: &str) -> Result<Answer, Error> {
        let mut settings = self.settings();
        settings.insert("PGCONNECT_TIMEOUT".to_owned(), "5".to_owned());
        if user != "postgres" {
            let password = self.folder.join("secret/password");
            settings.insert("PGPASSFILE".to_owned(), password.display().to_string());
        }
        let host = format!("-h{}", self.folder.join("sock").display());
        let (user, database) = (format!("-U{user}"), format!("-d{database}"));
        let arguments = [
            "-XwqAt",
            "-F|",
            "-vON_ERROR_STOP=1",
            "-vVERBOSITY=sqlstate",
            &host,
            &user,
            &database,
        ];
        self.call(
            "/usr/bin/psql",
            &arguments,
            &settings,
            Some(statements),
            None,
        )
    }

    /// What docker answers. Its verb and how it ended are logged, never what it said.
    fn docker(&self, arguments: &[&str], sent: Option<&str>) -> Result<Answer, Error> {
        self.docker_with(arguments, sent, None)
    }

    /// The same, by a client that has `held`, a locked file, until it ends.
    fn docker_with(
        &self,
        arguments: &[&str],
        sent: Option<&str>,
        held: Option<File>,
    ) -> Result<Answer, Error> {
        let mut settings = self.settings();
        let config = self.set.path.join("docker");
        settings.insert("DOCKER_CONFIG".to_owned(), config.display().to_string());
        let whole: Vec<&str> = ["--host", SOCKET]
            .iter()
            .chain(arguments)
            .copied()
            .collect();
        let answer = self.call("/usr/bin/docker", &whole, &settings, sent, held)?;
        let path = self.set.path.join("logs/docker.log");
        let line = json!({
            "at": Timestamp::now().to_string(),
            "verb": arguments.first(),
            "done": answer.is_done,
        });
        writeln!(record::log(&path, self.set.owner)?, "{line}")
            .map_err(Error::io("write", &path))?;
        Ok(answer)
    }

    /// The environment of a call that is not the app's.
    fn settings(&self) -> Settings {
        process::settings(
            &self.set.path.join("home"),
            &self.set.path.join("tmp"),
            "UTC",
        )
    }

    /// What `program` answers, in the time it has. It has `held` in the place of an input,
    /// and is alone to have it once this returns or this program ends.
    fn call(
        &self,
        program: &str,
        arguments: &[&str],
        settings: &Settings,
        sent: Option<&str>,
        held: Option<File>,
    ) -> Result<Answer, Error> {
        let mut command = process::command(Path::new("/bin/sh"), settings, &self.set.path);
        if let Some(file) = held {
            command.stdin(file);
        }
        command
            .args(["-c", PRIVATELY, "sh", "/usr/bin/timeout"])
            .args(PATIENCE)
            .arg(program)
            .args(arguments);
        let output = process::output(&mut command, sent.map(str::as_bytes))
            .map_err(Error::io("run", program))?;
        if output
            .status
            .code()
            .is_some_and(|code| LATE.contains(&code))
        {
            return Err(Error::Refused(format!(
                "{program} did not answer, so nothing is known"
            )));
        }
        Ok(Answer {
            is_done: output.status.success(),
            said: String::from_utf8_lossy(&output.stdout).into_owned(),
            fault: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

/// The instance of a line `<identifier>|<start>`.
fn instance(said: &str) -> Result<Instance, Error> {
    let (system, began) = said.trim().split_once('|').ok_or_else(unread)?;
    Ok(Instance {
        system: system.to_owned(),
        began: began.to_owned(),
    })
}

/// `many` as a count, or the most there is.
pub(super) fn count(many: usize) -> u32 {
    u32::try_from(many).unwrap_or(u32::MAX)
}

/// The fault of an answer that is not as it must be.
fn unread() -> Error {
    Error::Refused("instance: its answer cannot be read".to_owned())
}

/// The word for what docker said of a fault.
fn cause(said: &str) -> &'static str {
    let low = said.to_lowercase();
    let found = CAUSES.iter().find(|(word, _)| low.contains(word));
    found.map_or("another cause", |(_, cause)| cause)
}

/// The SQLSTATE in what `psql` said of a fault, or that there was none.
fn state(said: &str) -> String {
    let mut words = said.split_whitespace();
    let is_state = |word: &str| {
        let is_one = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit();
        word.len() == 5 && word.bytes().all(is_one)
    };
    let found = words
        .by_ref()
        .skip_while(|word| !word.starts_with("ERROR") && !word.starts_with("FATAL"))
        .nth(1)
        .filter(|word| is_state(word));
    found.map_or_else(
        || "no connection".to_owned(),
        |state| format!("SQLSTATE {state}"),
    )
}
