//! What an element's Tailwind classes say of it, as far as the library has a
//! word for it. The library has few sizes, gaps and tones, so each is the
//! nearest one.

/// The gray scales, which no reader takes for a color.
const GRAYS: [&str; 5] = ["gray", "slate", "zinc", "neutral", "stone"];

/// The shade from which a color is no longer a light one.
const FULL: u16 = 400;

/// Each screen's prefix, from the narrowest up: the widest one's class is
/// what a wide screen shows.
const SCREENS: [&str; 6] = ["", "sm", "md", "lg", "xl", "2xl"];

/// What daisyUI's own classes draw, in Tailwind's words, the ones a thing begins
/// with first: a draft may be written in either.
const DAISY: [(&str, &str); 45] = [
    ("alert", "rounded border p-4"),
    ("badge", "rounded-full border px-2"),
    ("btn", "border px-4 bg-gray-100"),
    ("card", "rounded-lg border p-6"),
    ("stat", "rounded border p-4"),
    ("stats", "grid grid-cols-4 gap-4"),
    ("alert-error", "bg-red-50"),
    ("alert-info", "bg-blue-50"),
    ("alert-success", "bg-green-50"),
    ("alert-warning", "bg-yellow-50"),
    ("badge-accent", "bg-indigo-100"),
    ("badge-error", "bg-red-100"),
    ("badge-ghost", "bg-gray-100"),
    ("badge-info", "bg-blue-100"),
    ("badge-neutral", "bg-gray-100"),
    ("badge-primary", "bg-indigo-100"),
    ("badge-secondary", "bg-gray-100"),
    ("badge-soft", ""),
    ("badge-success", "bg-green-100"),
    ("badge-warning", "bg-yellow-100"),
    ("btn-accent", "bg-indigo-600"),
    ("btn-block", "w-full"),
    ("btn-circle", "px-2"),
    ("btn-error", "bg-red-600"),
    ("btn-info", "bg-blue-600"),
    ("btn-link", "underline"),
    ("btn-neutral", "bg-black"),
    ("btn-outline", "bg-white"),
    ("btn-primary", "bg-indigo-600"),
    ("btn-secondary", "bg-gray-100"),
    ("btn-sm", "px-3"),
    ("btn-square", "px-2"),
    ("btn-success", "bg-green-600"),
    ("btn-warning", "bg-yellow-600"),
    ("btn-xs", "px-2"),
    ("card-sm", "p-4"),
    ("card-title", "text-lg font-semibold"),
    ("card-xs", "p-4"),
    ("link", "underline"),
    ("stat-desc", "text-sm text-gray-500"),
    ("stat-title", "text-sm text-gray-500"),
    ("stat-value", "text-3xl font-bold"),
    ("text-error", "text-red-600"),
    ("text-success", "text-green-600"),
    ("text-warning", "text-yellow-600"),
];

/// The classes that take the ground and the border of a daisyUI button away.
const BARE: [&str; 2] = ["btn-ghost", "btn-link"];

/// The classes of one element, as a wide screen shows it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Classes {
    /// Each class without its screen, the narrowest screen's first.
    names: Vec<String>,
    /// The same as they are written, without what daisyUI's stand for.
    written: Vec<String>,
    /// The ones a wide screen does not show at rest: of a state or a theme.
    other: Vec<String>,
}

/// What a color says to a reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hue {
    /// That something is wrong.
    Bad,
    /// That something is well.
    Good,
    /// That something is to be watched.
    Warning,
    /// That something is worth knowing.
    Info,
    /// Nothing but whose page it is.
    Brand,
}

/// What an element is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ground {
    /// Nothing of its own, white or the page's.
    Plain,
    /// A light gray.
    Soft,
    /// A light color.
    Tinted(Hue),
    /// A dark or full color.
    Full(Hue),
}

impl Hue {
    /// What the color `name` says, of Tailwind's or of the look's; none when it
    /// is no color a reader takes for one.
    fn of(name: &str) -> Option<Self> {
        Some(match name {
            "red" | "rose" | "error" => Self::Bad,
            "green" | "emerald" | "lime" | "teal" | "success" => Self::Good,
            "amber" | "orange" | "yellow" | "warning" => Self::Warning,
            "blue" | "cyan" | "sky" | "info" => Self::Info,
            "fuchsia" | "indigo" | "pink" | "purple" | "violet" | "primary" | "secondary"
            | "accent" => Self::Brand,
            _ => return None,
        })
    }
}

impl Ground {
    /// The library's badge on it.
    pub(crate) const fn badge(self) -> &'static str {
        match self {
            Self::Plain => "outline",
            Self::Soft => "secondary",
            Self::Tinted(hue) | Self::Full(hue) => match hue {
                Hue::Bad => "destructive",
                Hue::Good => "success",
                Hue::Warning => "warning",
                Hue::Info | Hue::Brand => "default",
            },
        }
    }

    /// The library's alert on it; none for the usual one.
    pub(crate) const fn alert(self) -> Option<&'static str> {
        match self {
            Self::Plain | Self::Soft => None,
            Self::Tinted(hue) | Self::Full(hue) => Some(match hue {
                Hue::Bad => "destructive",
                Hue::Good => "success",
                Hue::Warning => "warning",
                Hue::Info | Hue::Brand => "info",
            }),
        }
    }
}

impl Classes {
    /// The classes `text` lists.
    pub(crate) fn of(text: &str) -> Self {
        let mut ranked: Vec<(usize, &str)> = Vec::new();
        let mut other = Vec::new();
        let is_bare = text.split_whitespace().any(|class| BARE.contains(&class));
        for class in text.split_whitespace() {
            let (prefix, name) = class.rsplit_once(':').unwrap_or(("", class));
            match SCREENS.iter().position(|screen| *screen == prefix) {
                Some(rank) => ranked.push((rank, name)),
                None => other.push(class.to_owned()),
            }
        }
        ranked.sort_by_key(|(rank, _)| *rank);
        let written = ranked.iter().map(|(_, name)| (*name).to_owned()).collect();
        let daisy = DAISY
            .iter()
            .filter(|(name, _)| ranked.iter().any(|(_, held)| held == name))
            .flat_map(|(name, means)| {
                match *name {
                    "btn" if is_bare => "px-4",
                    _ => means,
                }
                .split_whitespace()
            });
        // What is written by hand has the last word.
        let names = daisy
            .chain(ranked.iter().map(|(_, name)| *name))
            .map(str::to_owned)
            .collect();
        Self {
            names,
            written,
            other,
        }
    }

    /// Whether it has the class `name`.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.names.iter().any(|class| class == name)
    }

    /// What follows `prefix` in the last class that starts with it.
    fn after(&self, prefix: &str) -> Option<&str> {
        self.names
            .iter()
            .rev()
            .find_map(|class| class.strip_prefix(prefix))
    }

    /// The last class among `names`.
    fn last<'names>(&self, names: &[&'names str]) -> Option<&'names str> {
        self.names
            .iter()
            .rev()
            .find_map(|class| names.iter().find(|name| *name == class).copied())
    }

    /// The length after the last of `prefixes` there is, in Tailwind's
    /// quarters of a `rem`.
    fn length(&self, prefixes: &[&str]) -> Option<f64> {
        prefixes.iter().find_map(|prefix| {
            let after = self.after(prefix)?;
            if after == "px" {
                return Some(0.25);
            }
            let inner = after
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'));
            match inner {
                Some(size) => size
                    .strip_suffix("px")
                    .and_then(|number| number.parse::<f64>().ok())
                    .map(|pixels| pixels / 4.0),
                None => after.parse().ok(),
            }
        })
    }

    /// The library's size of an icon with these classes. One with none is drawn
    /// 24 pixels wide.
    pub(crate) fn icon(&self) -> &'static str {
        match self.length(&["size-", "w-", "h-"]).unwrap_or(6.0) {
            ..4.5 => "sm",
            4.5..6.5 => "md",
            _ => "lg",
        }
    }

    /// Whether what it holds stands on one line.
    pub(crate) fn is_row(&self) -> bool {
        (self.has("flex") || self.has("inline-flex"))
            && self.last(&["flex-col", "flex-row"]) != Some("flex-col")
    }

    /// How many columns it has, when it is a grid of two or more.
    pub(crate) fn columns(&self) -> Option<i64> {
        if !self.has("grid") {
            return None;
        }
        match self.after("grid-cols-")? {
            "1" => None,
            "2" => Some(2),
            "3" => Some(3),
            _ => Some(4),
        }
    }

    /// How far apart what it holds stands.
    pub(crate) fn gap(&self) -> Option<f64> {
        self.length(&["gap-", "space-y-", "space-x-", "gap-y-", "gap-x-"])
    }

    /// How far it stands from what is over and under it.
    pub(crate) fn margin(&self) -> Option<f64> {
        let sides = ["mt-", "mb-", "my-", "m-"];
        sides
            .iter()
            .filter_map(|side| self.length(&[side]))
            .reduce(f64::max)
    }

    /// Whether it is a box of its own: with a border all round, a shadow, or
    /// a ground with round corners.
    pub(crate) fn is_box(&self) -> bool {
        let bordered = self.has("border") || self.has("border-2") || self.has("ring-1");
        let raised = self
            .names
            .iter()
            .any(|class| class.starts_with("shadow") && class != "shadow-none");
        let round = self.names.iter().any(|class| class.starts_with("rounded"));
        bordered || raised || (round && self.names.iter().any(|class| class.starts_with("bg-")))
    }

    /// Whether a line parts what it holds, or it from its neighbor.
    pub(crate) fn is_divided(&self) -> bool {
        !self.is_box()
            && ["divide-y", "border-b", "border-t"]
                .iter()
                .any(|name| self.has(name))
    }

    /// Whether a link with these classes is drawn as a button.
    pub(crate) fn is_button(&self) -> bool {
        self.is_box() && (self.is_padded() || self.is_wide())
    }

    /// Whether it has room around what it holds, as a button has.
    pub(crate) fn is_padded(&self) -> bool {
        self.length(&["px-", "p-"])
            .is_some_and(|length| length > 0.0)
    }

    /// Whether it is as wide as what it stands in.
    pub(crate) fn is_wide(&self) -> bool {
        self.last(&["w-full", "w-auto", "w-fit"]) == Some("w-full")
    }

    /// Whether it takes the room what it stands beside leaves.
    pub(crate) fn takes_room(&self) -> bool {
        self.is_wide()
            || ["flex-1", "grow", "flex-grow", "flex-auto"]
                .iter()
                .any(|name| self.has(name))
    }

    /// Whether a box has little room around what it holds.
    pub(crate) fn is_compact(&self) -> bool {
        self.length(&["p-", "py-"])
            .is_some_and(|length| length > 0.0 && length <= 4.0)
    }

    /// Whether a button with these classes is a small one.
    pub(crate) fn is_small(&self) -> bool {
        self.has("text-xs") || self.length(&["px-"]).is_some_and(|length| length <= 3.0)
    }

    /// What it is drawn on.
    pub(crate) fn ground(&self) -> Ground {
        let Some(after) = self.after("bg-") else {
            return Ground::Plain;
        };
        // How much of the color is seen through is not its name.
        let after = after.split('/').next().unwrap_or(after);
        let (name, shade) = after.split_once('-').unwrap_or((after, ""));
        let is_light = shade.parse::<u16>().is_ok_and(|shade| shade < FULL);
        match Hue::of(name) {
            Some(hue) if is_light => Ground::Tinted(hue),
            Some(hue) => Ground::Full(hue),
            None if matches!(after, "base-200" | "base-300") => Ground::Soft,
            None if name == "black" => Ground::Full(Hue::Brand),
            None if GRAYS.contains(&name) && is_light => Ground::Soft,
            None if GRAYS.contains(&name) => Ground::Full(Hue::Brand),
            None => Ground::Plain,
        }
    }

    /// Whether it is drawn as what is still on its way.
    pub(crate) fn is_waiting(&self) -> bool {
        self.has("animate-pulse") || self.has("skeleton")
    }

    /// Whether it is a disc of one size, as a person's picture is.
    pub(crate) fn is_disc(&self) -> bool {
        self.has("rounded-full") && self.length(&["size-", "w-"]).is_some()
    }

    /// The library's size of a person's picture with these classes.
    pub(crate) fn disc(&self) -> Option<&'static str> {
        self.length(&["size-", "w-"]).map(|length| match length {
            ..9.0 => "sm",
            9.0..12.5 => "md",
            _ => "lg",
        })
    }

    /// What a line under a number says by its color; none for a quiet one.
    pub(crate) fn said(&self) -> Option<&'static str> {
        match Hue::of(self.color()?.0)? {
            Hue::Bad => Some("destructive"),
            Hue::Good => Some("success"),
            Hue::Warning => Some("warning"),
            Hue::Info | Hue::Brand => None,
        }
    }

    /// What a `progress` says by its color; none for the usual one.
    pub(crate) fn state(&self) -> Option<&'static str> {
        match self.last(&["progress-error", "progress-success", "progress-warning"])? {
            "progress-error" => Some("destructive"),
            "progress-success" => Some("success"),
            _ => Some("warning"),
        }
    }

    /// The library's button with these classes.
    pub(crate) fn button(&self) -> &'static str {
        match self.ground() {
            Ground::Full(Hue::Bad) => "destructive",
            Ground::Full(_) => "default",
            Ground::Soft | Ground::Tinted(_) => "secondary",
            Ground::Plain if self.is_box() => "outline",
            Ground::Plain if self.has("underline") => "link",
            Ground::Plain => "ghost",
        }
    }

    /// The library's size of its text; none for the size it stands in.
    pub(crate) fn size(&self) -> Option<&'static str> {
        let sizes = [
            "text-xs",
            "text-sm",
            "text-base",
            "text-lg",
            "text-xl",
            "text-2xl",
            "text-3xl",
            "text-4xl",
            "text-5xl",
            "text-6xl",
        ];
        match self.last(&sizes)? {
            "text-xs" | "text-sm" => Some("sm"),
            "text-base" => Some("md"),
            "text-lg" | "text-xl" => Some("lg"),
            "text-2xl" | "text-3xl" => Some("xl"),
            _ => Some("2xl"),
        }
    }

    /// The library's size of a heading with these classes.
    pub(crate) fn heading(&self) -> Option<&'static str> {
        match self.size()? {
            "sm" | "md" => Some("sm"),
            "lg" if self.has("text-lg") => Some("md"),
            _ => Some("lg"),
        }
    }

    /// The library's tone of its text; none for the one it stands in.
    pub(crate) fn tone(&self) -> Option<&'static str> {
        if self.after("text-base-content/").is_some() {
            return Some("muted");
        }
        let (name, shade) = self.color()?;
        if Hue::of(name) == Some(Hue::Bad) {
            return Some("destructive");
        }
        let is_muted = GRAYS.contains(&name) && (300..=600).contains(&shade);
        is_muted.then_some("muted")
    }

    /// The color of its text and its shade, when it has one.
    fn color(&self) -> Option<(&str, u16)> {
        self.names.iter().rev().find_map(|class| {
            let color = class.strip_prefix("text-")?;
            let (name, shade) = color.split_once('-').unwrap_or((color, "500"));
            let is_known = GRAYS.contains(&name) || Hue::of(name).is_some();
            is_known.then_some((name, shade.parse().ok()?))
        })
    }

    /// Whether its text is heavy.
    pub(crate) fn is_strong(&self) -> bool {
        self.last(&[
            "font-normal",
            "font-medium",
            "font-semibold",
            "font-bold",
            "font-extrabold",
        ])
        .is_some_and(|weight| weight != "font-normal")
    }

    /// Where its text stands, as the library's `Text` says it.
    pub(crate) fn side(&self) -> Option<&'static str> {
        match self.last(&["text-left", "text-center", "text-right", "text-end"])? {
            "text-center" => Some("center"),
            "text-left" => None,
            _ => Some("end"),
        }
    }

    /// Where what a row holds stands across it, when not in its middle.
    pub(crate) fn align(&self) -> Option<&'static str> {
        match self.after("items-") {
            Some("center") => None,
            Some("end" | "baseline") => Some("end"),
            _ => Some("start"),
        }
    }

    /// Where what a row holds stands along it, when not at its start.
    pub(crate) fn justify(&self) -> Option<&'static str> {
        match self.after("justify-")? {
            "between" => Some("between"),
            "center" => Some("center"),
            "end" => Some("end"),
            _ => None,
        }
    }

    /// The mark before each item of a list.
    pub(crate) fn mark(&self) -> Option<&'static str> {
        match self.after("list-")? {
            "disc" => Some("disc"),
            "decimal" => Some("decimal"),
            _ => None,
        }
    }

    /// The layout's width that is nearest; none when it sets none.
    pub(crate) fn width(&self) -> Option<&'static str> {
        match self.after("max-w-")? {
            "xs" | "sm" | "md" | "lg" | "xl" => Some("narrow"),
            "2xl" | "3xl" | "prose" | "screen-sm" | "screen-md" => Some("normal"),
            "4xl" | "5xl" | "screen-lg" => Some("wide"),
            _ => Some("full"),
        }
    }

    /// The classes a reader would miss that the library has no word for: a
    /// color, a picture behind it, a place off the page's flow.
    pub(crate) fn lost(&self) -> Vec<&str> {
        let colored = |class: &&str| {
            let mut parts = class.split('-');
            let kind = parts.next().unwrap_or_default();
            let name = parts.next().unwrap_or_default();
            [
                "text", "bg", "border", "ring", "divide", "from", "to", "via",
            ]
            .contains(&kind)
                && Hue::of(name).is_some_and(|hue| hue != Hue::Bad)
        };
        let placed = |class: &&str| {
            [
                "absolute",
                "fixed",
                "sticky",
                "hidden",
                "uppercase",
                "italic",
                "line-through",
            ]
            .contains(class)
                || [
                    "bg-gradient",
                    "bg-linear",
                    "bg-[url",
                    "col-span-",
                    "row-span-",
                    "rotate-",
                    "scale-",
                    "float-",
                ]
                .iter()
                .any(|prefix| class.starts_with(prefix))
        };
        self.written
            .iter()
            .chain(&self.other)
            .map(String::as_str)
            .filter(|class| colored(class) || placed(class))
            .collect()
    }
}

/// The library's gap nearest to `length`, in quarters of a `rem`.
pub(crate) fn gap(length: Option<f64>) -> &'static str {
    match length {
        Some(length) if length > 4.5 => "lg",
        Some(length) if length >= 3.0 => "md",
        Some(length) if length > 0.0 => "sm",
        _ => "none",
    }
}
