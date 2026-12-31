//! The state of a copy: each row, each sequence and each stored file, with what differs
//! from run to run masked as the fixture says.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;

use crate::digest;
use crate::error::Error;
use crate::trial::fixture::Checks;
use crate::trial::fixture::Fixture;
use crate::trial::fixture::Generated;
use crate::trial::fixture::Mask;

/// Each disk of the app, and its folder in the app's own.
const DISKS: [(&str, &str); 3] = [
    ("local", "storage/app/private"),
    ("public", "storage/app/public"),
    ("scenarios", "storage/app/scenarios"),
];

/// What a masked value that is there is written as.
const PRESENT: &str = "<present>";

/// The most letters the end of a file's name has that says its kind, with its dot.
const KIND: usize = 5;

/// How long a bcrypt hash is.
const BCRYPT: usize = 60;

/// Prints each table, each column, each sequence and each row as a line of JSON, all as of
/// one moment.
pub(super) const QUESTIONS: &str = r"
BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY;
SELECT json_build_object('table', table_name, 'column', column_name)
  FROM information_schema.columns WHERE table_schema = 'public'
  ORDER BY table_name, ordinal_position;
SELECT json_build_object('sequence', sequencename, 'last', last_value)
  FROM pg_sequences WHERE schemaname = 'public' ORDER BY sequencename;
SELECT format('SELECT json_build_object(''table'', %L, ''row'', (SELECT '
    'coalesce(json_object_agg(key, value), ''{}'') FROM jsonb_each_text(to_jsonb(t)))) '
    'FROM %I t ORDER BY %s;', tablename, tablename,
    CASE WHEN EXISTS (SELECT FROM information_schema.columns c WHERE c.table_schema = 'public'
        AND c.table_name = tablename AND c.column_name = 'id' AND c.data_type <> 'character varying')
      THEN 't.id' ELSE 't::text' END)
  FROM pg_tables WHERE schemaname = 'public' ORDER BY tablename
\gexec
COMMIT;
";

/// A row, by its columns, each as text or nothing.
pub type Row = BTreeMap<String, Option<String>>;

/// The state of a copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// The fixture it is of.
    pub fixture: String,
    /// The fixture's inputs.
    pub inputs: Digest,
    /// Each table.
    pub tables: BTreeMap<String, Table>,
    /// The last number each sequence gave, or none.
    pub sequences: BTreeMap<String, Option<i64>>,
    /// Each stored file, in the order of its disk and its path.
    pub files: Vec<Stored>,
}

/// A digest, under the name a kept file may give one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Digest {
    /// The digest.
    pub sha256: String,
}

/// The rows of a table, or how many it has when they are masked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Table {
    /// Its rows, in order.
    Rows(Vec<Row>),
    /// How many it has.
    Count(usize),
}

/// A stored file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Stored {
    /// Its disk.
    pub disk: String,
    /// Its path there.
    pub path: String,
    /// Its size, in bytes.
    pub size: usize,
    /// Its digest.
    pub sha256: String,
}

/// A line of what [`QUESTIONS`] print.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Line {
    /// A row.
    Row {
        /// Its table.
        table: String,
        /// The row.
        row: Row,
    },
    /// A column.
    Column {
        /// Its table.
        table: String,
        /// Its name.
        column: String,
    },
    /// A sequence.
    Sequence {
        /// Its name.
        sequence: String,
        /// The last number it gave.
        last: Option<i64>,
    },
}

/// What `QUESTIONS` print, before any mask. It may hold what no file is given.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Raw {
    /// The columns of each table, in order.
    pub columns: BTreeMap<String, Vec<String>>,
    /// The rows of each table that has one, in order.
    pub rows: BTreeMap<String, Vec<Row>>,
    /// The last number each sequence gave, or none.
    pub sequences: BTreeMap<String, Option<i64>>,
}

impl fmt::Debug for Raw {
    /// Tells its tables, and none of their rows.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Raw")
            .field("tables", &self.columns.len())
            .finish_non_exhaustive()
    }
}

impl Raw {
    /// Reads `lines`.
    ///
    /// # Errors
    ///
    /// [`Error::Failed`] when one cannot be read.
    pub fn read(lines: &str) -> Result<Self, Error> {
        let mut raw = Self::default();
        for line in lines.lines() {
            let line: Line = serde_json::from_str(line)
                .map_err(|error| Error::Failed(format!("a row cannot be read: {error}")))?;
            match line {
                Line::Row { table, row } => raw.rows.entry(table).or_default().push(row),
                Line::Column { table, column } => {
                    raw.columns.entry(table).or_default().push(column);
                }
                Line::Sequence { sequence, last } => {
                    raw.sequences.insert(sequence, last);
                }
            }
        }
        Ok(raw)
    }
}

impl Snapshot {
    /// The state `lines` and `files` tell of, masked as `fixture` says. `inputs` is the
    /// digest of the fixture's inputs.
    ///
    /// # Errors
    ///
    /// [`Error::Failed`] when a line cannot be read, or a mask finds no such column.
    pub fn new(
        fixture: &Fixture,
        inputs: &str,
        lines: &str,
        mut files: Vec<Stored>,
    ) -> Result<Self, Error> {
        let Raw {
            columns,
            mut rows,
            sequences,
        } = Raw::read(lines)?;
        place(&mut rows, &columns, &mut files, &fixture.generated)?;
        let mut tables: BTreeMap<String, Table> = columns
            .keys()
            .map(|name| {
                let rows = rows.remove(name).unwrap_or_default();
                (name.clone(), Table::Rows(rows))
            })
            .collect();
        for mask in &fixture.masks {
            let its = columns.get(&mask.table);
            let is_there = |its: &Vec<String>| mask.column == "*" || its.contains(&mask.column);
            let table = tables
                .get_mut(&mask.table)
                .filter(|_| its.is_some_and(is_there));
            let table = table.ok_or_else(|| {
                Error::Failed(format!(
                    "the mask {}.{} finds no such",
                    mask.table, mask.column
                ))
            })?;
            cover(table, mask);
        }
        files.sort();
        Ok(Self {
            fixture: fixture.name.clone(),
            inputs: Digest {
                sha256: inputs.to_owned(),
            },
            tables,
            sequences,
            files,
        })
    }

    /// The one text of it.
    ///
    /// # Errors
    ///
    /// [`Error::Failed`] when it cannot be written as JSON.
    pub fn text(&self) -> Result<String, Error> {
        serde_json::to_string_pretty(self)
            .map(|text| format!("{text}\n"))
            .map_err(|error| Error::Failed(format!("the state cannot be written: {error}")))
    }

    /// Where `other` is not this: each table's row, each sequence and each file, by name.
    #[must_use]
    pub fn differences(&self, other: &Self) -> Vec<String> {
        let mut found = Vec::new();
        if (&self.fixture, &self.inputs) != (&other.fixture, &other.inputs) {
            found.push("fixture".to_owned());
        }
        for (name, one, two) in both(&self.tables, &other.tables) {
            match (one, two) {
                (Some(Table::Rows(one)), Some(Table::Rows(two))) => {
                    found.extend(unlike(one, two).map(|which| format!("table {name}: {which}")));
                }
                (one, two) if one == two => {}
                _ => found.push(format!("table {name}: its count")),
            }
        }
        for (name, one, two) in both(&self.sequences, &other.sequences) {
            if one != two {
                found.push(format!("sequence {name}"));
            }
        }
        // Every file of one name is held, should there be more than one.
        let files = |all: &Self| -> BTreeMap<String, Vec<Stored>> {
            let mut named: BTreeMap<String, Vec<Stored>> = BTreeMap::new();
            for one in &all.files {
                let name = format!("{} {}", one.disk, one.path);
                named.entry(name).or_default().push(one.clone());
            }
            named
        };
        for (name, one, two) in both(&files(self), &files(other)) {
            if one != two {
                found.push(format!("file {name}"));
            }
        }
        found
    }
}

/// Each name of `one` or `two`, with what each has of it.
fn both<'both, T>(
    one: &'both BTreeMap<String, T>,
    two: &'both BTreeMap<String, T>,
) -> Vec<(&'both String, Option<&'both T>, Option<&'both T>)> {
    let mut names: Vec<&String> = one.keys().chain(two.keys()).collect();
    names.sort();
    names.dedup();
    let with = |name| (name, one.get(name), two.get(name));
    names.into_iter().map(with).collect()
}

/// The rows, by id or by place, in which `one` and `two` differ, with the columns that do.
fn unlike<'both>(one: &'both [Row], two: &'both [Row]) -> impl Iterator<Item = String> + 'both {
    let (one, two) = (by_id(one), by_id(two));
    let mut names: Vec<String> = one.keys().chain(two.keys()).cloned().collect();
    names.sort();
    names.dedup();
    names.into_iter().filter_map(move |name| {
        let (one, two) = (one.get(&name), two.get(&name));
        let (Some(one), Some(two)) = (one, two) else {
            return Some(format!("row {name} is in one alone"));
        };
        let columns = one
            .iter()
            .filter(|(column, value)| two.get(*column) != Some(*value));
        let columns: Vec<&str> = columns.map(|(column, _)| column.as_str()).collect();
        (one != two).then(|| format!("row {name}: {}", columns.join(", ")))
    })
}

/// Rows by their id, or by their place when they have none or it is another's too.
fn by_id(rows: &[Row]) -> BTreeMap<String, &Row> {
    let mut named = BTreeMap::new();
    for (place, row) in rows.iter().enumerate() {
        let id = id(row).filter(|id| !named.contains_key(id));
        named.insert(id.unwrap_or_else(|| format!("at {place}")), row);
    }
    named
}

/// Puts `mask` over `table`.
fn cover(table: &mut Table, mask: &Mask) {
    let Table::Rows(rows) = table else {
        return;
    };
    if mask.checks == Checks::Count {
        *table = Table::Count(rows.len());
        return;
    }
    for value in rows.iter_mut().filter_map(|row| row.get_mut(&mask.column)) {
        let Some(text) = value.as_mut().filter(|text| !text.is_empty()) else {
            continue;
        };
        let is_hash = text.starts_with("$2") && text.len() == BCRYPT;
        *text = match mask.checks {
            Checks::Bcrypt if is_hash => "<bcrypt>".to_owned(),
            Checks::Bcrypt => "<not bcrypt>".to_owned(),
            Checks::Present | Checks::Count => PRESENT.to_owned(),
        };
    }
}

/// Gives each stored file its place in the row that names it, there and in `files` alike, for
/// the random name the app gave it. Which columns name one is the fixture's to say, and
/// nothing else is touched. A file under a row's folder that the row does not name has a
/// place of its own.
fn place(
    rows: &mut BTreeMap<String, Vec<Row>>,
    columns: &BTreeMap<String, Vec<String>>,
    files: &mut [Stored],
    generated: &[Generated],
) -> Result<(), Error> {
    let mut places: BTreeMap<String, String> = BTreeMap::new();
    for one in generated {
        let Generated { table, column, .. } = one;
        if !columns.get(table).is_some_and(|its| its.contains(column)) {
            return Err(Error::Failed(format!(
                "the names in {table}.{column} find no such"
            )));
        }
        for row in rows.get_mut(table).into_iter().flatten() {
            let folder = format!("{table}/{}/{column}", id(row).unwrap_or_default());
            if let Some(Some(text)) = row.get_mut(column) {
                places.extend(named(text, &folder, one)?);
            }
        }
    }
    // Files no row names are told apart by all they have but their names.
    files.sort_by_cached_key(|file| {
        let (folder, name) = file.path.rsplit_once('/').unwrap_or_default();
        let (folder, kind) = (folder.to_owned(), kind(name).to_owned());
        (
            file.disk.clone(),
            folder,
            kind,
            file.size,
            file.sha256.clone(),
        )
    });
    let mut unnamed: BTreeMap<(String, String), usize> = BTreeMap::new();
    for file in files {
        if let Some(place) = places.get(&file.path) {
            file.path.clone_from(place);
            continue;
        }
        let Some((folder, name)) = file.path.rsplit_once('/') else {
            continue;
        };
        let parts: Vec<&str> = folder.split('/').collect();
        let is_its = |one: &Generated| matches!(parts.as_slice(), [table, _, column] if *table == one.table && *column == one.column);
        if generated.iter().any(is_its) {
            let key = (file.disk.clone(), folder.to_owned());
            let count = unnamed.entry(key).or_default();
            *count += 1;
            file.path = format!("{folder}/<unnamed {count}>{}", kind(name));
        }
    }
    Ok(())
}

/// Gives each file the list `text` names its place there, and says for the path of each in
/// `folder` which path that makes. The same name twice is the same place twice.
fn named(
    text: &mut String,
    folder: &str,
    one: &Generated,
) -> Result<BTreeMap<String, String>, Error> {
    let unread = || Error::Failed(format!("the files of {folder} cannot be read"));
    let mut list: Vec<serde_json::Map<String, Value>> =
        serde_json::from_str(text).map_err(|_| unread())?;
    let mut places = BTreeMap::new();
    for entry in &mut list {
        let name = entry.get_mut(&one.key).ok_or_else(unread)?;
        let own = name.as_str().ok_or_else(unread)?;
        let path = format!("{folder}/{own}");
        let place = format!("<generated {}>{}", places.len() + 1, kind(own));
        let place = places
            .entry(path)
            .or_insert_with(|| format!("{folder}/{place}"));
        let place = place.rsplit('/').next().unwrap_or_default();
        *name = Value::String(place.to_owned());
    }
    if !list.is_empty() {
        *text = serde_json::to_string(&list).map_err(|_| unread())?;
    }
    Ok(places)
}

/// The end of the file's `name` that says its kind, with its dot, or nothing.
fn kind(name: &str) -> &str {
    let at = name.rfind('.').filter(|at| *at > 0);
    let kind = at.and_then(|at| name.get(at..)).unwrap_or_default();
    let is_word = (2..=KIND).contains(&kind.len())
        && kind.bytes().skip(1).all(|byte| byte.is_ascii_lowercase());
    if is_word { kind } else { "" }
}

/// The id of `row`, if it has one.
fn id(row: &Row) -> Option<String> {
    row.get("id").cloned().flatten()
}

/// Holds the way from the app's `folder` to `disk` to be real folders. There is none when
/// nothing was put there.
fn is_disk(folder: &Path, disk: &str) -> Result<bool, Error> {
    let mut at = folder.to_path_buf();
    for part in Path::new(disk) {
        at.push(part);
        match at.symlink_metadata() {
            Ok(its) if its.is_dir() => {}
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
            _ => return Err(linked()),
        }
    }
    Ok(true)
}

/// The refusal of a disk that leads elsewhere.
fn linked() -> Error {
    Error::Refused("disk: a link is on it, or something that is no file".to_owned())
}

/// Every file on the disks of the app in `folder`.
///
/// # Errors
///
/// When one cannot be read. [`Error::Refused`] when a disk, or anything on it or on the way to
/// it, is a link.
pub fn stored(folder: &Path) -> Result<Vec<Stored>, Error> {
    let mut found = Vec::new();
    for (disk, place) in DISKS {
        // A disk nothing was put on has no folder.
        if !is_disk(folder, place)? {
            continue;
        }
        let top = folder.join(place);
        let mut folders = vec![top.clone()];
        while let Some(at) = folders.pop() {
            for entry in fs::read_dir(&at).map_err(Error::io("read", &at))? {
                let entry = entry.map_err(Error::io("read", &at))?;
                let (path, kind) = (entry.path(), entry.file_type());
                let kind = kind.map_err(Error::io("read", &path))?;
                if kind.is_dir() {
                    folders.push(path);
                    continue;
                }
                if !kind.is_file() {
                    return Err(linked());
                }
                let bytes = fs::read(&path).map_err(Error::io("read", &path))?;
                let inside = path.strip_prefix(&top).unwrap_or(&path);
                found.push(Stored {
                    disk: disk.to_owned(),
                    path: inside.display().to_string(),
                    size: bytes.len(),
                    sha256: digest::of(&bytes),
                });
            }
        }
    }
    Ok(found)
}
