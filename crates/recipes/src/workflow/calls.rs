//! The calls of git in a shell command's text.
//!
//! This reads the text and runs nothing. It is a help to an agent that
//! forgot, and no wall: a command can hide what it does from any reader.

/// The characters that end one simple command and begin the next.
const BREAKS: [char; 9] = [';', '&', '|', '(', ')', '<', '>', '\n', '`'];

/// The programs whose argument is a command of its own.
const SHELLS: [&str; 6] = ["bash", "dash", "eval", "ksh", "sh", "zsh"];

/// git's own options that take the next word as their value.
const VALUED: [&str; 6] = [
    "-C",
    "-c",
    "--config-env",
    "--git-dir",
    "--namespace",
    "--work-tree",
];

/// The most commands within commands that are read.
const DEEPEST: usize = 8;

/// One call of git.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Call {
    /// Its verb: `commit`.
    pub(crate) verb: String,
    /// The folder `-C` names, if one does.
    pub(crate) folder: Option<String>,
}

/// Each call of git in `command`, those within its quotes and its
/// substitutions among them.
pub(crate) fn git(command: &str) -> Vec<Call> {
    let mut out = Vec::new();
    read(command, 0, &mut out);
    out
}

/// Adds the calls in `command`, which is `depth` commands deep, to `out`.
fn read(command: &str, depth: usize, out: &mut Vec<Call>) {
    if depth > DEEPEST {
        return;
    }
    for words in simple(command) {
        let shell = words.iter().any(|word| SHELLS.contains(&base(word)));
        for word in &words {
            // What is in quotes is a command when a shell is given it, or
            // when it is substituted.
            if (shell && word.contains(' ')) || word.contains("$(") || word.contains('`') {
                read(word, depth + 1, out);
            }
        }
        let after = words
            .iter()
            .position(|word| base(word) == "git")
            .and_then(|at| words.get(at + 1..));
        out.extend(after.and_then(called));
    }
}

/// The call whose words after `git` are `words`; none without a verb.
fn called(words: &[String]) -> Option<Call> {
    let mut folder = None;
    let mut rest = words.iter();
    while let Some(word) = rest.next() {
        if !word.starts_with('-') {
            return Some(Call {
                verb: word.clone(),
                folder,
            });
        }
        if VALUED.contains(&word.as_str()) {
            let value = rest.next();
            if word == "-C" {
                folder = value.cloned();
            }
        }
    }
    None
}

/// The program `word` names, without its folder.
fn base(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

/// The simple commands of `command`, each its words without their quotes.
fn simple(command: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut word: Option<String> = None;
    // The quote being read.
    let mut within: Option<char> = None;
    let mut rest = command.chars();
    while let Some(c) = rest.next() {
        match within {
            Some(mark) if c == mark => within = None,
            Some('"') if c == '\\' => word.get_or_insert_default().extend(rest.next()),
            None if c == '\'' || c == '"' => {
                within = Some(c);
                word.get_or_insert_default();
            }
            None if c == '\\' => {
                // A line that goes on is one line.
                let next = rest.next().filter(|next| *next != '\n');
                if let Some(next) = next {
                    word.get_or_insert_default().push(next);
                }
            }
            None if BREAKS.contains(&c) => {
                words.extend(word.take());
                out.push(std::mem::take(&mut words));
            }
            None if c.is_whitespace() => words.extend(word.take()),
            _ => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    out.push(words);
    out
}
