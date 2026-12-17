//! The icons an app may name: lucide's, by the names its package gives them.
//! A name is judged here, so a spec is held to the set with no package
//! installed.

/// An icon a line: its name, then each older name its package still exports it
/// by.
const NAMES: &str = include_str!("icons.txt");

/// How many names are told to someone whose own is none.
const NEAR: usize = 5;

/// Each icon's name with its older ones.
fn all() -> impl Iterator<Item = (&'static str, std::str::SplitWhitespace<'static>)> {
    NAMES.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        Some((words.next()?, words))
    })
}

/// Why `name` is refused as an icon; none when it is one.
pub(crate) fn refused(name: &str) -> Option<String> {
    if all().any(|(icon, _)| icon == name) {
        return None;
    }
    let near = near(name);
    let near = if near.is_empty() {
        String::new()
    } else {
        format!("; near it are `{}`", near.join("`, `"))
    };
    Some(format!(
        "`{name}` is no icon{near}; https://lucide.dev/icons shows them all"
    ))
}

/// `name` as the package's own components are named: `circle-user` is
/// `CircleUser`.
fn pascal(name: &str) -> String {
    name.split('-')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + letters.as_str()
            })
        })
        .collect()
}

fn near(name: &str) -> Vec<&'static str> {
    if let Some(icon) = drawn(&pascal(name)) {
        return vec![icon];
    }
    let asked: Vec<&str> = name.split('-').filter(|word| !word.is_empty()).collect();
    let mut found: Vec<(usize, usize, &'static str)> = all()
        .filter_map(|(icon, _)| {
            let shared = icon.split('-').filter(|word| asked.contains(word)).count();
            (shared > 0).then_some((shared, icon.len(), icon))
        })
        .collect();
    found.sort_by(|left, right| right.0.cmp(&left.0).then(left.1.cmp(&right.1)));
    found
        .into_iter()
        .take(NEAR)
        .map(|(_, _, icon)| icon)
        .collect()
}

/// The icon the component `name` of the package draws, by any name it is
/// exported as; none for what is no icon.
fn drawn(name: &str) -> Option<&'static str> {
    let of = |name: &str| {
        all().find_map(|(icon, mut older)| {
            (pascal(icon) == name || older.any(|older| older == name)).then_some(icon)
        })
    };
    of(name)
}
