//! How a thing of the app is named, where a decision cites it and where the
//! record tells of it: `entity:Locker/deposit`.

use std::fmt;

use crate::product;

/// The kinds of thing that have a spec, each with the recipe that makes one, the
/// folder and the ending of its spec, and the seams beside it. `{}` is the thing's
/// name in snake case, and `{-}` in kebab case.
pub(crate) const KINDS: [Kind; 17] = [
    Kind::new("action", "actions", ".action.toml", &["src/actions/{}.rs"]),
    Kind::new(
        "block",
        "blocks",
        ".block.toml",
        &[
            "src/blocks/{}.rs",
            "resources/views/components/blocks/{-}.html",
        ],
    ),
    Kind::new("calculator", "calculators", ".calculator.toml", &[]),
    Kind::new("check", "parts", ".check.toml", &["src/checks/{}.rs"]),
    Kind::new("command", "parts", ".command.toml", &["src/console/{}.rs"]),
    Kind::new(
        "component",
        "components",
        ".component.toml",
        &["resources/views/components/app/{-}.html"],
    ),
    Kind::new("export", "exports", ".export.toml", &[]),
    Kind::new("feed", "feeds", ".feed.toml", &[]),
    Kind::new("job", "parts", ".job.toml", &["src/jobs/{}.rs"]),
    Kind::new(
        "layout",
        "layouts",
        ".layout.toml",
        &["resources/views/layouts/{-}.html"],
    ),
    Kind::new(
        "middleware",
        "parts",
        ".middleware.toml",
        &["src/http/middleware/{}.rs"],
    ),
    Kind::new(
        "notification",
        "parts",
        ".notification.toml",
        &["src/notifications/{}.rs", "resources/views/mail/{-}.html"],
    ),
    Kind::new(PAGE, "pages", ".page.toml", &["src/http/handlers/{}.rs"]),
    Kind::new("guide", "guides", ".guide.toml", &["docs/guides/{}.md"]),
    Kind::new("role", "roles", ".role.toml", &[]),
    Kind::new("seed", "seeds", ".seed.toml", &[]),
    Kind::new("service", "parts", ".service.toml", &["src/services/{}.rs"]),
];

/// The kind of a page, which is named by its path and not by its spec.
pub(crate) const PAGE: &str = "page";

/// What asks for the names there are.
const INVENTORY: &str = "inventory";

/// A kind of thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kind {
    /// Its name, and the recipe's.
    pub(crate) name: &'static str,
    /// The folder of its specs.
    pub(crate) folder: &'static str,
    /// What a spec's file name ends in.
    pub(crate) suffix: &'static str,
    /// The files its command leaves to the app.
    pub(crate) seams: &'static [&'static str],
}

impl Kind {
    /// The kind `name`.
    const fn new(
        name: &'static str,
        folder: &'static str,
        suffix: &'static str,
        seams: &'static [&'static str],
    ) -> Self {
        Self {
            name,
            folder,
            suffix,
            seams,
        }
    }

    /// The kind called `name`.
    pub(crate) fn of(name: &str) -> Option<&'static Self> {
        KINDS.iter().find(|kind| kind.name == name)
    }
}

/// The name of a thing.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Address {
    /// The names there are.
    Inventory,
    /// An entity's head: whose its rows are, and who may do what with them.
    Entity(String),
    /// One field of an entity.
    Field(String, String),
    /// One guard of an entity, by its place, from 1.
    Guard(String, usize),
    /// What a capability is for and what it uses.
    Capability(String),
    /// One scenario of a capability.
    Scenario(String, String),
    /// A rule.
    Rule(String),
    /// A marked section of a page of `docs/`.
    Section(String, String),
    /// A page of `docs/`, which stands for each of its marked sections.
    Page(String),
    /// A recipe, by its command less `ignibyte`.
    Recipe(String),
    /// Another thing with a spec, by its kind and its name.
    Thing(&'static str, String),
}

impl Address {
    /// The address `text` is.
    ///
    /// # Errors
    ///
    /// Why it is none.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let none = || {
            let kinds: Vec<&str> = KINDS.iter().map(|kind| kind.name).collect();
            format!(
                "`{text}` is no address: `entity:Locker`, `entity:Locker/deposit`, \
                 `entity:Locker/guard:1`, `capability:let-locker`, \
                 `capability:let-locker/taken`, `rule:one-number`, \
                 `docs/lockers.md \"A heading\"`, `recipe:make:action`, or one of these kinds and \
                 a name: {}",
                kinds.join(", ")
            )
        };
        if text == INVENTORY {
            return Ok(Self::Inventory);
        }
        if text.starts_with("docs/") {
            return Ok(match text.split_once(" \"") {
                Some((page, title)) => Self::Section(
                    page.to_owned(),
                    title.strip_suffix('"').ok_or_else(none)?.to_owned(),
                ),
                None => Self::Page(text.to_owned()),
            });
        }
        let (kind, name) = text.split_once(':').ok_or_else(none)?;
        if !product::says(name) || name.trim() != name {
            return Err(none());
        }
        let owned = |(left, right): (&str, &str)| (left.to_owned(), right.to_owned());
        Ok(match (kind, name.split_once('/').map(owned)) {
            ("entity", None) => Self::Entity(name.to_owned()),
            ("entity", Some((entity, part))) => match part.strip_prefix("guard:") {
                Some(nth) => Self::Guard(
                    entity,
                    nth.parse().ok().filter(|nth| *nth > 0).ok_or_else(none)?,
                ),
                None => Self::Field(entity, part),
            },
            ("capability", None) => Self::Capability(name.to_owned()),
            ("capability" | "scenario", Some((capability, id))) => Self::Scenario(capability, id),
            ("rule", None) => Self::Rule(name.to_owned()),
            ("recipe", None) => Self::Recipe(name.to_owned()),
            _ => Self::Thing(Kind::of(kind).ok_or_else(none)?.name, name.to_owned()),
        })
    }

    /// The addresses a command line's `words` are. After a page of `docs/` stands the
    /// heading of one of its sections, unless what follows is an address.
    ///
    /// # Errors
    ///
    /// Why one of them is none.
    pub(crate) fn read(words: &[String]) -> Result<Vec<Self>, String> {
        let mut out = Vec::new();
        let mut words = words.iter().peekable();
        while let Some(word) = words.next() {
            let address = match Self::parse(word)? {
                Self::Page(page) => match words.next_if(|next| Self::parse(next).is_err()) {
                    Some(title) => Self::Section(page, title.trim_matches('"').to_owned()),
                    None => Self::Page(page),
                },
                other => other,
            };
            if !out.contains(&address) {
                out.push(address);
            }
        }
        Ok(out)
    }

    /// The address as a word of a shell's command line.
    pub(crate) fn word(&self) -> String {
        match self {
            Self::Section(page, title) => {
                format!("{page} '{}'", title.replace('\'', "'\\''"))
            }
            other => other.to_string(),
        }
    }

    /// Whether it is in `product/`, which a run writes while it plans.
    pub(crate) const fn is_model(&self) -> bool {
        matches!(
            self,
            Self::Capability(_) | Self::Scenario(..) | Self::Rule(_)
        )
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Inventory => f.write_str(INVENTORY),
            Self::Entity(name) => write!(f, "entity:{name}"),
            Self::Field(entity, field) => write!(f, "entity:{entity}/{field}"),
            Self::Guard(entity, nth) => write!(f, "entity:{entity}/guard:{nth}"),
            Self::Capability(name) => write!(f, "capability:{name}"),
            Self::Scenario(capability, id) => write!(f, "capability:{capability}/{id}"),
            Self::Rule(name) => write!(f, "rule:{name}"),
            Self::Section(page, title) => write!(f, "{page} \"{title}\""),
            Self::Page(page) => f.write_str(page),
            Self::Recipe(command) => write!(f, "recipe:{command}"),
            Self::Thing(kind, name) => write!(f, "{kind}:{name}"),
        }
    }
}
