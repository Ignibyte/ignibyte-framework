//! What a region of a guide says of one capability, from the wiki's revision alone.

use crate::guide::Reader;
use crate::product::Capability;
use crate::product::SCENARIO;
use crate::product::Scenario;
use crate::wiki::Revision;

/// What a region says before the first revision.
pub(super) const NOTHING: &str =
    "Not told yet: `ignibyte wiki revise` writes this once the tests have passed.\n";

/// What stands before the name of the scenario an example is of.
const EXAMPLE: &str = "<!-- example ";

/// What stands after it.
const CLOSE: &str = " -->";

/// What a thing that is typed at a shell is called among a capability's `uses`.
const COMMAND: &str = "command:";

/// What a region says it is of before the first revision.
pub(super) const NONE: &str = "none";

/// The lines that tell `capability` to `reader`, as `revision` has it. Each example names
/// its line there by that line's digest.
pub(super) fn region(reader: Reader, capability: &Capability, revision: &Revision) -> String {
    let model = &revision.model;
    let mut out = format!("## {}\n", capability.about().trim_end_matches('.'));
    let kept = |scenario: &Scenario| {
        let name = format!("{SCENARIO}{}/{}", capability.name, scenario.id);
        let rules = model.rules.iter().filter(move |rule| rule.held_by == name);
        rules.collect::<Vec<_>>()
    };
    if reader == Reader::Operator {
        out.push_str(&format!("\nWho does it: {}.\n", capability.actor()));
    }
    for scenario in &capability.scenarios {
        let name = format!("{}/{}", capability.name, scenario.id);
        let line = revision.told.get(&name).map_or(NONE, String::as_str);
        out.push_str(&format!(
            "\n### {}\n\n{EXAMPLE}{name} {line}{CLOSE}\n\n",
            capitalized(&scenario.id.replace('-', " "))
        ));
        match reader {
            Reader::User => example(&mut out, scenario),
            Reader::Operator => out.push_str(&format!(
                "What is then true: {}.\n",
                scenario.outcome.trim_end_matches('.')
            )),
        }
        for rule in kept(scenario) {
            out.push_str(&format!("\nThe rule it shows: {}\n", rule.says));
            let place = model.source(&format!("rule:{}", rule.name));
            if let Some(place) = place.filter(|_| reader == Reader::Operator) {
                out.push_str(&format!("It is told at `{}`.\n", place.place));
            }
        }
    }
    if reader == Reader::Operator {
        out.push_str("\n### What to run\n\n```bash\n");
        let commands = capability.uses.iter();
        let named = commands.filter_map(|one| one.strip_prefix(COMMAND));
        for command in named {
            out.push_str(&format!("cargo run --quiet -- {command}\n"));
        }
        out.push_str(&format!(
            "ignibyte scenarios {}\nignibyte wiki revise --check\n```\n",
            capability.name
        ));
    }
    out
}

/// Adds `scenario` to `out` as something to do.
fn example(out: &mut String, scenario: &Scenario) {
    out.push_str(&format!("Start: {}\n\n", scenario.starts));
    for step in &scenario.steps {
        out.push_str(&format!("1. {step}\n"));
    }
    out.push_str(&format!("\nThen: {}\n", scenario.outcome));
    if !scenario.cases.is_empty() {
        out.push_str("\n| Field | Value | The product says it is |\n|---|---|---|\n");
    }
    for case in &scenario.cases {
        let field = case.field.split('/').next_back().unwrap_or(&case.field);
        out.push_str(&format!(
            "| {} | `{}` | {} |\n",
            field.replace('_', " "),
            case.value,
            case.then.name()
        ));
    }
}

/// The scenarios whose examples stand in `text`, a guide's page, each with its line there.
pub(super) fn shown(text: &str) -> Vec<(usize, &str)> {
    let lines = (1..).zip(text.lines());
    let opened = lines.filter_map(|(line, text)| Some((line, text.strip_prefix(EXAMPLE)?)));
    opened
        .map(|(line, name)| (line, name.split(' ').next().unwrap_or_default()))
        .collect()
}

/// `text` with its first letter a capital.
fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|first| first.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}
