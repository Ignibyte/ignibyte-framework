//! A field of files: `file`, one, and `files`, a set. Its kinds, its largest
//! size and how many a set may hold are the spec's; what the field keeps is a
//! list in one `jsonb` column, each file's name on the disk, its kind and its
//! size.

use crate::entity::spec::{Field, Type};

/// The kinds a file may be, by the name Laravel's `mimes` reads from its
/// bytes, and whether a page shows one as an image. An SVG is none of them:
/// it can carry a script.
const KINDS: [(&str, bool); 5] = [
    ("jpg", true),
    ("png", true),
    ("gif", true),
    ("webp", true),
    ("pdf", false),
];

/// The largest file a spec may let through, in kilobytes: Laravel holds an
/// upload on the server's disk while it is read, and a form of more is no
/// form's.
const LARGEST: u32 = 100 * 1024;

/// The most files a set may hold.
const MOST: u32 = 100;

/// The kilobytes in a megabyte.
const KILOBYTES: u32 = 1024;

/// The kilobytes `largest` says: `500kb` or `8mb`.
pub(crate) fn kilobytes(largest: &str) -> Option<u32> {
    let (number, times) = match largest.strip_suffix("mb") {
        Some(number) => (number, KILOBYTES),
        None => (largest.strip_suffix("kb")?, 1),
    };
    number.parse::<u32>().ok()?.checked_mul(times)
}

/// Whether a field of `ty` holds files.
pub(crate) const fn is_files(ty: Type) -> bool {
    matches!(ty, Type::File | Type::Files)
}

/// What is wrong with a field of files, each to follow ``field `<name>` ``.
pub(crate) fn problems(field: &Field) -> Vec<String> {
    let mut out = Vec::new();
    let ty = field.ty;
    if !is_files(ty) {
        for (given, key) in [
            (field.kinds.is_some(), "kinds"),
            (field.largest.is_some(), "largest"),
            (field.most.is_some(), "most"),
        ] {
            if given {
                out.push(format!(
                    "is a {}, and `{key}` belongs to a file or files",
                    ty.name()
                ));
            }
        }
        return out;
    }
    match field.kinds.as_deref() {
        None | Some([]) => out.push(format!(
            "is a {}, which needs `kinds`: {}",
            ty.name(),
            known()
        )),
        Some(kinds) => {
            for (at, kind) in kinds.iter().enumerate() {
                if !KINDS.iter().any(|(known, _)| known == kind) {
                    out.push(format!(
                        "has the kind `{kind}`, which is not one of {}",
                        known()
                    ));
                }
                if kinds.iter().take(at).any(|other| other == kind) {
                    out.push(format!("has the kind `{kind}` twice"));
                }
            }
        }
    }
    match field.largest.as_deref() {
        None => out.push(format!(
            "is a {}, which needs `largest`, such as `8mb` or `500kb`",
            ty.name()
        )),
        Some(largest) if !matches!(kilobytes(largest), Some(1..=LARGEST)) => {
            out.push(format!(
                "has `largest = \"{largest}\"`, which is not from `1kb` to `{}mb`",
                LARGEST / KILOBYTES
            ));
        }
        Some(_) => {}
    }
    match (ty, field.most) {
        (Type::Files, None) => {
            out.push("is a files, which needs `most`, how many it holds".to_owned());
        }
        (Type::Files, Some(most)) if !(1..=MOST).contains(&most) => {
            out.push(format!(
                "has `most = {most}`, which is not from 1 to {MOST}"
            ));
        }
        (Type::File, Some(_)) => {
            out.push("is a file, which holds one, and `most` belongs to a files".to_owned());
        }
        _ => {}
    }
    out.extend(unkept(field));
    out
}

/// What a field of files cannot also be: it is no form's, so it has no rule;
/// a row begins with none, so it has no default; and its files are for whoever
/// reads the row.
fn unkept(field: &Field) -> Vec<String> {
    let said = [
        (field.optional, "is optional: a row may have none already"),
        (field.default.is_some(), "has a default"),
        (
            field.read.is_some(),
            "has `read`: its files are for whoever reads the row",
        ),
        (
            field.min.is_some() || field.max.is_some(),
            "has `min` or `max`",
        ),
        (
            field.pattern.is_some() || field.check.is_some(),
            "has a `pattern` or a `check`",
        ),
        (field.lower || field.email, "is `lower` or `email`"),
        (field.required_if.is_some(), "has `required_if`"),
        (
            field.set_by.is_some() || field.counter.is_some(),
            "has a setter or a counter",
        ),
        (
            field.currency.is_some() || field.unit.is_some() || field.labels.is_some(),
            "has a currency, a unit or `labels`",
        ),
        (field.example.is_some(), "has an `example`"),
    ];
    said.into_iter()
        .filter(|(given, _)| *given)
        .map(|(_, what)| format!("holds files, and {what}, which no field of files has"))
        .collect()
}

/// The kinds a spec may name, for a refusal.
fn known() -> String {
    let names: Vec<String> = KINDS.iter().map(|(kind, _)| format!("`{kind}`")).collect();
    names.join(", ")
}
