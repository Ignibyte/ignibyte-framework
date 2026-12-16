//! The goldens: the page each draft gives, the components lifted out of it,
//! and what it does not keep. `Everything` has one of each part a rule takes;
//! the others are pages as people build them.

use ignibyte_vibe::Placed;

use crate::support;

/// Adds `block` to `out`, `depth` levels in: its name, its props and its text,
/// then what it holds.
fn shown(block: &Placed, depth: usize, out: &mut String) {
    out.push_str(&format!("{}{}", "  ".repeat(depth), block.component));
    for (name, given) in &block.props {
        out.push_str(&format!(" {name}={given:?}"));
    }
    if let Some(text) = &block.text {
        out.push_str(&format!(": {text}"));
    }
    out.push('\n');
    for one in &block.holds {
        shown(one, depth + 1, out);
    }
}

/// Holds what the draft `golden/<name>.tsx` gives to the files beside it.
fn held(name: &str) -> Result<(), String> {
    let rebuilt = ignibyte_vibe::rebuild(&support::read(&format!("golden/{name}.tsx"))?, name)
        .map_err(|faults| format!("the draft {name} is refused: {faults:?}"))?;
    let mut page = format!(
        "title: {}\nabout: {:?}\ncentered: {}\nwidth: {:?}\n",
        rebuilt.title, rebuilt.about, rebuilt.centered, rebuilt.width
    );
    for (region, blocks) in [("actions", &rebuilt.actions), ("main", &rebuilt.main)] {
        page.push_str(&format!("{region}:\n"));
        for block in blocks {
            shown(block, 1, &mut page);
        }
    }
    support::hold(&format!("golden/{name}.page.golden"), &page)?;
    let parts: String = rebuilt
        .parts
        .iter()
        .map(|part| {
            let about = part.about.as_deref().unwrap_or("no word of what it is for");
            format!("=== {}: {about}\n{}", part.name, part.text)
        })
        .collect();
    support::hold(&format!("golden/{name}.parts.golden"), &parts)?;
    let lost: String = rebuilt
        .lost
        .iter()
        .map(|fault| format!("{fault}\n"))
        .collect();
    support::hold(&format!("golden/{name}.lost.golden"), &lost)
}

#[test]
fn a_draft_with_every_part_matches_its_golden() -> Result<(), String> {
    held("Everything")
}

#[test]
fn drafts_as_people_build_them_match_their_goldens() -> Result<(), String> {
    for name in ["Pricing", "Activity"] {
        held(name)?;
    }
    Ok(())
}
