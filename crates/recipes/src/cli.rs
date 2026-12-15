//! The command line: one command for each recipe in the catalog, and
//! `regenerate`, `surface` and `check`.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Arg, ArgAction, ArgMatches, Command};

use crate::app;
use crate::catalog::{self, Form, Recipe};
use crate::check;
use crate::crud;
use crate::engine::Mode;
use crate::entity;
use crate::error::Error;
use crate::find;
use crate::form;
use crate::library;
use crate::list::{self, List};
use crate::module;
use crate::page;
use crate::part;
use crate::shell;
use crate::surface;

/// Runs `ignibyte` with `arguments`, the program's name first. It prints
/// what the command wrote, or `ignibyte: <reason>`, and returns the exit
/// code: 0 when done, 1 when the command refused or failed, and 2 for a
/// command line that is not one.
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

/// Prints why the command stopped, and answers exit code 1.
fn failed(error: &Error) -> ExitCode {
    eprintln!("ignibyte: {error}");
    ExitCode::FAILURE
}

/// The whole command line.
fn command() -> Result<Command, Error> {
    let dry_run = || {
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
    };
    let at = || {
        Arg::new("at")
            .long("at")
            .value_name("VERSION")
            .help("The new migration's version, `yyyy_mm_dd_hhmmss` in UTC; now if left out")
    };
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
        let mut make = Command::new(subcommand(&recipe)).about(recipe.about.clone());
        for argument in &recipe.arguments {
            let arg = Arg::new(argument.id.clone()).help(argument.help.clone());
            let arg = match argument.form {
                Form::Positional => arg.required(true),
                Form::Option => arg.long(argument.id.clone()),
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
        command = command.subcommand(make);
    }
    let command = command.subcommand(Command::new("check").about(
        "Run the app's gate: what is generated, the detectors, the surface, and the app's own format, lints and types",
    ));
    let command = command.subcommand(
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
            ),
    );
    let command = command.subcommand(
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
            ),
    );
    Ok(command.subcommand(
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
            .arg(at())
            .args(dry_run()),
    ))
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

/// Runs the subcommand `matches` names, and returns the lines to print.
fn dispatch(matches: &ArgMatches) -> Result<Vec<String>, Error> {
    // The command works in the app: rustfmt then reads the app's own
    // `rustfmt.toml`, wherever `ignibyte` was started.
    if let Some(app) = matches.get_one::<String>("root") {
        std::env::set_current_dir(app).map_err(Error::io(format!("enter {app}")))?;
    }
    let root = PathBuf::from(".");
    let Some((name, given)) = matches.subcommand() else {
        return Err(Error::Recipe("no subcommand was given".to_owned()));
    };
    if name == "surface" {
        let binary = given.get_one::<String>("bin").map(String::as_str);
        return surface::make(&root, binary, given.get_flag("check"));
    }
    if name == "find" {
        let option = |id: &str| given.get_one::<String>(id).map(String::as_str);
        return find::run(&root, option("text").unwrap_or_default(), option("kind"));
    }
    if name == "check" {
        return check::run(&root);
    }
    if name == "new" {
        let option = |id: &str| given.get_one::<String>(id).map(String::as_str);
        let arguments = app::Arguments {
            name: option("name").unwrap_or_default(),
            starter: option("starter"),
            install: !given.get_flag("no-install"),
        };
        return app::make(&root, &arguments);
    }
    let mode = match (given.get_flag("dry-run"), given.get_flag("json")) {
        (true, true) => Mode::DryRunJson,
        (true, false) => Mode::DryRun,
        (false, _) => Mode::Write,
    };
    let one = |id: &str| {
        given
            .try_get_one::<String>(id)
            .ok()
            .flatten()
            .map(String::as_str)
    };
    let many = |id: &str| -> Vec<String> {
        given
            .try_get_many::<String>(id)
            .ok()
            .flatten()
            .map(|values| values.cloned().collect())
            .unwrap_or_default()
    };
    match name {
        "regenerate" if given.get_flag("check") => {
            entity::regenerate(&root, false, None, Mode::Check)
        }
        "regenerate" => entity::regenerate(&root, given.get_flag("allow-drop"), one("at"), mode),
        "make:module" => {
            let specs = entity::specs(&root)?;
            let listed: Vec<crud::Listed<'_>> = specs
                .iter()
                .map(|(path, spec)| (path.as_str(), spec))
                .collect();
            let entities: Vec<&str> = listed.iter().map(|(path, _)| *path).collect();
            let cruds: Vec<&str> = crud::with(&root, &listed)?
                .iter()
                .map(|(path, _)| *path)
                .collect();
            module::make(
                &root,
                one("name").unwrap_or_default(),
                &entities,
                &cruds,
                mode,
            )
        }
        "make:shell" => shell::make(&root, mode),
        "make:crud" => crud::make(&root, one("entity").unwrap_or_default(), mode),
        "make:page" | "make:list" | "make:form" => {
            let specs = entity::specs(&root)?;
            let all: Vec<crud::Listed<'_>> = specs
                .iter()
                .map(|(path, spec)| (path.as_str(), spec))
                .collect();
            let list = list::Arguments {
                entity: one("entity"),
                columns: many("column"),
                filters: many("filter"),
                order: one("order"),
                per_page: one("per-page"),
            };
            let arguments = page::Arguments {
                name: one("name").unwrap_or_default(),
                path: one("path"),
                label: one("label"),
                access: one("access"),
                list: (name == "make:list")
                    .then(|| List::from_arguments(&list, &all))
                    .transpose()
                    .map_err(Error::Specs)?,
                form: (name == "make:form")
                    .then(|| form::Form::from_lines(&many("field")))
                    .transpose()
                    .map_err(Error::Specs)?,
            };
            page::make(&root, &arguments, &all, mode)
        }
        "make:component" => library::component(
            &root,
            one("name").unwrap_or_default(),
            one("about").unwrap_or_default(),
            mode,
        ),
        "make:service" | "make:command" | "make:job" | "make:notification" | "make:middleware" => {
            let arguments = part::Arguments {
                name: one("name").unwrap_or_default(),
                about: one("about").unwrap_or_default(),
                command: one("command"),
                on: one("on"),
            };
            let kind = name.strip_prefix("make:").unwrap_or(name);
            part::make(&root, kind, &arguments, mode)
        }
        "make:layout" => library::layout(
            &root,
            one("name").unwrap_or_default(),
            one("about").unwrap_or_default(),
            many("region"),
            mode,
        ),
        "make:entity" => {
            let (fields, indexes, uniques) = (many("field"), many("index"), many("unique"));
            let arguments = entity::Arguments {
                name: one("name").unwrap_or_default(),
                fields: &fields,
                indexes: &indexes,
                uniques: &uniques,
                table: one("table"),
                owner: one("owner"),
                about: one("about"),
            };
            entity::make(&root, &arguments, one("module"), one("at"), mode)
        }
        other => Err(Error::Recipe(format!(
            "the recipe behind `{other}` has no code"
        ))),
    }
}
