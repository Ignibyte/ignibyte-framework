//! The calls of git in a shell command's text.
//!
//! This reads the text and runs nothing. It is a help to an agent that
//! forgot, and no wall: a command can hide what it does from any reader.

use std::iter::Peekable;
use std::str::Chars;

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

/// git's options that name another repository or another tree.
const ELSEWHERE: [&str; 2] = ["--git-dir", "--work-tree"];

/// The variables that do.
const VARIABLES: [&str; 3] = ["GIT_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE"];

/// The verbs that leave what is staged as it is.
const READS: [&str; 14] = [
    "blame",
    "cat-file",
    "describe",
    "diff",
    "fetch",
    "grep",
    "hash-object",
    "log",
    "ls-files",
    "ls-tree",
    "rev-list",
    "rev-parse",
    "show",
    "status",
];

/// The options of `git commit` that take no value and leave what is committed
/// to what is staged, less their `--`.
const PLAIN: [&str; 14] = [
    "allow-empty",
    "allow-empty-message",
    "dry-run",
    "edit",
    "gpg-sign",
    "long",
    "no-edit",
    "no-gpg-sign",
    "no-signoff",
    "no-status",
    "quiet",
    "signoff",
    "status",
    "verbose",
];

/// Those that take one.
const GIVEN: [&str; 8] = [
    "author",
    "cleanup",
    "date",
    "file",
    "message",
    "reuse-message",
    "template",
    "trailer",
];

/// The letters of both.
const LETTERS: (&str, &str) = ("eqsvS", "CFmt");

/// The words of a decision on a review, each one of these, in a row.
const DECIDING: [&[&str]; 3] = [&["wf"], &["review"], &["accept", "refuse"]];

/// The most commands within commands that are read.
const DEEPEST: usize = 8;

/// One call of git.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Call {
    /// Its verb: `commit`.
    pub(crate) verb: String,
    /// The folder `-C` names, if one does.
    pub(crate) folder: Option<String>,
    /// Whether it names another repository or tree in another way.
    is_elsewhere: bool,
    /// The words after its verb.
    rest: Vec<String>,
}

/// Why what `commit`, a call of `git commit` in `command`, would commit cannot
/// be told from what is staged now; none when it can. `before` are the calls
/// before it.
pub(crate) fn unsure(command: &str, before: &[Call], commit: &Call) -> Option<String> {
    if commit.is_elsewhere || VARIABLES.iter().any(|name| command.contains(name)) {
        return Some("it names another repository, index or tree".to_owned());
    }
    if let Some(call) = before
        .iter()
        .find(|call| !READS.contains(&call.verb.as_str()))
    {
        return Some(format!(
            "`git {}` before it may change what is staged",
            call.verb
        ));
    }
    let mut rest = commit.rest.iter();
    while let Some(word) = rest.next() {
        let (is_known, takes) = option(word);
        if !is_known {
            return Some(format!("`{word}` may commit more than what is staged"));
        }
        if takes {
            rest.next();
        }
    }
    None
}

/// Whether `word`, of a call of `git commit`, leaves what is committed to what
/// is staged, and whether the next word is its value.
fn option(word: &str) -> (bool, bool) {
    if let Some(name) = word.strip_prefix("--") {
        let (name, value) = name
            .split_once('=')
            .map_or((name, None), |(name, value)| (name, Some(value)));
        let is_given = GIVEN.contains(&name);
        return (
            is_given || PLAIN.contains(&name),
            is_given && value.is_none(),
        );
    }
    let Some(letters) = word.strip_prefix('-').filter(|letters| !letters.is_empty()) else {
        // A path.
        return (false, false);
    };
    for (at, letter) in letters.char_indices() {
        if LETTERS.1.contains(letter) {
            // The rest of the word is its value, when there is a rest.
            return (true, at.saturating_add(1) == letters.len());
        }
        if !LETTERS.0.contains(letter) {
            return (false, false);
        }
        if letter == 'S' {
            return (true, false);
        }
    }
    (true, false)
}

/// Whether `command` decides on a review, `ignibyte wf review accept` or `refuse`, by
/// itself or in a shell that it starts.
pub(crate) fn decides(command: &str) -> bool {
    deciding(command, 0)
}

/// [`decides`], of a command which is `depth` commands deep.
fn deciding(command: &str, depth: usize) -> bool {
    depth <= DEEPEST
        && simple(command).iter().any(|words| {
            let mut runs = words.windows(DECIDING.len());
            let is_one = runs.any(|run| {
                let mut pairs = run.iter().zip(DECIDING);
                pairs.all(|(word, wanted)| wanted.contains(&word.as_str()))
            });
            let is_shell = words.iter().any(|word| SHELLS.contains(&base(word)));
            let mut inner = words.iter().filter(|word| {
                (is_shell && word.contains(' ')) || word.contains("$(") || word.contains('`')
            });
            is_one || inner.any(|word| deciding(word, depth.saturating_add(1)))
        })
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
    let mut is_elsewhere = false;
    let mut rest = words.iter();
    while let Some(word) = rest.next() {
        if !word.starts_with('-') {
            return Some(Call {
                verb: word.clone(),
                folder,
                is_elsewhere,
                rest: rest.cloned().collect(),
            });
        }
        is_elsewhere |= ELSEWHERE.iter().any(|name| word.starts_with(name));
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

/// The simple commands of `command`, each its words without their quotes. A
/// redirection is none of its command's words, and what a here-document holds
/// is read only when a shell is given it, or when it substitutes a command.
fn simple(command: &str) -> Vec<Vec<String>> {
    let mut reader = Reader::default();
    let mut rest = command.chars().peekable();
    while let Some(c) = rest.next() {
        reader.take(c, &mut rest);
    }
    reader.end_command();
    reader.commands
}

/// The rest of a command being read.
type Rest<'command> = Peekable<Chars<'command>>;

/// A here-document whose lines have not come yet.
#[derive(Debug)]
struct Document {
    /// The line that ends it.
    last: String,
    /// Whether nothing in it is substituted.
    is_plain: bool,
}

/// What [`simple`] has read.
#[derive(Debug, Default)]
struct Reader {
    /// The commands that have ended.
    commands: Vec<Vec<String>>,
    /// The words of the one being read.
    words: Vec<String>,
    /// The word being read.
    word: Option<String>,
    /// The quote being read.
    within: Option<char>,
    /// Whether the next word is a redirection's file.
    is_aside: bool,
    /// The documents the line promised.
    documents: Vec<Document>,
    /// How many commands had ended when the line began.
    line: usize,
}

impl Reader {
    /// Reads `c`, and what of `rest` belongs to it.
    fn take(&mut self, c: char, rest: &mut Rest<'_>) {
        match self.within {
            Some(mark) if c == mark => self.within = None,
            Some('"') if c == '\\' => self.word.get_or_insert_default().extend(rest.next()),
            None if c == '\'' || c == '"' => {
                self.within = Some(c);
                self.word.get_or_insert_default();
            }
            None if c == '\\' => {
                // A line that goes on is one line.
                let next = rest.next().filter(|next| *next != '\n');
                if let Some(next) = next {
                    self.word.get_or_insert_default().push(next);
                }
            }
            None if c == '<' && rest.peek() == Some(&'<') => self.document(rest),
            None if matches!(c, '<' | '>') || (c == '&' && rest.peek() == Some(&'>')) => {
                // `2>` names no word, and `2 >` does.
                let is_stream = |word: &String| word.chars().all(|c| c.is_ascii_digit());
                self.word = self.word.take().filter(|word| !is_stream(word));
                self.end_word();
                while rest
                    .next_if(|next| matches!(next, '>' | '&' | '|'))
                    .is_some()
                {}
                self.is_aside = true;
            }
            None if BREAKS.contains(&c) => {
                self.end_command();
                if c == '\n' {
                    self.documents(rest);
                }
            }
            None if c.is_whitespace() => self.end_word(),
            _ => self.word.get_or_insert_default().push(c),
        }
    }

    /// Ends the word being read.
    fn end_word(&mut self) {
        if let Some(word) = self.word.take()
            && !std::mem::take(&mut self.is_aside)
        {
            self.words.push(word);
        }
    }

    /// Ends the command being read.
    fn end_command(&mut self) {
        self.end_word();
        self.is_aside = false;
        self.commands.push(std::mem::take(&mut self.words));
    }

    /// Reads what follows the first `<` of `<<`: a document's last line, or the
    /// `<<<` before a word.
    fn document(&mut self, rest: &mut Rest<'_>) {
        self.end_word();
        rest.next();
        if rest.next_if_eq(&'<').is_some() {
            return;
        }
        rest.next_if_eq(&'-');
        while rest.next_if(|c| matches!(c, ' ' | '\t')).is_some() {}
        let mut last = String::new();
        let mut is_plain = false;
        while let Some(c) = rest.next_if(|c| !c.is_whitespace() && !BREAKS.contains(c)) {
            if matches!(c, '\'' | '"' | '\\') {
                is_plain = true;
            } else {
                last.push(c);
            }
        }
        self.documents.push(Document { last, is_plain });
    }

    /// Reads the documents the line that just ended promised.
    fn documents(&mut self, rest: &mut Rest<'_>) {
        for document in std::mem::take(&mut self.documents) {
            let mut text = String::new();
            loop {
                let mut line = String::new();
                while let Some(c) = rest.next_if(|c| *c != '\n') {
                    line.push(c);
                }
                let is_over = rest.next().is_none();
                if line.trim_start_matches('\t') == document.last {
                    break;
                }
                text.push_str(&line);
                text.push('\n');
                if is_over {
                    break;
                }
            }
            let is_run = self
                .commands
                .iter()
                .skip(self.line)
                .flatten()
                .any(|word| SHELLS.contains(&base(word)));
            if is_run {
                self.commands.extend(simple(&text));
            } else if !document.is_plain {
                // A word: [`read`] looks in it for what it substitutes.
                self.commands.push(vec![text]);
            }
        }
        self.line = self.commands.len();
    }
}
