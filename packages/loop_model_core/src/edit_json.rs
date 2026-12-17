//! Read an edit from a kind name and a JSON value.

use crate::data::RawTable;
use crate::edit::Edit;

/// Make an edit from its kind and its JSON arguments.
///
/// Parameters
/// ----------
/// kind : &str
///     The name of the edit kind.
/// args : &serde_json::Value
///     The arguments of the edit.
/// rows : Option<RawTable>
///     The rows of a table edit, if the edit has them.
///
/// Returns
/// -------
/// Result<Edit, String>
///     The edit, or the reason that it cannot be made.
pub fn edit_from_json(
    kind: &str,
    args: &serde_json::Value,
    rows: Option<RawTable>,
) -> Result<Edit, String> {
    let _ = (kind, args, rows);
    Err("not built".into())
}
