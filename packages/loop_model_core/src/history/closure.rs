//! The closure of a fault list: the faults that restore a feature, in restore order.

use std::collections::BTreeMap;

use crate::error::ModelError;
use crate::recipe::Recipe;

/// The faults that restore a feature, in restore order.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) struct FaultClosure {
    /// The faults of the list and all faults of their chains, in restore order.
    /// Each fault is in the list one time.
    pub order: Vec<String>,
    /// The faults of `order` that the list does not name, in the order of `order`.
    pub added: Vec<String>,
}

/// Return the closure of `list` in restore order (spec 020 FR-016, plan OP2).
///
/// `positions` is `History::positions`. A name that is not a fault of `recipe` is
/// not followed. A cycle gives `ModelError::Recipe` with the path `model.features`
/// and the text "cycle of relations among <names>".
#[allow(dead_code)]
pub(crate) fn fault_closure(
    _recipe: &Recipe,
    _positions: &BTreeMap<String, usize>,
    _list: &[String],
) -> Result<FaultClosure, ModelError> {
    todo!()
}
