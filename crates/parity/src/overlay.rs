//! Local files, to be put over a commit's.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::error::Error;

/// The bit of a mode that lets a file be run by its owner.
const RUN: u32 = 0o100;

/// The mode Git gives a file.
const FILE: &str = "100644";

/// The mode Git gives a file that can be run.
const PROGRAM: &str = "100755";

/// A local file.
#[derive(Debug)]
pub(crate) struct Local {
    /// Its mode, as Git would keep it.
    pub(crate) mode: &'static str,
    /// Its bytes.
    pub(crate) bytes: Vec<u8>,
}

/// Every file under `folder`, by its path there. Anything but a file or a folder is
/// refused: a link would bring in what the overlay does not hold.
pub(crate) fn read(folder: &Path) -> Result<BTreeMap<String, Local>, Error> {
    let mut found = BTreeMap::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        let entries = fs::read_dir(&next).map_err(Error::io("read", &next))?;
        for entry in entries {
            let path = entry.map_err(Error::io("read", &next))?.path();
            let about = fs::symlink_metadata(&path).map_err(Error::io("read", &path))?;
            if about.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.strip_prefix(folder).ok().and_then(Path::to_str);
            let (true, Some(name)) = (about.is_file(), name) else {
                return Err(Error::Revision(format!(
                    "{} is no file an overlay can hold",
                    path.display()
                )));
            };
            let mode = if about.permissions().mode() & RUN == 0 {
                FILE
            } else {
                PROGRAM
            };
            let bytes = fs::read(&path).map_err(Error::io("read", &path))?;
            found.insert(name.to_owned(), Local { mode, bytes });
        }
    }
    if found.is_empty() {
        return Err(Error::Revision(format!(
            "{} holds no file to put over a commit",
            folder.display()
        )));
    }
    Ok(found)
}
