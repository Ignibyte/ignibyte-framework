//! Laravel's starter at the pin, `laravel/rust` v0.3.0: the files of its
//! `src/` that hold a mark, and how many of it each holds. An app made
//! from the starter has these before its first recipe. The list moves
//! with the pin.

/// A starter file, a mark it holds, and how many.
const HOLDS: [(&str, &str, usize); 8] = [
    ("src/console/inspire.rs", "command", 1),
    ("src/events/mod.rs", "event", 1),
    ("src/http/handlers/welcome.rs", "handler", 1),
    (
        "src/http/middleware/handle_inertia_requests.rs",
        "middleware",
        1,
    ),
    ("src/http/middleware/mod.rs", "middleware", 1),
    ("src/listeners/mod.rs", "listener", 1),
    ("src/models/user.rs", "factory", 1),
    ("src/models/user.rs", "model", 1),
];

/// How many of `mark` the starter's file at `path` holds; none for a file
/// that is not the starter's or does not hold the mark.
pub(super) fn holds(path: &str, mark: &str) -> usize {
    HOLDS
        .iter()
        .find(|(file, held, _)| *file == path && *held == mark)
        .map_or(0, |(_, _, count)| *count)
}
