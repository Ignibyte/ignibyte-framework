//! Where the parts of a spec's file stand in it, by line. The file has been read as
//! TOML beforehand: this finds lines, and judges nothing.

/// A table of the file, or what stands before the first one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Table {
    /// Its name; empty for what stands before the first.
    pub(crate) name: String,
    /// Its first line and its last, from 1.
    pub(crate) lines: (usize, usize),
    /// Its keys, each with its lines.
    pub(crate) keys: Vec<(String, (usize, usize))>,
}

/// The tables of `text`, in order.
pub(crate) fn tables(text: &str) -> Vec<Table> {
    let mut out = vec![Table {
        name: String::new(),
        lines: (1, 0),
        keys: Vec::new(),
    }];
    let mut value = Value::default();
    let lines = text.lines().enumerate();
    for (nth, line) in lines {
        let number = nth.saturating_add(1);
        let is_within = value.is_open();
        let trimmed = line.trim();
        if !is_within && (trimmed.is_empty() || trimmed.starts_with('#')) {
            continue;
        }
        if !is_within && trimmed.starts_with('[') {
            let name = trimmed
                .trim_start_matches('[')
                .split(']')
                .next()
                .unwrap_or_default();
            out.push(Table {
                name: name.trim().to_owned(),
                lines: (number, number),
                keys: Vec::new(),
            });
            continue;
        }
        value.read(line);
        let Some(table) = out.last_mut() else {
            continue;
        };
        table.lines.1 = number;
        if is_within {
            if let Some((_, lines)) = table.keys.last_mut() {
                lines.1 = number;
            }
        } else {
            let key = trimmed.split('=').next().unwrap_or_default();
            let key = key.trim().trim_matches(['"', '\'']);
            table.keys.push((key.to_owned(), (number, number)));
        }
    }
    out
}

/// The value being read, as far as it says whether it goes on over the line.
#[derive(Debug, Default)]
struct Value {
    /// The brackets that are open.
    depth: usize,
    /// The mark that closes the text being read.
    text: Option<&'static str>,
}

impl Value {
    /// Whether the next line is still of it.
    const fn is_open(&self) -> bool {
        self.depth > 0 || self.text.is_some()
    }

    /// Reads `line`.
    fn read(&mut self, line: &str) {
        let mut rest = line;
        while let Some(first) = rest.chars().next() {
            if let Some(mark) = self.text {
                if first == '\\' && mark.starts_with('"') {
                    rest = after(rest, 2);
                } else if let Some(next) = rest.strip_prefix(mark) {
                    self.text = None;
                    rest = next;
                } else {
                    rest = after(rest, 1);
                }
                continue;
            }
            let opened = ["\"\"\"", "'''", "\"", "'"]
                .into_iter()
                .find(|mark| rest.starts_with(mark));
            if let Some(mark) = opened {
                self.text = Some(mark);
                rest = rest.strip_prefix(mark).unwrap_or_default();
                continue;
            }
            match first {
                '#' => break,
                '[' | '{' => self.depth = self.depth.saturating_add(1),
                ']' | '}' => self.depth = self.depth.saturating_sub(1),
                _ => {}
            }
            rest = after(rest, 1);
        }
        // Only a text of three marks goes on over a line.
        if self.text.is_some_and(|mark| mark.len() == 1) {
            self.text = None;
        }
    }
}

/// `text` less its first `count` characters.
fn after(text: &str, count: usize) -> &str {
    let at = text.char_indices().nth(count).map(|(at, _)| at);
    at.and_then(|at| text.get(at..)).unwrap_or_default()
}

/// The lines of `text` that `ranges` name, in order, each from 1.
pub(crate) fn cut(text: &str, ranges: &[(usize, usize)]) -> String {
    let mut out = String::new();
    let lines = text.lines().enumerate();
    for (nth, line) in lines {
        let number = nth.saturating_add(1);
        if ranges
            .iter()
            .any(|(from, to)| (*from..=*to).contains(&number))
        {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}
