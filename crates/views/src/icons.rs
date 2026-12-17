//! The icons an app may name: lucide's, each with its drawing. A name is judged
//! here, so a page is held to the set with no package installed.

/// An icon a line: its name, a tab, and its drawing, or `=` and the icon it is
/// another name of. The first lines, which start with `#`, say whose they are.
const ICONS: &str = include_str!("icons.txt");

/// How many names are told to someone whose own is none.
const NEAR: usize = 5;

/// Each icon's name with its drawing.
fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    ICONS
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('\t'))
}

/// The drawing of the icon `name`: the shapes in its `svg`; none when it is no
/// icon.
#[must_use]
pub fn drawing(name: &str) -> Option<&'static str> {
    let of = |name: &str| all().find_map(|(icon, drawing)| (icon == name).then_some(drawing));
    let drawing = of(name)?;
    drawing.strip_prefix('=').map_or(Some(drawing), of)
}

/// Why `name` is refused as an icon; none when it is one.
#[must_use]
pub fn refused(name: &str) -> Option<String> {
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

/// `name` in the words the icons are named by: `CircleUser` is `circle-user`.
fn words(name: &str) -> Vec<String> {
    let mut spaced = String::new();
    for letter in name.chars() {
        if letter.is_uppercase() {
            spaced.push('-');
        }
        spaced.extend(letter.to_lowercase());
    }
    spaced
        .split(['-', '_', ' '])
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The icons whose names share the most words with `name`, the shortest first
/// among equals.
fn near(name: &str) -> Vec<&'static str> {
    let asked = words(name);
    if let Some((icon, _)) = all().find(|(icon, _)| *icon == asked.join("-")) {
        return vec![icon];
    }
    let mut found: Vec<(usize, usize, &'static str)> = all()
        .filter_map(|(icon, _)| {
            let shared = icon
                .split('-')
                .filter(|word| asked.iter().any(|one| one == word))
                .count();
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
