//! The catalog: every recipe folder is listed, its templates exist and
//! their headers agree with their kinds, and its golden is committed.

use crate::golden;

#[test]
fn the_recipes_are_sound() -> Result<(), String> {
    let problems = ignibyte_recipes::problems();
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

#[test]
fn the_entity_recipe_has_its_golden() -> Result<(), String> {
    let spec = golden::golden().join("entities/note.entity.toml");
    if spec.is_file() {
        Ok(())
    } else {
        Err(format!(
            "{} is missing; `just goldens` writes the golden",
            spec.display()
        ))
    }
}
