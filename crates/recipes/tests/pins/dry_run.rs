//! The dry run: it lists exactly what the run writes, and writes nothing.

use crate::golden;
use crate::support;

/// The paths a `ignibyte.writes/1` document lists.
fn listed(json: &str) -> Result<Vec<String>, String> {
    let document: serde_json::Value = serde_json::from_str(json)
        .map_err(|error| format!("the dry run printed no JSON: {error}\n{json}"))?;
    if document.get("schema").and_then(serde_json::Value::as_str) != Some("ignibyte.writes/1") {
        return Err(format!(
            "the document's `schema` is not `ignibyte.writes/1`: {json}"
        ));
    }
    let writes = document
        .get("writes")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| format!("the document has no `writes`: {json}"))?;
    let mut paths = Vec::new();
    for write in writes {
        let field = |name: &str| write.get(name).and_then(serde_json::Value::as_str);
        match (
            field("path"),
            field("kind"),
            field("recipe"),
            write.get("exists").and_then(serde_json::Value::as_bool),
        ) {
            (Some(path), Some(_), Some("entity"), Some(_)) => paths.push(path.to_owned()),
            _ => {
                return Err(format!(
                    "a write lacks `path`, `kind`, `recipe` or `exists`: {write}"
                ));
            }
        }
    }
    paths.sort();
    Ok(paths)
}

#[test]
fn a_dry_run_lists_what_the_run_writes_and_writes_nothing() -> Result<(), String> {
    let app = support::scratch("dry-run", &support::seed())?;
    let before = support::tree(&app)?;
    let mut json = golden::NOTE.to_vec();
    json.extend(["--dry-run", "--json"]);
    let listed = listed(&support::done(&app, &json)?.stdout)?;
    let mut text = golden::NOTE.to_vec();
    text.push("--dry-run");
    let lines = support::done(&app, &text)?.stdout;
    let untouched = support::differences(&before, &support::tree(&app)?);
    if !untouched.is_empty() {
        return Err(format!("the dry run wrote:\n  {}", untouched.join("\n  ")));
    }
    support::done(&app, golden::NOTE)?;
    let after = support::tree(&app)?;
    let mut written: Vec<String> = after
        .iter()
        .filter(|(path, bytes)| before.get(*path) != Some(*bytes))
        .map(|(path, _)| path.clone())
        .collect();
    written.sort();
    if listed != written {
        return Err(format!(
            "the dry run lists {listed:?}, and the run wrote {written:?}"
        ));
    }
    for path in &written {
        if !lines.contains(&format!("would write {path}")) {
            return Err(format!(
                "the dry run's lines do not hold `would write {path}`: {lines}"
            ));
        }
    }
    Ok(())
}

#[test]
fn a_dry_run_refuses_what_the_run_refuses() -> Result<(), String> {
    let app = support::scratch("dry-run-refusal", &golden::golden())?;
    let mut arguments = golden::NOTE.to_vec();
    arguments.push("--dry-run");
    let dry = support::run(&app, &arguments)?;
    let real = support::run(&app, golden::NOTE)?;
    if dry.code == Some(1) && dry.code == real.code && dry.stderr == real.stderr {
        Ok(())
    } else {
        Err(format!(
            "the dry run exited {:?} saying `{}`, and the run {:?} saying `{}`",
            dry.code, dry.stderr, real.code, real.stderr
        ))
    }
}
