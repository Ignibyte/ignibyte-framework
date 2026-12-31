//! What is kept of a run's reviews, beside its record: `runs/<name>.review.jsonl`.
//!
//! [`Reviews`] is the one way in. It takes no line that [`inspection`](crate::inspection)
//! would pass over: a request has the name its place and its sight give it, so no two
//! have one, and a decision is of the last request, once, and says who made it and why.

use serde::Deserialize;
use serde::Serialize;

use crate::broken::Broken;
use crate::chain::Chain;
use crate::digest;
use crate::inspected;
use crate::inspected::Inspection;
use crate::inspected::Sight;
use crate::inspected::Step;

/// How it is known who decided. Neither is evidence of a second person.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// Whoever typed it said so.
    Attested,
    /// A program said so. It shows how a review works, and that nobody looked.
    Scripted,
}

/// One line of a run's reviews.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub enum Review {
    /// A review was asked for.
    Asked {
        /// The request's name: a digest of what it is of and of its place.
        request: String,
        /// What it is of.
        sight: Sight<String>,
    },
    /// What was asked of is accepted.
    Accepted {
        /// The request.
        request: String,
        /// Who, as they were named.
        by: String,
        /// How that is known.
        how: How,
        /// What was looked at, and why it holds.
        because: String,
    },
    /// It is not.
    Refused {
        /// The request.
        request: String,
        /// Who, as they were named.
        by: String,
        /// How that is known.
        how: How,
        /// What is to be mended.
        because: String,
    },
}

impl Review {
    /// This as [`inspection`](crate::inspection) reads it.
    fn step(&self) -> Step<&str> {
        match self {
            Self::Asked { request, sight } => Step::Asked {
                request,
                sight: sight.borrowed(),
            },
            Self::Accepted { request, .. } => Step::Decided {
                request,
                is_accepted: true,
            },
            Self::Refused { request, .. } => Step::Decided {
                request,
                is_accepted: false,
            },
        }
    }
}

/// The name of the request that is the `nth` of its run, from 1, and is of `sight`.
#[must_use]
pub fn requested(nth: usize, sight: &Sight<String>) -> String {
    let Sight {
        run,
        base,
        attempt,
        tree,
        promise,
        pages,
    } = sight;
    digest::digest(&format!(
        "{nth}\n{run}\n{base}\n{attempt}\n{tree}\n{promise}\n{pages}\n"
    ))
}

/// The request that is open: asked for, and not decided.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Open {
    /// How many were asked for.
    count: usize,
    /// The last one's name; none when it was decided.
    request: Option<String>,
}

impl Open {
    /// This once `review` is written.
    ///
    /// # Errors
    ///
    /// [`Broken::OtherRequest`], [`Broken::Undecidable`] and [`Broken::Unsaid`].
    fn after(&self, review: &Review) -> Result<Self, Broken> {
        match review {
            Review::Asked { request, sight } => {
                let count = self.count.saturating_add(1);
                if *request != requested(count, sight) {
                    return Err(Broken::OtherRequest);
                }
                Ok(Self {
                    count,
                    request: Some(request.clone()),
                })
            }
            Review::Accepted {
                request,
                by,
                because,
                ..
            }
            | Review::Refused {
                request,
                by,
                because,
                ..
            } => {
                if by.trim().is_empty() || because.trim().is_empty() {
                    return Err(Broken::Unsaid);
                }
                if self.request.as_ref() != Some(request) {
                    return Err(Broken::Undecidable);
                }
                Ok(Self {
                    count: self.count,
                    request: None,
                })
            }
        }
    }
}

/// A run's reviews, read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reviews {
    /// The lines.
    chain: Chain<Review>,
    /// The request that is open.
    open: Open,
}

impl Reviews {
    /// The reviews whose text is `text`.
    ///
    /// # Errors
    ///
    /// [`Broken::OtherRequest`], [`Broken::Undecidable`], [`Broken::Unsaid`], and
    /// [`Broken::Line`] for the first line that is not what was written there.
    pub fn read(text: &str) -> Result<Self, Broken> {
        let mut open = Open::default();
        let chain = Chain::read_by(text, |review| {
            open = open.after(review)?;
            Ok(())
        })?;
        Ok(Self { chain, open })
    }

    /// The request for a review of `sight` that would be next.
    #[must_use]
    pub fn asking(&self, sight: Sight<String>) -> Review {
        Review::Asked {
            request: requested(self.open.count.saturating_add(1), &sight),
            sight,
        }
    }

    /// Adds `review`, which was made at `at`, and answers its line, without a line break.
    ///
    /// # Errors
    ///
    /// What [`Reviews::read`] returns of it; the reviews are then as they were.
    pub fn add(&mut self, at: &str, review: Review) -> Result<String, Broken> {
        let open = self.open.after(&review)?;
        let line = self.chain.add(at, review)?;
        self.open = open;
        Ok(line)
    }

    /// Each line with when it was written, the oldest first.
    #[must_use]
    pub fn events(&self) -> &[(String, Review)] {
        self.chain.events()
    }

    /// The hash of the last line; none when there is none.
    #[must_use]
    pub fn last(&self) -> Option<&str> {
        self.chain.last()
    }

    /// The hash of each line, in their order.
    #[must_use]
    pub fn hashes(&self) -> &[String] {
        self.chain.hashes()
    }

    /// The request that waits for a decision; none when none does.
    #[must_use]
    pub fn open(&self) -> Option<&str> {
        self.open.request.as_deref()
    }

    /// How what there is `now` stands to them.
    #[must_use]
    pub fn inspection(&self, now: &Sight<String>) -> Inspection {
        let steps: Vec<Step<&str>> = self
            .events()
            .iter()
            .map(|(_, review)| review.step())
            .collect();
        inspected::inspection(&steps, &now.borrowed())
    }
}
