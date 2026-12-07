//! Support constraint rows of a mesh method.

use super::rows::{Assembly, MeshSettings};
use super::view::MeshView;
use loop_common_core::support_constraint::SupportConstraint;

/// Add the rows of a support constraint to `asm`.
#[allow(unused)]
pub(crate) fn support_rows(
    v: &MeshView,
    cfg: &MeshSettings,
    c: &SupportConstraint,
    asm: &mut Assembly,
) {
}
