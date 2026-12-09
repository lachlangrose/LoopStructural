//! Helper to make a version 3 recipe from a version 2 recipe file.

#[path = "../../examples/convert_recipe/convert.rs"]
pub mod convert;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Counter that makes the name of each temporary folder unique in one process.
static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Convert the version 2 recipe at `v2_path` one time and return the path of the version 3 recipe.
///
/// The result is at `<target tmp>/v3/<hash>/<case>/recipe.<ext>`. `<hash>` is a hash of the
/// source of the converter, so a changed converter does not reuse an old result. `<case>` is the name of the folder
/// of the source and the name of the file, so two sources do not share a result. A second
/// call for the same source reuses the result. The data files of the source stay readable
/// because the converter gets the folder of the source.
pub fn v3_recipe(v2_path: &Path) -> PathBuf {
    let ext = v2_path
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_else(|| "json".to_string());
    let folder = v2_path.parent().unwrap_or(Path::new("."));
    let case = format!(
        "{}-{}",
        folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        v2_path
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    );
    let mut hasher = DefaultHasher::new();
    include_str!("../../examples/convert_recipe/convert.rs").hash(&mut hasher);
    let hash = hasher.finish();
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("v3")
        .join(format!("{hash:016x}"));
    let target = root.join(&case).join(format!("recipe.{ext}"));
    if target.exists() {
        return target;
    }
    let text = std::fs::read_to_string(v2_path).expect("read the version 2 recipe");
    let converted = convert::convert(&text, ext == "json", Some(folder)).expect("convert");
    // Write to a temporary folder, then rename it. A second writer does not see a partial result.
    let temp = root.join(format!(
        "{case}.tmp{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).expect("make the temporary folder");
    convert::write(&converted, &temp.join(format!("recipe.{ext}"))).expect("write");
    let final_dir = root.join(&case);
    if std::fs::rename(&temp, &final_dir).is_err() {
        // Another test made the folder first. Use its result.
        let _ = std::fs::remove_dir_all(&temp);
    }
    target
}
