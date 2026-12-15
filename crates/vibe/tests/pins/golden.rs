//! The golden: one draft, and the page and the component it gives.

use crate::support;

#[test]
fn a_draft_matches_its_golden() -> Result<(), String> {
    let rebuilt = ignibyte_vibe::rebuild(&support::read("golden/Everything.tsx")?, "Everything")
        .map_err(|faults| format!("the draft is refused: {faults:?}"))?;
    support::hold("golden/page.tsx.golden", &rebuilt.page)?;
    let parts: String = rebuilt
        .parts
        .iter()
        .map(|part| {
            let about = part.about.as_deref().unwrap_or("no word of what it is for");
            format!("=== {}: {about}\n{}", part.name, part.text)
        })
        .collect();
    support::hold("golden/parts.tsx.golden", &parts)?;
    let lost: String = rebuilt
        .lost
        .iter()
        .map(|fault| format!("{fault}\n"))
        .collect();
    support::hold("golden/lost.golden", &lost)
}
