//! A run's reviews, damaged where a reader could be led to a decision nobody made. Each
//! is written as whole, chained lines, so that the chain alone does not refuse it.

use rustal_wf::Broken;
use rustal_wf::Chain;
use rustal_wf::How;
use rustal_wf::Inspection;
use rustal_wf::Review;
use rustal_wf::Reviews;
use rustal_wf::Sight;

/// When each line was written.
const AT: &str = "2026-12-31T12:00:00Z";

/// What there is to look at in the attempt `attempt`.
fn sight(attempt: &str) -> Sight<String> {
    Sight {
        run: "rank-notes".to_owned(),
        base: "a".repeat(40),
        attempt: attempt.to_owned(),
        tree: "sha256:tree".to_owned(),
        promise: "sha256:promise".to_owned(),
        pages: "sha256:pages".to_owned(),
    }
}

/// A decision on `request`.
fn decided(request: &str, is_accepted: bool) -> Review {
    let (request, by) = (request.to_owned(), "a reader".to_owned());
    let (how, because) = (How::Scripted, "it was looked at".to_owned());
    if is_accepted {
        Review::Accepted {
            request,
            by,
            how,
            because,
        }
    } else {
        Review::Refused {
            request,
            by,
            how,
            because,
        }
    }
}

/// The name of the request `review` is.
fn name(review: &Review) -> &str {
    match review {
        Review::Asked { request, .. }
        | Review::Accepted { request, .. }
        | Review::Refused { request, .. } => request,
    }
}

/// The text of `reviews`, chained with no law asked.
fn forged(reviews: &[&Review]) -> Result<String, String> {
    let mut chain = Chain::default();
    let mut text = String::new();
    for review in reviews {
        let line = chain.add(AT, (*review).clone());
        text.push_str(&line.map_err(|broken| broken.to_string())?);
        text.push('\n');
    }
    Ok(text)
}

/// The first request, and the second as it is named after it.
fn asked() -> Result<(Review, Review), String> {
    let mut reviews = Reviews::default();
    let first = reviews.asking(sight("1"));
    let added = reviews.add(AT, first.clone());
    added.map_err(|broken| broken.to_string())?;
    Ok((first, reviews.asking(sight("1"))))
}

#[test]
fn a_malformed_review_is_never_a_decision() -> Result<(), String> {
    let (first, second) = asked()?;
    if name(&first) == name(&second) {
        return Err("two requests of one sight must have two names".to_owned());
    }
    let yes = decided(name(&first), /* is_accepted */ true);
    let no = decided(name(&first), /* is_accepted */ false);
    let cases: [(&str, Vec<&Review>, Broken); 6] = [
        (
            "a second decision",
            vec![&first, &no, &yes],
            Broken::Undecidable,
        ),
        (
            "the same decision twice",
            vec![&first, &yes, &yes],
            Broken::Undecidable,
        ),
        (
            "a decision of an earlier request",
            vec![&first, &second, &yes],
            Broken::Undecidable,
        ),
        ("a decision of none", vec![&yes], Broken::Undecidable),
        (
            "a request named as the one before",
            vec![&first, &first],
            Broken::OtherRequest,
        ),
        (
            "a request out of its place",
            vec![&second],
            Broken::OtherRequest,
        ),
    ];
    for (what, reviews, broken) in cases {
        let read = Reviews::read(&forged(&reviews)?);
        if read != Err(broken.clone()) {
            return Err(format!("{what} must be `{broken}`, and was {read:?}"));
        }
    }
    for blank in ["", " ", "\t\n"] {
        let (request, how) = (name(&first).to_owned(), How::Attested);
        let said = || "words".to_owned();
        let unsaid = [
            Review::Accepted {
                request: request.clone(),
                by: blank.to_owned(),
                how,
                because: said(),
            },
            Review::Accepted {
                request: request.clone(),
                by: said(),
                how,
                because: blank.to_owned(),
            },
            Review::Refused {
                request,
                by: blank.to_owned(),
                how,
                because: said(),
            },
        ];
        for review in unsaid {
            let read = Reviews::read(&forged(&[&first, &review])?);
            let mut reviews = Reviews::read(&forged(&[&first])?).map_err(|one| one.to_string())?;
            let added = reviews.add(AT, review.clone());
            if read != Err(Broken::Unsaid) || added != Err(Broken::Unsaid) {
                return Err(format!(
                    "{review:?} must be refused, read and added: {read:?}, {added:?}"
                ));
            }
        }
    }
    let whole = forged(&[&first, &yes])?;
    let cut = whole.lines().nth(1).unwrap_or_default();
    if Reviews::read(&format!("{cut}\n")) != Err(Broken::Undecidable) {
        return Err("a decision whose request was taken out must be refused".to_owned());
    }
    let edited = whole.replace("sha256:pages", "sha256:other");
    if Reviews::read(&edited) != Err(Broken::OtherRequest) {
        return Err("a request with other pages must be refused".to_owned());
    }
    Ok(())
}

#[test]
fn an_acceptance_ends_with_its_attempt() -> Result<(), String> {
    let (first, second) = asked()?;
    let read =
        |reviews: &[&Review]| Reviews::read(&forged(reviews)?).map_err(|broken| broken.to_string());
    let yes = decided(name(&first), /* is_accepted */ true);
    let accepted = read(&[&first, &yes])?;
    let again = read(&[&first, &yes, &second])?;
    let cases = [
        (&Reviews::default(), "1", Inspection::Unasked),
        (&accepted, "1", Inspection::Accepted),
        // The tree, the promise and the pages are as they were.
        (&accepted, "2", Inspection::Stale),
        (&again, "1", Inspection::Waiting),
    ];
    for (reviews, attempt, wanted) in cases {
        let found = reviews.inspection(&sight(attempt));
        if found != wanted {
            return Err(format!(
                "in attempt {attempt} it must be {wanted:?}, and is {found:?}"
            ));
        }
    }
    Ok(())
}
