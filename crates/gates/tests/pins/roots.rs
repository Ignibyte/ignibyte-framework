//! What `ignibyte-gates` does with a root that is not there.

use std::process::Command;

#[test]
fn a_root_that_is_not_there_is_never_a_pass() -> Result<(), String> {
    for detector in ["markup", "scaffold", "handbuilt", "data", "views"] {
        let output = Command::new(env!("CARGO_BIN_EXE_ignibyte-gates"))
            .args([detector, "planted/nowhere"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .map_err(|error| format!("cannot run ignibyte-gates: {error}"))?;
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        if output.status.code() != Some(2) || !said.contains("is not a folder") {
            return Err(format!(
                "`{detector}` on a root that is not there exits {:?} and says: {said}",
                output.status.code()
            ));
        }
    }
    Ok(())
}
