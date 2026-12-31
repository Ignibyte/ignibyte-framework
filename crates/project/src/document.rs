//! How both documents are read and written, and what a word in them may be.

use std::fmt;
use std::marker::PhantomData;

use serde::Deserialize;
use serde::Deserializer;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde::de::IntoDeserializer;
use serde::de::MapAccess;
use serde::de::Visitor;
use serde::de::value::MapAccessDeserializer;

use crate::refusal::Refusal;
use crate::refusal::Word;

/// The longest name, version or target.
const LONGEST: usize = 64;

/// A `T` that is written as an object. By itself serde takes a list of its values too, which
/// the contract does not have.
struct Object<T>(T);

impl<'de, T: DeserializeOwned> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Read<T>(PhantomData<T>);

        impl<'de, T: DeserializeOwned> Visitor<'de> for Read<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object with its fields by name")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Object<T>, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        deserializer.deserialize_map(Read(PhantomData))
    }
}

/// Reads a field that is an object.
pub(crate) fn object<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<T, D::Error> {
    Object::deserialize(deserializer).map(|Object(its)| its)
}

/// Reads a field that is a list of objects.
///
/// # Errors
///
/// The deserializer's, for a list of a struct's values in place of an object too.
pub fn objects<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Vec<T>, D::Error> {
    let list: Vec<Object<T>> = Vec::deserialize(deserializer)?;
    Ok(list.into_iter().map(|Object(its)| its).collect())
}

/// Reads a field that is a list of lists of objects.
pub(crate) fn sets<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Vec<Vec<T>>, D::Error> {
    let sets: Vec<Vec<Object<T>>> = Vec::deserialize(deserializer)?;
    let each = sets.into_iter();
    Ok(each
        .map(|set| set.into_iter().map(|Object(its)| its).collect())
        .collect())
}

/// Reads a field that is one of some words. By itself serde takes `{"word": null}` too.
pub(crate) fn word<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<T, D::Error> {
    let text = String::deserialize(deserializer)?;
    T::deserialize(text.into_deserializer())
}

/// The one field that is read before any other.
#[derive(Deserialize)]
struct Head {
    /// The document's kind and version.
    schema: String,
}

/// Reads `bytes`, which `what` names, as a document of `schema`.
///
/// # Errors
///
/// `unknown-schema` when it says it is another, whatever else is wrong with it, and
/// `malformed`.
pub(crate) fn read<T: DeserializeOwned>(
    bytes: &[u8],
    schema: &str,
    what: &str,
) -> Result<T, Refusal> {
    let Object(head): Object<Head> =
        serde_json::from_slice(bytes).map_err(|error| malformed(what, &error))?;
    if head.schema != schema {
        return Err(Refusal::new(
            Word::UnknownSchema,
            format!(
                "{what} is `{}`, and this reader knows `{schema}` alone; use the reader of the \
                 release that wrote it",
                head.schema.escape_debug()
            ),
        ));
    }
    serde_json::from_slice(bytes)
        .map(|Object(its)| its)
        .map_err(|error| malformed(what, &error))
}

/// The refusal of a document that cannot be read, or whose values cannot be.
pub(crate) fn malformed(what: &str, why: &dyn std::fmt::Display) -> Refusal {
    Refusal::new(
        Word::Malformed,
        format!("{what}: {why}; restore it from the project's history, and do not mend it by hand"),
    )
}

/// `value` as a document is written: two spaces, one line end, `most` bytes at the most.
///
/// # Errors
///
/// `malformed`, when it cannot be told in JSON, and `unsafe-path`, when no reader would take it.
pub(crate) fn text<T: Serialize>(value: &T, what: &str, most: u64) -> Result<String, Refusal> {
    let text = serde_json::to_string_pretty(value).map_err(|error| malformed(what, &error))? + "\n";
    fits(&text, what, most)?;
    Ok(text)
}

/// Refuses `text`, which would be `what`, when it has more than the `most` bytes a reader takes.
///
/// # Errors
///
/// `unsafe-path`, as a reader of it would say.
pub(crate) fn fits(text: &str, what: &str, most: u64) -> Result<(), Refusal> {
    if u64::try_from(text.len()).is_ok_and(|bytes| bytes <= most) {
        return Ok(());
    }
    Err(Refusal::new(
        Word::UnsafePath,
        format!(
            "{what} would have {} bytes, and no reader takes more than {most}; nothing was \
             written, so make the release's document shorter",
            text.len()
        ),
    ))
}

/// Whether `text` is a name: letters, digits, `-` and `_`, a letter or a digit first.
pub(crate) fn is_name(text: &str) -> bool {
    text.len() <= LONGEST
        && text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// Whether `text` is a version, as it is printed.
pub(crate) fn is_version(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= LONGEST
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'))
}

/// Whether each of `names` is after the one before it, so that none is there twice.
pub(crate) fn is_ordered<'names>(names: impl IntoIterator<Item = &'names str>) -> bool {
    let mut last: Option<&str> = None;
    for name in names {
        if last.is_some_and(|last| last >= name) {
            return false;
        }
        last = Some(name);
    }
    true
}
