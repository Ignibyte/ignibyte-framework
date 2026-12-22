//! The app served with a clock its scenarios move. `ignibyte scenarios` writes this
//! program into the app's `target/clock/`, for a scenario whose model says `clock`, and
//! builds it there: the app itself has no part of it.
//!
//! It is the app's own server and commands. When it serves, it also listens on the Unix
//! socket `SCENARIO_CLOCK` names, for `travel <seconds>` and `back`, one line a
//! connection, and answers `ok` once the clock has moved, or why it has not.

use std::io;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
use std::io::Write;
use std::os::unix::net::UnixListener;
use std::os::unix::net::UnixStream;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

/// How long either side of a connection may keep the other waiting.
const PATIENCE: Duration = Duration::from_secs(5);

/// The most bytes a line has: the longest there is, and some to spare.
const LONGEST: u64 = 64;

/// The furthest the clock goes from the present, in seconds: ten years of 365 days,
/// well inside what Laravel's clock holds, which panics past it.
const FURTHEST: u64 = 315_360_000;

fn main() -> ExitCode {
    // A command a step runs is this program too, and only the server has a clock to move.
    let serves = std::env::args_os().len() == 1;
    let Some(path) = std::env::var_os("SCENARIO_CLOCK").filter(|_| serves) else {
        return app::configure().run();
    };
    let listener = match UnixListener::bind(&path) {
        Ok(listener) => listener,
        Err(error) => return failed(&format!("the clock's socket cannot be opened: {error}")),
    };
    let held = room(app::create);
    let kept = Arc::clone(&held);
    // `run` writes `.env` into the environment and asks that no thread be there before
    // it, so the clock's starts once the app has booted.
    let created = app::configure()
        .booted(move |_| async move {
            if let Some(clock) = kept.get().cloned() {
                thread::spawn(move || {
                    answer(&listener, |ahead| {
                        match ahead {
                            Some(amount) => clock.travel(amount),
                            None => clock.travel_back(),
                        };
                    });
                });
            }
        })
        .try_create();
    let app = match created {
        Ok(app) => app,
        Err(error) => return failed(&error.to_string()),
    };
    if held.set(app.clone()).is_err() {
        return failed("the clock was given two apps");
    }
    app.run()
}

/// Room for one of what `maker` makes, which is not called: it says which type, so this
/// program names none of Laravel's and depends on the app alone.
fn room<T>(_maker: fn() -> T) -> Arc<OnceLock<T>> {
    Arc::new(OnceLock::new())
}

/// Says why the app is not served.
fn failed(why: &str) -> ExitCode {
    eprintln!("{why}");
    ExitCode::FAILURE
}

/// Answers each connection of `listener` in its turn. `set` moves the clock on by an
/// amount, or back to the present.
fn answer(listener: &UnixListener, set: impl Fn(Option<Duration>)) {
    let mut ahead = 0;
    while let Ok((stream, _)) = listener.accept() {
        // One that says nothing in time is let go, and the next is heard.
        if let Err(error) = heard(&stream, &mut ahead, &set) {
            eprintln!("the clock let a connection go: {error}");
        }
    }
}

/// Reads the line of `stream`, does what it asks and answers it. `ahead` is how many
/// seconds the clock was moved since it was last at the present.
fn heard(
    mut stream: &UnixStream,
    ahead: &mut u64,
    set: impl Fn(Option<Duration>),
) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut line = String::new();
    BufReader::new(stream.take(LONGEST)).read_line(&mut line)?;
    let said = match asked(&line, *ahead) {
        Ok(Some(seconds)) => {
            set(Some(Duration::from_secs(seconds)));
            *ahead += seconds;
            "ok".to_owned()
        }
        Ok(None) => {
            set(None);
            *ahead = 0;
            "ok".to_owned()
        }
        Err(why) => why,
    };
    writeln!(stream, "{said}")
}

/// The seconds `line` moves the clock by, or none when it asks for the present.
fn asked(line: &str, ahead: u64) -> Result<Option<u64>, String> {
    if line == "back\n" {
        return Ok(None);
    }
    let seconds = line
        .strip_prefix("travel ")
        .and_then(|rest| rest.strip_suffix('\n'))
        .and_then(|number| number.parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .ok_or("the clock takes `travel <seconds>`, a whole number from 1, or `back`")?;
    match ahead.checked_add(seconds) {
        Some(sum) if sum <= FURTHEST => Ok(Some(seconds)),
        _ => Err(format!(
            "the clock goes {FURTHEST} seconds from the present at most"
        )),
    }
}
