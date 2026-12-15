//! The page as it is put together: the library's components, and how they
//! are written down. The app's own formatter lays the lines out afterwards,
//! so all that matters here is that no white space changes what is said.

/// A part of the page.
#[derive(Clone, Debug)]
pub(crate) enum Node {
    /// A component.
    Element(Built),
    /// Text.
    Text(String),
    /// Code, without its braces.
    Code(String),
    /// Several on one line, with nothing around them.
    Several(Vec<Node>),
}

/// A component, as the page holds it.
#[derive(Clone, Debug)]
pub(crate) struct Built {
    /// Its name; empty for a fragment.
    pub(crate) name: String,
    /// Its props, each as written.
    pub(crate) props: Vec<String>,
    /// What it holds.
    pub(crate) children: Vec<Node>,
    /// Whether what it holds is one line of text.
    pub(crate) line: bool,
}

impl Built {
    /// `name` around `children`.
    pub(crate) fn new(name: &str, children: Vec<Node>) -> Self {
        Self {
            name: name.to_owned(),
            props: Vec::new(),
            children,
            line: false,
        }
    }

    /// Holding a line of text.
    pub(crate) fn line(mut self) -> Self {
        self.line = true;
        self
    }

    /// With `prop`, when there is one.
    pub(crate) fn with(mut self, prop: Option<String>) -> Self {
        self.props.extend(prop);
        self
    }

    /// With the prop `name` as `value`, when there is one.
    pub(crate) fn set(self, name: &str, value: Option<&str>) -> Self {
        self.with(value.map(|value| format!("{name}=\"{value}\"")))
    }

    /// With the prop `name` alone, when `on`.
    pub(crate) fn flag(self, name: &str, on: bool) -> Self {
        self.with(on.then(|| name.to_owned()))
    }
}

impl From<Built> for Node {
    fn from(built: Built) -> Self {
        Self::Element(built)
    }
}

impl Node {
    /// The node as TSX, its first line unindented and the others `depth`
    /// levels in.
    pub(crate) fn print(&self, depth: usize) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Code(code) => format!("{{{code}}}"),
            Self::Several(nodes) => nodes.iter().map(|node| node.print(depth)).collect(),
            Self::Element(built) => {
                let opening: Vec<&str> = std::iter::once(built.name.as_str())
                    .chain(built.props.iter().map(String::as_str))
                    .collect();
                let opening = opening.join(" ");
                if built.children.is_empty() {
                    return format!("<{opening} />");
                }
                let (start, end) = if built.line {
                    (String::new(), String::new())
                } else {
                    (
                        format!("\n{}", "    ".repeat(depth + 1)),
                        format!("\n{}", "    ".repeat(depth)),
                    )
                };
                let children: String = built
                    .children
                    .iter()
                    .map(|child| format!("{start}{}", child.print(depth + 1)))
                    .collect();
                format!("<{opening}>{children}{end}</{}>", built.name)
            }
        }
    }

    /// The node where code expects one value: several stand in a fragment,
    /// and text in quotes.
    pub(crate) fn value(&self, depth: usize) -> String {
        match self {
            Self::Element(_) => self.print(depth),
            Self::Code(code) => format!("({code})"),
            Self::Text(_) | Self::Several(_) => format!("<>{}</>", self.print(depth)),
        }
    }
}
