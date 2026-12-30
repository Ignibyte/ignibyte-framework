//! A recipe's command as a spec has it, in words.

/// The words of `text`, parted as a shell parts them.
pub(crate) fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    for one in text.chars() {
        match quote {
            Some(mark) if one == mark => quote = None,
            None if matches!(one, '\'' | '"') => {
                quote = Some(one);
                word.get_or_insert_default();
            }
            None if one.is_whitespace() => out.extend(word.take()),
            Some(_) | None => word.get_or_insert_default().push(one),
        }
    }
    out.extend(word);
    out
}

/// A recipe's command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Command {
    /// The command, `make:action`.
    pub(crate) verb: String,
    /// The name of what it makes; none when it takes none.
    pub(crate) name: Option<String>,
    /// Each option with its value, in order.
    options: Vec<(String, String)>,
}

impl Command {
    /// The command `text` is; none when it says nothing.
    pub(crate) fn read(text: &str) -> Option<Self> {
        let mut words = words(text).into_iter();
        let verb = words.next()?;
        let mut name = None;
        let mut options = Vec::new();
        let mut words = words.peekable();
        while let Some(word) = words.next() {
            let Some(option) = word.strip_prefix("--") else {
                name.get_or_insert(word);
                continue;
            };
            if let Some((option, value)) = option.split_once('=') {
                options.push((option.to_owned(), value.to_owned()));
            } else {
                let value = words.next_if(|next| !next.starts_with("--"));
                options.push((option.to_owned(), value.unwrap_or_default()));
            }
        }
        Some(Self {
            verb,
            name,
            options,
        })
    }

    /// Each value given for one of the options `names`.
    pub(crate) fn given(&self, names: &[&str]) -> Vec<&str> {
        self.options
            .iter()
            .filter(|(option, _)| names.contains(&option.as_str()))
            .map(|(_, value)| value.as_str())
            .collect()
    }

    /// What it is called in a line: its verb and the name it is given.
    pub(crate) fn called(&self) -> String {
        match &self.name {
            Some(name) => format!("{} {name}", self.verb),
            None => self.verb.clone(),
        }
    }

    /// The entities it is on, or writes, or lists.
    pub(crate) fn entities(&self) -> Vec<&str> {
        // A new entity's `--write` is who may write it.
        if self.verb == "make:entity" {
            return Vec::new();
        }
        let mut out = self.given(&["on", "entity", "write", "live"]);
        // `<name> <show> of <Entity> …`
        let panels = self.given(&["panel"]).into_iter();
        out.extend(panels.filter_map(|panel| panel.split_once(" of ")?.1.split(' ').next()));
        if self.verb == "make:crud" {
            out.extend(self.name.as_deref());
        }
        out
    }

    /// The fields it writes.
    pub(crate) fn writes(&self) -> Vec<&str> {
        self.given(&["field", "sets", "clears"])
            .into_iter()
            .map(first)
            .collect()
    }

    /// The fields it shows or orders by.
    pub(crate) fn shows(&self) -> Vec<&str> {
        self.given(&[
            "column", "search", "filter", "sort", "order", "show", "total",
        ])
        .into_iter()
        .map(|value| first(value.strip_prefix("sum:").unwrap_or(value)))
        .collect()
    }
}

/// The name `value` begins with.
fn first(value: &str) -> &str {
    value.split([':', '=', '.']).next().unwrap_or(value)
}
