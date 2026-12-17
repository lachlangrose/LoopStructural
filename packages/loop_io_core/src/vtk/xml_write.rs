//! Writer for the VTK XML file formats (`.vtp` and `.vti`).

use std::fmt;

use crate::object::{BlockModel, ModelObject, Surface};

/// What a write left out.
///
/// One warning is made for each write that left something out.
///
/// Attributes
/// ----------
/// object : String
///     The name of the object.
/// left_out : Vec<String>
///     The names of the parts that the file does not hold.
#[derive(Clone, Debug, PartialEq)]
pub struct WriteWarning {
    pub object: String,
    pub left_out: Vec<String>,
}

impl fmt::Display for WriteWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: the VTK XML file does not hold {}; they are left out",
            self.object,
            self.left_out.join(", ")
        )
    }
}

/// The error of a write.
///
/// Attributes
/// ----------
/// 0 : String
///     The text of the error.
#[derive(Debug)]
pub struct WriteError(pub String);

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WriteError {}

impl From<std::io::Error> for WriteError {
    fn from(error: std::io::Error) -> Self {
        WriteError(error.to_string())
    }
}

/// Write a surface as an ASCII `.vtp` file (PolyData).
///
/// Parameters
/// ----------
/// surface : &Surface
///     The surface to write.
/// out : &mut dyn Write
///     The destination of the bytes.
///
/// Returns
/// -------
/// Result<Option<WriteWarning>, WriteError>
///     A warning if the file leaves something out.
pub fn write_vtp(
    surface: &Surface,
    out: &mut dyn std::io::Write,
) -> Result<Option<WriteWarning>, WriteError> {
    let _ = (surface, out);
    Err(WriteError("not built".into()))
}

/// Write a block model as an ASCII `.vti` file (ImageData).
///
/// Parameters
/// ----------
/// block : &BlockModel
///     The block model to write.
/// out : &mut dyn Write
///     The destination of the bytes.
///
/// Returns
/// -------
/// Result<Option<WriteWarning>, WriteError>
///     A warning if the file leaves something out.
pub fn write_vti(
    block: &BlockModel,
    out: &mut dyn std::io::Write,
) -> Result<Option<WriteWarning>, WriteError> {
    let _ = (block, out);
    Err(WriteError("not built".into()))
}

/// Write the object to `path`.
///
/// The suffix is `.vtp` or `.vti`. The suffix is added if the path has another one.
///
/// Parameters
/// ----------
/// object : &ModelObject
///     The object to write.
/// path : &Path
///     The path of the file.
///
/// Returns
/// -------
/// Result<(PathBuf, Option<WriteWarning>), WriteError>
///     The path that was written and a warning if the file leaves something out.
pub fn write_object(
    object: &ModelObject,
    path: &std::path::Path,
) -> Result<(std::path::PathBuf, Option<WriteWarning>), WriteError> {
    let _ = (object, path);
    Err(WriteError("not built".into()))
}
