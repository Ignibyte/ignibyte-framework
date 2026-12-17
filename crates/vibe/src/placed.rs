//! A component of a page, as a rule puts it there.

/// A component of a page: what it is given, what it says and what it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Its name.
    pub component: String,
    /// Its props, in order.
    pub props: Vec<(String, Given)>,
    /// What it says.
    pub text: Option<String>,
    /// The components in it.
    pub holds: Vec<Placed>,
}

/// A prop's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Given {
    /// Text.
    Text(String),
    /// A whole number.
    Number(i64),
    /// Yes or no.
    Flag(bool),
    /// Values, in order.
    List(Vec<Given>),
    /// Values, each by its name.
    Named(Vec<(String, Given)>),
}

impl Placed {
    /// The component `name`, with nothing given it.
    pub(crate) fn new(name: &str) -> Self {
        Self {
            component: name.to_owned(),
            props: Vec::new(),
            text: None,
            holds: Vec::new(),
        }
    }

    /// It, saying `text`.
    pub(crate) fn says(mut self, text: &str) -> Self {
        self.text = Some(text.to_owned());
        self
    }

    /// It, holding `holds`.
    pub(crate) fn holding(mut self, holds: Vec<Self>) -> Self {
        self.holds = holds;
        self
    }

    /// It, given `name` when there is a `value`.
    pub(crate) fn set(mut self, name: &str, value: Option<Given>) -> Self {
        self.props
            .extend(value.map(|value| (name.to_owned(), value)));
        self
    }

    /// It, given the word or the text `name` when there is a `value`.
    pub(crate) fn word(self, name: &str, value: Option<&str>) -> Self {
        self.set(name, value.map(|value| Given::Text(value.to_owned())))
    }

    /// It, given the number `name` when there is a `value`.
    pub(crate) fn number(self, name: &str, value: Option<i64>) -> Self {
        self.set(name, value.map(Given::Number))
    }

    /// It, given the flag `name` when it `is_on`.
    pub(crate) fn flag(self, name: &str, is_on: bool) -> Self {
        self.set(name, is_on.then_some(Given::Flag(true)))
    }

    /// Whether it is a labeled control, or holds one alone.
    pub(crate) fn is_field(&self) -> bool {
        match self.component.as_str() {
            "Field" | "Select" | "Textarea" | "MomentInput" => true,
            "Stack" => matches!(self.holds.as_slice(), [one] if one.is_field()),
            _ => false,
        }
    }
}
