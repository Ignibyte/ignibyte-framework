//! What an element's Tailwind classes say of it, as far as the library has a
//! word for it. The library has few sizes, gaps and tones, so each is the
//! nearest one.

/// The gray scales, which no reader takes for a color.
const GRAYS: [&str; 5] = ["gray", "slate", "zinc", "neutral", "stone"];

/// The reds, which the library has as `destructive`.
const REDS: [&str; 2] = ["red", "rose"];

/// What a class of a color is of.
const SCALES: [&str; 16] = [
    "amber", "blue", "cyan", "emerald", "fuchsia", "green", "indigo", "lime", "orange", "pink",
    "purple", "sky", "teal", "violet", "yellow", "red",
];

/// Each screen's prefix, from the narrowest up: the widest one's class is
/// what a wide screen shows.
const SCREENS: [&str; 6] = ["", "sm", "md", "lg", "xl", "2xl"];

/// The classes of one element, as a wide screen shows it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Classes {
    /// Each class without its screen, the narrowest screen's first.
    names: Vec<String>,
    /// The ones a wide screen does not show at rest: of a state or a theme.
    other: Vec<String>,
}

/// What an element is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ground {
    /// Nothing of its own, white or the page's.
    Plain,
    /// A light gray.
    Soft,
    /// A light color.
    Tinted,
    /// A dark or full color.
    Full,
    /// Red.
    Red,
}

impl Classes {
    /// The classes `text` lists.
    pub(crate) fn of(text: &str) -> Self {
        let mut ranked: Vec<(usize, &str)> = Vec::new();
        let mut other = Vec::new();
        for class in text.split_whitespace() {
            let (prefix, name) = class.rsplit_once(':').unwrap_or(("", class));
            match SCREENS.iter().position(|screen| *screen == prefix) {
                Some(rank) => ranked.push((rank, name)),
                None => other.push(class.to_owned()),
            }
        }
        ranked.sort_by_key(|(rank, _)| *rank);
        Self {
            names: ranked.iter().map(|(_, name)| (*name).to_owned()).collect(),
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

    /// How large an icon with these classes is drawn, `given` its own length in
    /// quarters of a `rem`: none for the library's usual.
    pub(crate) fn icon(&self, given: Option<f64>) -> Option<&'static str> {
        // An icon of the package's own is 24 pixels wide, which is `lg`.
        let length = self.length(&["size-", "w-", "h-"]).or(given).unwrap_or(6.0);
        match length {
            ..4.5 => None,
            4.5..5.5 => Some("md"),
            5.5..7.0 => Some("lg"),
            _ => Some("xl"),
        }
    }

    /// Whether what it holds stands on one line.
    pub(crate) fn is_row(&self) -> bool {
        (self.has("flex") || self.has("inline-flex"))
            && self.last(&["flex-col", "flex-row"]) != Some("flex-col")
    }

    /// How many columns it has, when it is a grid of two or more.
    pub(crate) fn columns(&self) -> Option<&'static str> {
        if !self.has("grid") {
            return None;
        }
        match self.after("grid-cols-")? {
            "2" => Some("2"),
            "3" => Some("3"),
            "1" => None,
            _ => Some("4"),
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
    pub(crate) fn is_parted(&self) -> bool {
        ["divide-y", "border-b", "border-t"]
            .iter()
            .any(|name| self.has(name))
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
    pub(crate) fn grows(&self) -> bool {
        ["flex-1", "grow", "flex-grow", "flex-auto"]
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
        let (name, shade) = after.split_once('-').unwrap_or((after, ""));
        let light = shade.parse::<u16>().is_ok_and(|shade| shade < 400);
        match name {
            "black" | "primary" => Ground::Full,
            "destructive" => Ground::Red,
            "muted" | "secondary" | "accent" => Ground::Soft,
            _ if REDS.contains(&name) && !light => Ground::Red,
            _ if GRAYS.contains(&name) && light => Ground::Soft,
            _ if SCALES.contains(&name) && light => Ground::Tinted,
            _ if GRAYS.contains(&name) || SCALES.contains(&name) => Ground::Full,
            _ if REDS.contains(&name) => Ground::Tinted,
            _ => Ground::Plain,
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
        if self.has("underline") {
            return Some("link");
        }
        if self.has("text-muted-foreground") {
            return Some("muted");
        }
        if self.has("text-destructive") {
            return Some("destructive");
        }
        let (name, shade) = self.color()?;
        if REDS.contains(&name) {
            return Some("destructive");
        }
        let muted = GRAYS.contains(&name) && (300..=600).contains(&shade);
        muted.then_some("muted")
    }

    /// The color of its text and its shade, when it has one.
    fn color(&self) -> Option<(&str, u16)> {
        self.names.iter().rev().find_map(|class| {
            let (name, shade) = class.strip_prefix("text-")?.split_once('-')?;
            let known = GRAYS.contains(&name) || REDS.contains(&name) || SCALES.contains(&name);
            known.then_some((name, shade.parse().ok()?))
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
                && SCALES.contains(&name)
                && !REDS.contains(&name)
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
                    "rotate-",
                    "scale-",
                    "float-",
                ]
                .iter()
                .any(|prefix| class.starts_with(prefix))
        };
        self.names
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
