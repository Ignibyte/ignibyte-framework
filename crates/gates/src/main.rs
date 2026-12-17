//! `ignibyte-gates <markup|scaffold|handbuilt|data|views> <root>…`: the markup,
//! the scaffold, the hand-built, the data or the views detector over each root. It
//! prints each finding and exits 0 when there is none, 1 when there is one,
//! and 2 when a root is no folder or cannot be judged, or the arguments name
//! no detector.

use std::path::Path;
use std::process::ExitCode;

use ignibyte_gates::Error;
use ignibyte_gates::data;
use ignibyte_gates::handbuilt;
use ignibyte_gates::markup;
use ignibyte_gates::scaffold;
use ignibyte_gates::views;

/// What `--help` would say: the detectors and their roots.
const USAGE: &str = "usage: ignibyte-gates <markup|scaffold|handbuilt|data|views> <root>…";

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let detector = arguments.next().unwrap_or_default();
    let roots: Vec<String> = arguments.collect();
    let check: fn(&Path) -> Result<Vec<String>, Error> = match detector.as_str() {
        "markup" => |root| Ok(printed(&markup::check(root)?)),
        "scaffold" => |root| Ok(printed(&scaffold::check(root)?)),
        "data" => |root| Ok(printed(&data::check(root)?)),
        "views" => |root| Ok(printed(&views::check(root)?)),
        "handbuilt" => |root| Ok(printed(&handbuilt::check(root)?)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    if roots.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    if let Some(root) = roots.iter().find(|root| !Path::new(root).is_dir()) {
        eprintln!("ignibyte-gates: `{root}` is not a folder");
        return ExitCode::from(2);
    }
    let mut found = 0;
    for root in &roots {
        match check(Path::new(root)) {
            Ok(findings) => {
                for finding in &findings {
                    println!("{finding}");
                }
                found += findings.len();
            }
            Err(error) => {
                eprintln!("ignibyte-gates: {error}");
                return ExitCode::from(2);
            }
        }
    }
    let count = roots.len();
    if found > 0 {
        eprintln!("ignibyte-gates {detector}: {found} findings in {count} root(s)");
        return ExitCode::FAILURE;
    }
    println!("ignibyte-gates {detector}: {count} root(s), no finding");
    ExitCode::SUCCESS
}

/// Each finding as it prints.
fn printed<T: ToString>(findings: &[T]) -> Vec<String> {
    findings.iter().map(ToString::to_string).collect()
}
