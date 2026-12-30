//! What a change is asked before it is built. A spec for a capability
//! answers each question, and an answer nobody gave says that it is assumed:
//! so who may see a thing is never decided without a word.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::Serialize;

use crate::entity;
use crate::product;

/// Each question, by the name its answer has in the spec.
const QUESTIONS: [(&str, &str); 7] = [
    ("see", "Who may see it? Say it of a signed-out visitor too."),
    ("change", "Who may add to it, change it and delete it?"),
    (
        "private",
        "Which of its fields may some of those who see it not see?",
    ),
    (
        "delete",
        "When one is deleted, what becomes of what refers to it?",
    ),
    ("told", "Who is told when it happens, and how?"),
    ("kept", "What is kept of who did it, and when?"),
    ("amount", "How much of it will there be?"),
];

/// Those put to every change. The others are of rows, and a change with none has
/// no answer to them.
const ALWAYS: [&str; 2] = ["see", "change"];

/// The questions put to a change, which `has_rows` or has none.
fn asked(has_rows: bool) -> impl Iterator<Item = (&'static str, &'static str)> {
    QUESTIONS
        .into_iter()
        .filter(move |(name, _)| has_rows || ALWAYS.contains(name))
}

/// Where an answer comes from.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum By {
    /// Whoever asked for the change said it.
    Request,
    /// Whoever wrote the spec chose it.
    Assumed,
}

impl By {
    /// Its name in the spec.
    const fn name(self) -> &'static str {
        match self {
            Self::Request => "request",
            Self::Assumed => "assumed",
        }
    }
}

/// One answer.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    /// One line; empty until someone answers.
    says: String,
    /// Where it comes from.
    by: By,
}

/// An answer, as the record has it.
#[derive(Debug, Serialize)]
pub(crate) struct Told<'of> {
    /// The question's name.
    question: &'static str,
    /// The answer.
    says: &'of str,
    /// Where it comes from.
    by: By,
}

/// A spec's answers, by the name of the question.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(transparent)]
pub(crate) struct Answers(BTreeMap<String, Answer>);

/// The names of the questions, for a refusal.
fn names() -> String {
    QUESTIONS.map(|(name, _)| format!("`{name}`")).join(", ")
}

impl Answers {
    /// The answers `given` and `assumed` on the command line, each
    /// `<question>=<text>`.
    ///
    /// # Errors
    ///
    /// A line for each that is not of that form, or answers a question twice.
    pub(crate) fn parse(given: &[String], assumed: &[String]) -> Result<Self, Vec<String>> {
        let mut answers = BTreeMap::new();
        let mut problems = Vec::new();
        let asked = given.iter().map(|one| (one, By::Request));
        for (one, by) in asked.chain(assumed.iter().map(|one| (one, By::Assumed))) {
            let Some((name, says)) = one.split_once('=') else {
                problems.push(format!(
                    "`{one}` is no answer: `<question>=<text>`, as `see=any signed-in user`; the \
                     questions are {}",
                    names()
                ));
                continue;
            };
            let answer = Answer {
                says: says.trim().to_owned(),
                by,
            };
            if answers.insert(name.to_owned(), answer).is_some() {
                problems.push(format!("the question `{name}` is answered twice"));
            }
        }
        if problems.is_empty() {
            Ok(Self(answers))
        } else {
            Err(problems)
        }
    }

    /// What in them is refused, one line each. A question with no answer yet
    /// is not: the plan waits for it.
    pub(crate) fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (name, answer) in &self.0 {
            if !QUESTIONS.iter().any(|(known, _)| known == name) {
                out.push(format!(
                    "`{name}` is no question a spec is asked; they are {}",
                    names()
                ));
            } else if !answer.says.is_empty() && !product::says(&answer.says) {
                out.push(format!("the answer to `{name}` is one line"));
            }
        }
        out
    }

    /// Each question that has no answer, of those put to a change that `has_rows`
    /// or has none: its name, and what it asks.
    pub(crate) fn missing(&self, has_rows: bool) -> Vec<(&'static str, &'static str)> {
        asked(has_rows)
            .filter(|(name, _)| self.0.get(*name).is_none_or(|one| one.says.is_empty()))
            .collect()
    }

    /// The answers there are, in the questions' order.
    pub(crate) fn told(&self) -> Vec<Told<'_>> {
        QUESTIONS
            .into_iter()
            .filter_map(|(question, _)| {
                let answer = self.0.get(question).filter(|one| !one.says.is_empty())?;
                Some(Told {
                    question,
                    says: &answer.says,
                    by: answer.by,
                })
            })
            .collect()
    }

    /// Whether it says who sees the change, or who changes it.
    pub(crate) fn says_who(&self) -> bool {
        self.told()
            .iter()
            .any(|one| matches!(one.question, "see" | "change"))
    }

    /// The answers nobody gave, a line each.
    pub(crate) fn assumed(&self) -> Vec<String> {
        self.told()
            .iter()
            .filter(|one| one.by == By::Assumed)
            .map(|one| format!("{}: {}", one.question, one.says))
            .collect()
    }

    /// Every question put to a change that `has_rows` or has none, with its
    /// answer, as the spec's file has them. One with no answer has an empty one to
    /// fill, and one that was answered and need not be is kept.
    pub(crate) fn text(&self, has_rows: bool) -> String {
        let mut out = String::new();
        let told = |name: &str| has_rows || ALWAYS.contains(&name) || self.0.contains_key(name);
        for (name, question) in QUESTIONS.into_iter().filter(|(name, _)| told(name)) {
            let (says, by) = self
                .0
                .get(name)
                .map_or(("", By::Assumed), |one| (one.says.as_str(), one.by));
            out.push_str(&format!(
                "\n[answers.{name}]\n# {question}\nsays = {}\nby = \"{}\"\n",
                entity::quote(says),
                by.name()
            ));
        }
        out
    }
}
