//! The disposable PostgreSQL of one qualification. `check` empties the database that an app names,
//! so this command makes one for it, takes none from anyone, and looks right before whether it is
//! still that one and nobody's. Its URL and its password are in files that only their owner reads,
//! and in no command line and no message.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::fs::FileTypeExt;
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use std::thread;
use std::time::Duration;

use ignibyte_adapter::find;
use ignibyte_pair::files;
use ignibyte_project::Refusal;
use ignibyte_project::Word;
use ignibyte_project::is_hex;
use rustix::process::getgid;
use rustix::process::getuid;
use serde_json::Value;
use serde_json::json;

use crate::ledger::now;
use crate::ledger::random;
use crate::native;

/// The one docker that is asked: this machine's own, by its socket, whatever the caller's settings
/// name.
const DOCKER: &str = "/var/run/docker.sock";

/// Where the image keeps its data. It is declared a volume there, so memory is put in its place:
/// else docker would make a volume with no name, and leave it.
const DATA: &str = "/var/lib/postgresql";

/// The image, which is on the machine already.
const IMAGE: &str = "postgres:18";

/// The label of the container, whose value is the run's own word.
const LABEL: &str = "ignibyte.qualify";

/// The role, which owns both of the app's databases.
const ROLE: &str = "ignibyte";

/// The app's database, and the one that `check` empties.
const NAMES: [&str; 2] = ["app", "app_scenarios"];

/// The line of the app's `.env` for each.
const KEYS: [&str; 2] = ["DATABASE_URL", "SCENARIO_DATABASE_URL"];

/// The folder of the socket, here and in the container.
const FOLDER: &str = "database";

/// What tells the container of a run whose id nobody was told.
const INTENT: &str = "intent.json";

const INSIDE: &str = "/var/run/postgresql";

/// The socket.
const SOCKET: &str = ".s.PGSQL.5432";

/// The longest path of a socket that the system takes.
const LONGEST: usize = 107;

/// How many digits a container's whole id has.
const DIGITS: usize = 64;

/// How many random bytes the password and the word in the database have.
const PASSWORD: usize = 24;
const MARK: usize = 16;

/// How many times a new server is asked whether it is ready, and how long is waited between.
const TRIES: usize = 120;
const PAUSE: Duration = Duration::from_millis(500);

/// The mode of a file with a secret.
const SECRET: u32 = 0o600;

/// The container, and all it was made with.
pub(crate) struct Database {
    docker: PathBuf,
    /// Its whole id.
    id: String,
    /// The image, by its whole id.
    image: String,
    /// When it was made and started.
    began: [String; 2],
    /// The folder of docker's own settings, which is empty.
    settings: PathBuf,
    /// The folder of the socket.
    folder: PathBuf,
    /// The run's own word.
    word: String,
    /// The word that was written into the database that is emptied.
    mark: String,
    /// The password.
    password: String,
    /// The URL of each database, with the password.
    urls: [String; 2],
}

/// A command for this machine's own docker, with no setting of anyone's.
fn docker(program: &Path, settings: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .env_clear()
        .args(["--host", &format!("unix://{DOCKER}"), "--config"])
        .arg(settings);
    command
}

/// Something of the database is not as it was made.
fn differs(what: &str) -> Refusal {
    Refusal::new(
        Word::Changed,
        format!(
            "the database that was made for this run is not as it was made: {what}; nothing was \
             emptied"
        ),
    )
}

/// What `command` answers. What it says of a fault has no secret: none is in what it is given.
fn answer(mut command: Command) -> Result<String, Refusal> {
    let program = PathBuf::from(command.get_program());
    let output = command
        .stdin(Stdio::null())
        .output()
        .map_err(Refusal::io("start", &program))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    Err(Refusal::new(
        Word::Unreadable,
        format!(
            "`{}` was not done: {}",
            program.display(),
            said.lines().next().unwrap_or_default()
        ),
    ))
}

/// How the memory in the place of the image's volume is mounted: for this user alone.
fn memory() -> String {
    let (user, group) = (getuid().as_raw(), getgid().as_raw());
    format!("uid={user},gid={group},mode=700")
}

/// Whether `text` can stand in a URL and in docker's list of a mount as it is.
fn is_plain(text: &str) -> bool {
    text.chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c))
}

/// The text at `at` in `value`.
fn text(value: &Value, at: &str) -> String {
    let its = value.pointer(at).and_then(Value::as_str);
    its.unwrap_or_default().to_owned()
}

/// Whether the line `line` of a file of settings is of `key`.
fn is_of(line: &str, key: &str) -> bool {
    let line = line.trim_start();
    let line = line.strip_prefix("export ").unwrap_or(line).trim_start();
    line.strip_prefix(key)
        .is_some_and(|rest| rest.trim_start().starts_with('='))
}

/// Writes into `folder` which container docker will be asked to make: the one with `label`, of
/// `image`, with `place` mounted. Docker may make it and its answer be lost, so this is on the disk
/// before.
fn intend(folder: &Path, place: &Path, label: &str, image: &str) -> Result<PathBuf, Refusal> {
    let intent = folder.join(INTENT);
    let told = json!({
        "schema": "ignibyte.fixture-intent/1", "label": label, "image": image, "folder": place,
    });
    files::write(&intent, format!("{told:#}\n").as_bytes(), files::PLAIN)?;
    for one in [folder, folder.parent().unwrap_or(folder)] {
        files::sync(one)?;
    }
    Ok(intent)
}

/// What `why` says, without its word, for a refusal that has the word itself.
fn bare(why: &Refusal) -> String {
    let all = why.to_string();
    let word = format!("{}: ", why.word().as_str());
    all.strip_prefix(&word).unwrap_or(&all).to_owned()
}

/// The refusal when docker did not tell the id of what it may have made, as `intent` has it.
fn lost(why: &str, intent: &Path) -> Refusal {
    Refusal::new(
        Word::Unreadable,
        format!(
            "{why}. Docker may have made the container all the same: `{}` tells which one it would \
             be",
            intent.display()
        ),
    )
}

impl Database {
    /// Docker with `arguments`.
    fn docker<I: AsRef<OsStr>>(&self, arguments: impl IntoIterator<Item = I>) -> Command {
        let mut command = docker(&self.docker, &self.settings);
        command.args(arguments);
        command
    }

    /// Makes it for the run `word`, in `folder`, which is the run's own, and waits until it
    /// answers. What will be made is written into `folder` before docker is asked, and what was
    /// made before it is started.
    ///
    /// # Errors
    ///
    /// `tool-missing` with no docker or no image, `usage` for a path that is too long for a
    /// socket, and what docker says.
    pub(crate) fn make(folder: &Path, word: &str) -> Result<Self, Refusal> {
        let missing = |what: &str| Refusal::new(Word::ToolMissing, what.to_owned());
        let program = find("docker").ok_or_else(|| missing("there is no `docker` in PATH"))?;
        let is_socket = fs::metadata(DOCKER).is_ok_and(|its| its.file_type().is_socket());
        if !is_socket {
            return Err(missing(&format!("{DOCKER} is no socket of docker's")));
        }
        let place = folder.join(FOLDER);
        let socket = place.join(SOCKET);
        let is_usable =
            socket.as_os_str().len() <= LONGEST && socket.to_str().is_some_and(is_plain);
        if !is_usable {
            return Err(Refusal::new(
                Word::Usage,
                format!(
                    "{} cannot be a database's socket: give a folder with a shorter path, of \
                     letters, digits, `/`, `.`, `_` and `-`",
                    socket.display()
                ),
            ));
        }
        let settings = folder.join("docker");
        for one in [&settings, &place] {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(one)
                .map_err(Refusal::io("make", one))?;
        }
        let mut inspect = docker(&program, &settings);
        inspect.args(["image", "inspect", IMAGE, "--format"]);
        inspect.arg("{{.Id}} {{json .Config.Volumes}}");
        let said = answer(inspect)
            .map_err(|_| missing(&format!("the image `{IMAGE}` is not here; none is fetched")))?;
        let image = match said.split_once(' ') {
            Some((image, volumes)) if volumes == format!("{{\"{DATA}\":{{}}}}") => image.to_owned(),
            _ => {
                return Err(missing(&format!(
                    "the image `{IMAGE}` declares another volume than {DATA}, which docker would \
                     make and leave"
                )));
            }
        };
        let password = random(PASSWORD)?;
        files::write(&place.join("password"), password.as_bytes(), SECRET)?;
        let line = format!("*:*:*:{ROLE}:{password}\n");
        files::write(&place.join("pgpass"), line.as_bytes(), SECRET)?;
        let (user, group) = (getuid().as_raw(), getgid().as_raw());
        let mut create = docker(&program, &settings);
        create
            .args(["create", "--pull=never", "--network=none", "--restart=no"])
            .args(["--cap-drop=ALL", "--security-opt=no-new-privileges"])
            .args(["--memory=2g", "--label", &format!("{LABEL}={word}")])
            .args(["--user", &format!("{user}:{group}")])
            .args(["--tmpfs", &format!("{DATA}:{}", memory())])
            .args(["--env", &format!("PGDATA={DATA}/data")])
            .args(["--env", &format!("POSTGRES_USER={ROLE}")])
            .args(["--env", "POSTGRES_DB=postgres"])
            .args(["--env", "POSTGRES_INITDB_ARGS=--auth=scram-sha-256"])
            .args([
                "--env",
                &format!("POSTGRES_PASSWORD_FILE={INSIDE}/password"),
            ])
            .args(["--env", &format!("PGPASSFILE={INSIDE}/pgpass"), "--mount"])
            .arg(format!("type=bind,src={},dst={INSIDE}", place.display()))
            .args([&image, "-c", "listen_addresses="]);
        let label = format!("{LABEL}={word}");
        let intent = intend(folder, &place, &label, &image)?;
        let id = answer(create).map_err(|why| lost(&bare(&why), &intent))?;
        if !is_hex(&id, DIGITS) {
            return Err(lost("docker gave no id", &intent));
        }
        let fixture = json!({
            "schema": "ignibyte.fixture/1", "container": id, "image": image,
            "label": label, "folder": place,
        });
        let host = place.display().to_string();
        let urls =
            NAMES.map(|name| format!("postgres://{ROLE}:{password}@localhost/{name}?host={host}"));
        let mut its = Self {
            docker: program,
            id,
            image,
            began: [String::new(), String::new()],
            settings,
            folder: place,
            word: word.to_owned(),
            mark: random(MARK)?,
            password,
            urls,
        };
        let text = format!("{fixture:#}\n");
        let begun = files::write(&folder.join("fixture.json"), text.as_bytes(), files::PLAIN)
            .and_then(|()| files::sync(folder))
            .and_then(|()| its.begin());
        match begun {
            Ok(()) => Ok(its),
            Err(why) => Err(match its.remove() {
                Ok(()) => why,
                Err(left) => Refusal::new(why.word(), format!("{}. And {left}", bare(&why))),
            }),
        }
    }

    /// Holds it to what it was made with, starts it, waits until it answers, and makes the two
    /// databases.
    fn begin(&mut self) -> Result<(), Refusal> {
        self.held()?;
        answer(self.docker(["start", &self.id]))?;
        let mut tries = 0;
        while !self.is_ready() {
            tries += 1;
            if tries == TRIES {
                return Err(Refusal::new(
                    Word::Unreadable,
                    "the database that was made for this run does not answer",
                ));
            }
            thread::sleep(PAUSE);
        }
        for name in NAMES {
            self.query("postgres", &format!("CREATE DATABASE {name}"))?;
        }
        let [_, emptied] = NAMES;
        self.query(
            "postgres",
            &format!("COMMENT ON DATABASE {emptied} IS '{}'", self.mark),
        )?;
        let facts = self.facts()?;
        self.began = ["/Created", "/State/StartedAt"].map(|at| text(&facts, at));
        Ok(())
    }

    /// Whether the server answers that is to stay. The one that sets it up answers too, and is not
    /// the container's first process.
    fn is_ready(&self) -> bool {
        let pid = format!("{DATA}/data/postmaster.pid");
        let pid = ["exec", &self.id, "head", "-n1", &pid];
        answer(self.docker(pid)).is_ok_and(|pid| pid == "1")
            && self.query("postgres", "SELECT 1").is_ok()
    }

    /// What the database `name` answers to `statement`.
    fn query(&self, name: &str, statement: &str) -> Result<String, Refusal> {
        answer(self.docker([
            "exec",
            &self.id,
            "psql",
            "-X",
            "-qAt",
            "-v",
            "ON_ERROR_STOP=1",
            "-U",
            ROLE,
            "-d",
            name,
            "-c",
            statement,
        ]))
    }

    /// What docker says of the container.
    fn facts(&self) -> Result<Value, Refusal> {
        let asks = ["container", "inspect", &self.id, "--format", "{{json .}}"];
        let said = answer(self.docker(asks))?;
        serde_json::from_str(&said)
            .map_err(|error| Refusal::new(Word::Unreadable, format!("docker's answer: {error}")))
    }

    /// What docker says of the container, which is this run's own by its whole id, its label and its
    /// image.
    fn own(&self) -> Result<Value, Refusal> {
        let facts = self.facts()?;
        let label = facts
            .pointer("/Config/Labels")
            .and_then(|labels| labels.get(LABEL))
            .and_then(Value::as_str);
        let is_its = text(&facts, "/Id") == self.id
            && text(&facts, "/Image") == self.image
            && label == Some(&self.word);
        if is_its {
            Ok(facts)
        } else {
            Err(differs("its container is another"))
        }
    }

    /// Holds the container to all that it was made with: one folder of this machine, its data in
    /// memory, no volume and no network.
    fn held(&self) -> Result<Value, Refusal> {
        let facts = self.own()?;
        let mounts = facts.pointer("/Mounts").and_then(Value::as_array);
        let [mount] = mounts.map(Vec::as_slice).unwrap_or_default() else {
            return Err(differs("its container has other mounts"));
        };
        let in_memory = facts.pointer("/HostConfig/Tmpfs");
        let is_its = text(&facts, "/HostConfig/NetworkMode") == "none"
            && in_memory == Some(&json!({ DATA: memory() }))
            && text(mount, "/Type") == "bind"
            && text(mount, "/Source") == self.folder.to_string_lossy()
            && text(mount, "/Destination") == INSIDE;
        if is_its {
            Ok(facts)
        } else {
            Err(differs("its container has another place or a network"))
        }
    }

    /// The two lines of the app's `.env`.
    fn lines(&self) -> [String; 2] {
        let [own, scenarios] = KEYS;
        let [app, emptied] = &self.urls;
        [format!("{own}={app}"), format!("{scenarios}={emptied}")]
    }

    /// `text` with no URL and no password of this run in it.
    pub(crate) fn scrubbed(&self, text: &str) -> String {
        let [app, emptied] = &self.urls;
        text.replace(app, "<database>")
            .replace(emptied, "<database>")
            .replace(&self.password, "<password>")
    }

    /// Has the built app at `program` connect to each database by the URL it was given, with a word
    /// that only reads, and holds it to have come to this server: nothing else could say so, and
    /// what would be emptied elsewhere is then never asked for.
    ///
    /// # Errors
    ///
    /// `changed` when it did not come here.
    pub(crate) fn is_reached(&self, program: &Path, root: &Path) -> Result<(), Refusal> {
        for (name, url) in NAMES.iter().zip(&self.urls) {
            let before = self.sessions(name)?;
            // With no table there yet it may say so and end red. Where it came is what counts.
            native::command(program, &["migrate:status"], root)
                .env("DATABASE_URL", url)
                .output()
                .map_err(Refusal::io("start", program))?;
            let mut tries = 0;
            while self.sessions(name)? == before {
                tries += 1;
                if tries == TRIES {
                    return Err(differs(&format!("the app did not come to `{name}` by it")));
                }
                thread::sleep(PAUSE);
            }
        }
        Ok(())
    }

    /// How many sessions the database `name` has had, which its server counts once each is over.
    /// It is asked in another database, so the question is none of them.
    fn sessions(&self, name: &str) -> Result<String, Refusal> {
        let count = format!("SELECT sessions FROM pg_stat_database WHERE datname = '{name}'");
        self.query("postgres", &count)
    }

    /// Holds the scenarios to have run on this server: the database that was empty has the app's
    /// tables and its migrations.
    ///
    /// # Errors
    ///
    /// `changed` when they did not.
    pub(crate) fn was_used(&self) -> Result<(), Refusal> {
        self.held()?;
        let [_, emptied] = NAMES;
        let count = self.query(emptied, "SELECT count(*) > 0 FROM migrations")?;
        if count == "t" {
            Ok(())
        } else {
            Err(differs("the scenarios left nothing in it"))
        }
    }

    /// Writes the two URLs into the `.env` of the app at `root`, in place of the ones there, and
    /// makes that file its owner's alone.
    ///
    /// # Errors
    ///
    /// `malformed` when it has not one line for each, and `unreadable`.
    pub(crate) fn give(&self, root: &Path) -> Result<(), Refusal> {
        let path = root.join(".env");
        let now = fs::read_to_string(&path).map_err(Refusal::io("read", &path))?;
        let mut lines: Vec<&str> = now.lines().collect();
        let its = self.lines();
        for (key, line) in KEYS.iter().zip(&its) {
            let mut of_it = lines.iter_mut().filter(|one| is_of(one, key));
            let (Some(one), None) = (of_it.next(), of_it.next()) else {
                return Err(Refusal::new(
                    Word::Malformed,
                    format!("{} has not one line for `{key}`", path.display()),
                ));
            };
            *one = line;
        }
        let secret = fs::Permissions::from_mode(SECRET);
        fs::set_permissions(&path, secret).map_err(Refusal::io("write", &path))?;
        fs::write(&path, lines.join("\n") + "\n").map_err(Refusal::io("write", &path))
    }

    /// Looks, right before `check` empties it, whether the database that the app at `root` names
    /// is the one of this run and has nothing in it: the container, the server behind the socket
    /// that the app is given, its databases, who else is connected, and the word in it. What was
    /// seen is kept in `preflight.json` beside the app, with no secret.
    ///
    /// # Errors
    ///
    /// `changed`, with what is not as it was made, and what docker says.
    pub(crate) fn is_disposable(&self, root: &Path) -> Result<(), Refusal> {
        let facts = self.held()?;
        let began = ["/Created", "/State/StartedAt"].map(|at| text(&facts, at));
        let runs = facts.pointer("/State/Running") == Some(&Value::Bool(true));
        if began != self.began || !runs {
            return Err(differs("its container was started anew"));
        }
        self.is_named(root)?;
        let socket = self.folder.join(SOCKET);
        let here = fs::symlink_metadata(&socket).map_err(Refusal::io("look at", &socket))?;
        let inside = format!("{INSIDE}/{SOCKET}");
        let there = answer(self.docker(["exec", &self.id, "stat", "-c", "%d:%i", &inside]))?;
        if there != format!("{}:{}", here.dev(), here.ino()) {
            return Err(differs("another server has its socket"));
        }
        let all = self.query(
            "postgres",
            "SELECT string_agg(datname || ':' || pg_get_userbyid(datdba), ',' ORDER BY datname) \
             FROM pg_database WHERE NOT datistemplate",
        )?;
        let [app, emptied] = NAMES;
        if all != format!("{app}:{ROLE},{emptied}:{ROLE},postgres:{ROLE}") {
            return Err(differs("its server has other databases"));
        }
        let others = self.query(
            "postgres",
            "SELECT count(*) FROM pg_stat_activity WHERE backend_type = 'client backend' AND pid \
             <> pg_backend_pid()",
        )?;
        if others != "0" {
            return Err(differs("someone else is connected to its server"));
        }
        for name in NAMES {
            let tables = self.query(
                name,
                "SELECT count(*) FROM pg_class WHERE relnamespace NOT IN (SELECT oid FROM \
                 pg_namespace WHERE nspname IN ('pg_catalog', 'information_schema', 'pg_toast'))",
            )?;
            if tables != "0" {
                return Err(differs(&format!("`{name}` has something in it")));
            }
        }
        let mark = self.query(
            emptied,
            "SELECT shobj_description(oid, 'pg_database') FROM pg_database WHERE datname = \
             current_database()",
        )?;
        if mark != self.mark {
            return Err(differs("the word in it is gone"));
        }
        let seen = json!({
            "schema": "ignibyte.preflight/1", "at": now(), "docker": DOCKER,
            "container": self.id, "image": self.image, "label": format!("{LABEL}={}", self.word),
            "created": began.first(), "started": began.last(), "network": "none",
            "folder": self.folder, "in_memory": DATA, "volumes": 0, "socket": there,
            "databases": all, "other_sessions": others, "tables": 0, "word_read_back": true,
        });
        let path = self.folder.with_file_name("preflight.json");
        files::write(&path, format!("{seen:#}\n").as_bytes(), files::PLAIN)
    }

    /// Holds the files that the app at `root` reads its settings from to the two lines of this run.
    fn is_named(&self, root: &Path) -> Result<(), Refusal> {
        for entry in fs::read_dir(root).map_err(Refusal::io("read", root))? {
            let name = entry.map_err(Refusal::io("read", root))?.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(".env.") && name != ".env.example" {
                return Err(differs("the app has another file of settings"));
            }
        }
        let path = root.join(".env");
        let env = fs::read_to_string(&path).map_err(Refusal::io("read", &path))?;
        for (key, line) in KEYS.iter().zip(&self.lines()) {
            let named: Vec<&str> = env.lines().filter(|one| is_of(one, key)).collect();
            if named != [line.as_str()] {
                return Err(differs("the app names another one"));
            }
        }
        Ok(())
    }

    /// Removes the container by its whole id, once it is seen to be the one that was made, with any
    /// volume with no name that docker made for it alone, and the two files with its password.
    ///
    /// # Errors
    ///
    /// Why it was left, with its id.
    pub(crate) fn remove(&self) -> Result<(), Refusal> {
        let removed = self
            .own()
            .and_then(|_| answer(self.docker(["rm", "--force", "--volumes", &self.id])));
        removed.map_err(|why| {
            Refusal::new(
                why.word(),
                format!(
                    "the container {} is left, and is this run's: {why}",
                    self.id
                ),
            )
        })?;
        for name in ["password", "pgpass"] {
            let path = self.folder.join(name);
            fs::remove_file(&path).map_err(Refusal::io("remove", &path))?;
        }
        Ok(())
    }
}
