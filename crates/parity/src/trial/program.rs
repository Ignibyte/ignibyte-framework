//! The trial's own server and commands, at the time of a copy. `ignibyte-parity trial`
//! writes this program beside the copied app and builds it there; the app has no part of it.
//!
//! `PARITY_CLOCK` is `stopped:<moment>` or `behind:<milliseconds>`. A server also listens on
//! the Unix socket `SCENARIO_CLOCK` names, for `travel <seconds>` and `back`, as the
//! scenarios' own helper says them, and for `now` and `zone`, which change nothing.
//!
//! Started in another zone than UTC, it first becomes itself again in UTC, so that a test
//! runner may keep its own zone while the app, and each process it starts, is in UTC.

use std::io;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
use std::io::Write;
use std::os::unix::net::UnixListener;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;
use std::time::SystemTime;

use app::models::Task;
use app::models::User;
use laravel::Application;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::MakesHttpRequests;
use laravel::testing::TestResponse;
use laravel::time::SignedDuration;
use laravel::time::Timestamp;
use serde_json::json;

/// How often a running clock is set.
const TICK: Duration = Duration::from_millis(1);

/// How long either side of a connection may keep the other waiting.
const PATIENCE: Duration = Duration::from_secs(5);

/// The most bytes a line has.
const LONGEST: u64 = 64;

/// The furthest the clock goes from the copy's time, in seconds: ten years of 365 days.
const FURTHEST: i64 = 315_360_000;

/// The zone of the app and of what it starts.
const ZONE: &str = "UTC";

/// The bytes of a file each disk is given.
const SIZE: usize = 4096;

/// What the app's clock does.
#[derive(Clone, Copy)]
enum Clock {
    /// It stands at a moment.
    Stopped(Timestamp),
    /// It runs, this far behind the host's.
    Behind(Duration),
}

/// The clock of a server: what it was started with, and how far it was moved since.
struct Held {
    clock: Clock,
    /// Where it stands, once moved.
    moved: Option<Timestamp>,
    /// How many seconds it was moved in all.
    ahead: i64,
}

impl Clock {
    /// Reads `stopped:<moment>` or `behind:<milliseconds>`.
    fn read(said: &str) -> Option<Self> {
        let (kind, value) = said.split_once(':')?;
        match kind {
            "stopped" => value.parse().ok().map(Self::Stopped),
            "behind" => value
                .parse()
                .ok()
                .map(Duration::from_millis)
                .map(Self::Behind),
            _ => None,
        }
    }

    /// The moment it is now.
    fn now(self) -> Option<Timestamp> {
        match self {
            Self::Stopped(moment) => Some(moment),
            Self::Behind(distance) => {
                Timestamp::try_from(SystemTime::now().checked_sub(distance)?).ok()
            }
        }
    }
}

impl Held {
    /// The moment it is now.
    fn now(&self) -> Option<Timestamp> {
        self.moved.or_else(|| self.clock.now())
    }

    /// Does what `line` asks, and answers it.
    fn asked(&mut self, line: &str) -> String {
        match line {
            "back" => {
                (self.moved, self.ahead) = (None, 0);
                return "ok".to_owned();
            }
            "now" => return self.now().map_or_else(String::new, |now| now.to_string()),
            "zone" => return zone(),
            _ => {}
        }
        let seconds = line
            .strip_prefix("travel ")
            .and_then(|number| number.parse::<i64>().ok())
            .filter(|seconds| (1..=FURTHEST - self.ahead).contains(seconds));
        let moved = seconds.and_then(|seconds| {
            let now = self.now()?;
            now.checked_add(SignedDuration::from_secs(seconds)).ok()
        });
        let (Some(seconds), Some(moment)) = (seconds, moved) else {
            return "the clock takes `travel <seconds>`, `back`, `now` or `zone`".to_owned();
        };
        self.moved = Some(moment);
        self.ahead += seconds;
        "ok".to_owned()
    }
}

fn main() -> ExitCode {
    if std::env::var("TZ").as_deref() != Ok(ZONE) {
        return in_zone();
    }
    let said = std::env::var("PARITY_CLOCK").unwrap_or_default();
    let Some((clock, first)) = Clock::read(&said).and_then(|one| Some((one, one.now()?))) else {
        return failed("PARITY_CLOCK says no clock");
    };
    let word = std::env::args().nth(1);
    let socket = std::env::var_os("SCENARIO_CLOCK").filter(|_| word.is_none());
    let listener = match socket.map(UnixListener::bind).transpose() {
        Ok(listener) => listener,
        Err(error) => return failed(&format!("the clock's socket cannot be opened: {error}")),
    };
    let held: Arc<OnceLock<Application>> = Arc::default();
    let kept = Arc::clone(&held);
    // `run` asks that no thread be there before it, so the clock's start once the app has
    // booted.
    let created = app::configure()
        .booted(move |_| async move {
            if let Some(app) = kept.get().cloned() {
                keep(&app, clock, listener);
            }
        })
        .try_create();
    let app = match created {
        Ok(app) => app,
        Err(error) => return failed(&error.to_string()),
    };
    app.travel_to(first);
    if held.set(app.clone()).is_err() {
        return failed("the clock was given two apps");
    }
    match word.as_deref() {
        Some("parity:about") => {
            println!("{}", json!({ "now": first.to_string(), "zone": zone() }));
            ExitCode::SUCCESS
        }
        Some("parity:act") => within(&app, async || act(&app).await),
        Some("parity:contract") => within(&app, async || contract(&app).await),
        _ => app.run(),
    }
}

/// Runs this program again in the app's zone, as the same process.
fn in_zone() -> ExitCode {
    let error = match std::env::current_exe() {
        Ok(program) => Command::new(program)
            .args(std::env::args_os().skip(1))
            .env("TZ", ZONE)
            .exec(),
        Err(error) => error,
    };
    failed(&format!("it cannot be run in {ZONE}: {error}"))
}

/// The zone this process was given, and what a process it starts says its own is.
fn zone() -> String {
    let own = std::env::var("TZ").unwrap_or_default();
    let started = Command::new("date").arg("+%Z%z").output();
    let started = started.map_or_else(
        |_| "none".to_owned(),
        |output| String::from_utf8_lossy(&output.stdout).trim().to_owned(),
    );
    format!("{own} {started}")
}

/// Keeps the app's clock at the copy's time, and answers `listener`.
fn keep(app: &Application, clock: Clock, listener: Option<UnixListener>) {
    let held = Arc::new(Mutex::new(Held {
        clock,
        moved: None,
        ahead: 0,
    }));
    if matches!(clock, Clock::Behind(_)) {
        let (app, held) = (app.clone(), Arc::clone(&held));
        thread::spawn(move || {
            while set(&app, &held) {
                thread::sleep(TICK);
            }
        });
    }
    if let Some(listener) = listener {
        let app = app.clone();
        thread::spawn(move || {
            while let Ok((stream, _)) = listener.accept() {
                // One that says nothing in time is let go, and the next is heard.
                if let Err(error) = heard(&stream, &app, &held) {
                    eprintln!("the clock let a connection go: {error}");
                }
            }
        });
    }
}

/// Sets the app's clock to the moment `held` is at, or says that it has none.
fn set(app: &Application, held: &Mutex<Held>) -> bool {
    // Set under the lock, so that no earlier moment comes after a later one.
    let Ok(held) = held.lock() else {
        return false;
    };
    held.now().is_some_and(|moment| {
        app.travel_to(moment);
        true
    })
}

/// Reads the line of `stream`, does what it asks and answers it.
fn heard(mut stream: &UnixStream, app: &Application, held: &Mutex<Held>) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut line = String::new();
    BufReader::new(stream.take(LONGEST)).read_line(&mut line)?;
    let said = match held.lock() {
        Ok(mut held) => held.asked(line.trim_end_matches('\n')),
        Err(_) => "the clock is broken".to_owned(),
    };
    let said = if set(app, held) {
        said
    } else {
        "the clock has no moment".to_owned()
    };
    writeln!(stream, "{said}")
}

/// Runs `work` in the app, with no server.
fn within(app: &Application, work: impl AsyncFnOnce() -> laravel::Result<()>) -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => return failed(&error.to_string()),
    };
    match runtime.block_on(app.scope(work)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => failed(&error.to_string()),
    }
}

/// The word given at `place`, after the command's own.
fn given(place: usize) -> String {
    std::env::args().nth(place).unwrap_or_default()
}

/// One of the fixture's acts: `parity:act <act> <copy>`.
async fn act(app: &Application) -> laravel::Result<()> {
    let copy = given(3);
    let mark = format!("parity-{copy}");
    match given(2).as_str() {
        "tasks" => {
            let user = trial().await?;
            for (title, due) in [
                ("Return the key", "2026-10-23"),
                ("Water the plants", "2026-10-24"),
            ] {
                let title = format!("{title} {mark}");
                let task = vec![
                    ("title", title.as_str()),
                    ("priority", "0"),
                    ("status", "todo"),
                    ("due", due),
                ];
                say(
                    "task",
                    &app.post("/tasks").acting_as(&user).form(task).await,
                    302,
                )?;
            }
        }
        "question" => {
            let once = laravel::str::uuid().to_string();
            let (name, email) = (
                format!("Visitor {mark}"),
                format!("visitor-{copy}@example.test"),
            );
            let question = vec![
                ("once", once.as_str()),
                ("name", name.as_str()),
                ("email", email.as_str()),
                ("question", "May I bring a guest?"),
            ];
            let asked = app.post("/notices/1/ask-about-notice").form(question).await;
            say("question", &asked, 302)?;
        }
        "files" => files(app, &copy, &mark).await?,
        _ => return Err(laravel::abort(404)),
    }
    Ok(())
}

/// Puts a file on each disk and reads it back, and one on the first task by its own route.
async fn files(app: &Application, copy: &str, mark: &str) -> laravel::Result<()> {
    for name in ["local", "public", "scenarios"] {
        let words = format!("{copy} on {name}. ");
        let bytes: Vec<u8> = words.bytes().cycle().take(SIZE).collect();
        let path = format!("probe/{copy}.bin");
        let disk = storage::disk(name)?;
        disk.put(&path, bytes.clone()).await?;
        let is_same = disk.get(&path).await? == bytes;
        println!(
            "{}",
            json!({ "disk": name, "bytes": SIZE, "same": is_same })
        );
    }
    let user = trial().await?;
    let task = Task::query().order_by(Task::id).first().await?;
    let task = task.ok_or_else(|| laravel::abort(404))?;
    let address = format!("/tasks/{}/attachments", task.id);
    let sheet = format!("%PDF-1.4\n% {mark}\n%%EOF\n");
    let file = Attachment::from_data(sheet.clone().into_bytes(), "sheet.pdf");
    let added = app
        .post(&address)
        .acting_as(&user)
        .attach("attachments", file)
        .await;
    say("attachment", &added, 302)?;
    let task = Task::query().order_by(Task::id).first().await?;
    let kept = task.map(|task| task.attachments).unwrap_or_default();
    let kept = serde_json::to_value(kept).unwrap_or_default();
    let name = kept.pointer("/0/name").and_then(|name| name.as_str());
    let address = format!("{address}/{}", name.unwrap_or_default());
    let back = app.get(&address).acting_as(&user).await;
    say("attachment again", &back, 200)?;
    let is_same = back.bytes().as_ref() == sheet.as_bytes();
    println!("{}", json!({ "attachment": "read back", "same": is_same }));
    Ok(())
}

/// The fixture's first user.
async fn trial() -> laravel::Result<User> {
    let user = User::query()
        .filter(User::email.eq("trial@example.test"))
        .first()
        .await?;
    user.ok_or_else(|| laravel::abort(404))
}

/// One case of the contract `testing`: `parity:contract <case> [wrong]`. A wrong
/// expectation is the assertion's own panic, which ends the program with its words.
async fn contract(app: &Application) -> laravel::Result<()> {
    let is_wrong = given(3) == "wrong";
    let either = |right: &'static str, wrong: &'static str| if is_wrong { wrong } else { right };
    match given(2).as_str() {
        "status" => {
            let expected: u16 = if is_wrong { 404 } else { 200 };
            app.get("/up").await.assert_status(expected);
        }
        "header" => {
            app.get("/api/v1/notices")
                .await
                .assert_header("content-type", either("application/json", "text/html"));
        }
        "redirect" => {
            app.get("/tasks")
                .await
                .assert_status(302_u16)
                .assert_redirect_to(either("/sign-in", "/account"));
        }
        "contains" => {
            app.get("/notices/1").await.assert_see(either(
                "The office is closed on Friday",
                "No such words parity",
            ));
        }
        "json" => {
            app.get("/api/v1/notices")
                .await
                .assert_json_path("total", 3)
                .assert_json_path(
                    "data.0.title",
                    either("Lunch on the roof", "New parcels desk"),
                );
        }
        "form" => {
            let form = vec![("topic", "idea"), ("message", "A bench by the door.")];
            let answer = app.post("/feedback").form(form).await;
            if is_wrong {
                answer.assert_status(200_u16);
            } else {
                answer.assert_status(302_u16).assert_redirect_to("/");
            }
        }
        "form-invalid" => {
            app.post("/feedback")
                .from("/feedback")
                .form(vec![("topic", "idea")])
                .await
                .assert_status(302_u16)
                .assert_redirect_back()
                .assert_invalid(&[either("message", "topic")]);
        }
        "json-body" => {
            app.post("/feedback")
                .header("accept", "application/json")
                .json(json!({ "topic": "idea" }))
                .await
                .assert_status(422_u16)
                .assert_json_path(
                    either("errors.message.0", "errors.topic.0"),
                    "The message field is required.",
                );
        }
        _ => return Err(laravel::abort(404)),
    }
    println!("held");
    Ok(())
}

/// Prints the status of an answer, and nothing else of it. Another than `expected` is an
/// error.
fn say(name: &str, response: &TestResponse, expected: u16) -> laravel::Result<()> {
    let status = response.status().as_u16();
    println!("{}", json!({ "request": name, "status": status }));
    if status == expected {
        Ok(())
    } else {
        Err(laravel::abort(status))
    }
}

/// Says why nothing was run.
fn failed(why: &str) -> ExitCode {
    eprintln!("{why}");
    ExitCode::FAILURE
}
