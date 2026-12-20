//! The output folder of `loop-model build`: the folder rule of plan OP10.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The sibling path of `out` with `suffix` and the process id added to the name.
fn sibling(out: &Path, suffix: &str) -> PathBuf {
    let mut name = out
        .file_name()
        .map(OsString::from)
        .unwrap_or_else(|| OsString::from("out"));
    name.push(format!(".{suffix}-{}", std::process::id()));
    out.with_file_name(name)
}

/// Check `out` and make a new empty temporary folder next to it. Return its path.
/// An existing `out` that is not an empty folder is an error, unless `force` is set.
pub fn prepare(out: &Path, force: bool) -> Result<PathBuf, String> {
    if out.file_name().is_none() {
        return Err(format!("--out must name a folder, not '{}'", out.display()));
    }
    if !force && out.exists() {
        let empty = out.is_dir()
            && std::fs::read_dir(out)
                .map_err(|e| format!("cannot read {}: {e}", out.display()))?
                .next()
                .is_none();
        if !empty {
            return Err(format!(
                "{} exists and is not empty; use --force to replace it",
                out.display()
            ));
        }
    }
    let tmp = sibling(out, "tmp");
    if tmp.exists() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    std::fs::create_dir_all(&tmp).map_err(|e| format!("cannot make {}: {e}", tmp.display()))?;
    Ok(tmp)
}

/// Move the temporary folder `tmp` to `out`. An old `out` is renamed first and removed at
/// the end. When a step fails, the old `out` comes back.
pub fn commit(tmp: &Path, out: &Path) -> Result<(), String> {
    let old = sibling(out, "old");
    let had_old = out.exists();
    if had_old {
        std::fs::rename(out, &old)
            .map_err(|e| format!("cannot move {} away: {e}", out.display()))?;
    }
    if let Err(e) = std::fs::rename(tmp, out) {
        if had_old {
            let _ = std::fs::rename(&old, out);
        }
        return Err(format!("cannot make {}: {e}", out.display()));
    }
    if had_old {
        // The new set is in place. A failed removal of the old folder is not an error.
        if old.is_dir() {
            let _ = std::fs::remove_dir_all(&old);
        } else {
            let _ = std::fs::remove_file(&old);
        }
    }
    Ok(())
}

/// Remove the temporary folder `tmp`.
pub fn discard(tmp: &Path) {
    let _ = std::fs::remove_dir_all(tmp);
}
