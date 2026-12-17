//! The likeness of a page to its draft: a page drawn as the library draws it
//! is alike, and one with each kind of fault planted in it is told so.

use ignibyte_vibe::likeness::Drawing;
use ignibyte_vibe::likeness::Piece;
use ignibyte_vibe::likeness::Place;
use ignibyte_vibe::likeness::Word;
use ignibyte_vibe::likeness::unlike;

/// The place from `left` and `top` that is `width` wide and `height` high.
fn place(left: f64, top: f64, width: f64, height: f64) -> Place {
    Place {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// A draft of a title with a button beside it, over a line and a table.
fn draft() -> Drawing {
    let word = |text: &str, line: u32, at: Place| Word {
        text: text.to_owned(),
        line,
        at,
    };
    let part = |kind: &str, name: &str, at: Place| Piece {
        kind: kind.to_owned(),
        name: name.to_owned(),
        at,
    };
    Drawing {
        failed: None,
        width: 1000.0,
        height: 600.0,
        words: vec![
            word("Late", 0, place(0.0, 0.0, 80.0, 40.0)),
            word("tasks", 0, place(90.0, 0.0, 110.0, 40.0)),
            word("Add", 1, place(920.0, 10.0, 60.0, 20.0)),
            word("Two", 2, place(0.0, 100.0, 40.0, 20.0)),
            word("wait.", 2, place(45.0, 100.0, 50.0, 20.0)),
        ],
        parts: vec![
            part("heading", "Late tasks", place(0.0, 0.0, 200.0, 40.0)),
            part("link", "Add", place(900.0, 0.0, 100.0, 40.0)),
            part("table", "", place(0.0, 200.0, 1000.0, 400.0)),
        ],
        ink: ["##.....#", "........", "#.......", "########", "########"]
            .map(str::to_owned)
            .to_vec(),
    }
}

/// Holds the faults of the draft's own drawing, changed by `planted`, to
/// `wanted`.
fn told(planted: impl FnOnce(&mut Drawing), wanted: &[&str]) -> Result<(), String> {
    let mut page = draft();
    planted(&mut page);
    let found = unlike(&draft(), &page);
    if found == wanted {
        Ok(())
    } else {
        Err(format!("wanted {wanted:#?}, and it is told {found:#?}"))
    }
}

#[test]
fn a_page_of_other_type_and_spaces_is_alike() -> Result<(), String> {
    told(
        |page| {
            // Wider, a smaller title, and all a little lower.
            page.width = 1200.0;
            for word in &mut page.words {
                word.at.top += 15.0;
                word.at.bottom += 15.0;
            }
            for (word, left) in page.words.iter_mut().zip([0.0, 60.0, 1110.0, 0.0, 45.0]) {
                word.at.right = left + (word.at.right - word.at.left) * 0.8;
                word.at.left = left;
            }
            for part in &mut page.parts {
                part.at.right *= 1.2;
            }
        },
        &[],
    )
}

#[test]
fn other_words_are_told() -> Result<(), String> {
    told(
        |page| {
            if let Some(word) = page.words.last_mut() {
                word.text = "waited.".to_owned();
            }
        },
        &["the words part: the draft says `wait.`, and the page `waited.`"],
    )?;
    told(
        |page| {
            page.words.remove(2);
        },
        &["the words part: the draft says `Add`, and the page nothing there"],
    )?;
    told(
        |page| page.words.swap(0, 1),
        &["the words part: the draft says `Late tasks`, and the page `tasks Late`"],
    )
}

#[test]
fn other_parts_are_told() -> Result<(), String> {
    told(
        |page| {
            if let Some(part) = page.parts.get_mut(1) {
                part.kind = "button".to_owned();
            }
        },
        &["the parts differ: the draft has `the link “Add”`, and the page `the button “Add”`"],
    )?;
    told(
        |page| {
            page.parts.pop();
        },
        &["the parts differ: the draft has `a table`, and the page nothing there"],
    )
}

#[test]
fn what_stands_elsewhere_is_told() -> Result<(), String> {
    told(
        |page| {
            for word in page.words.iter_mut().filter(|word| word.line == 2) {
                word.at.left += 500.0;
                word.at.right += 500.0;
                word.at.top += 60.0;
                word.at.bottom += 60.0;
            }
        },
        &["`Two wait.` stands elsewhere than in the draft: 50 % to the right and 10 % lower"],
    )?;
    told(
        |page| {
            if let Some(table) = page.parts.last_mut() {
                table.at.right = 500.0;
            }
        },
        &["a table is 50 % of the content's width, and 100 % in the draft"],
    )
}

#[test]
fn another_picture_is_told() -> Result<(), String> {
    told(
        |page| page.ink = vec![".".repeat(8); 5],
        &["the pictures differ in 100 % of what is drawn, and 10 % is the most"],
    )
}

#[test]
fn a_page_that_is_not_drawn_is_told() -> Result<(), String> {
    told(
        |page| page.failed = Some("no data".to_owned()),
        &["the page cannot be drawn: no data"],
    )
}
