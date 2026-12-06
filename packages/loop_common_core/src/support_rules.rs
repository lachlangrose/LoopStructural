//! Rules for support constraints that all methods share.

use crate::report::DroppedCount;

/// Find the finite values. Return the indices of the finite values and the count of the dropped values.
pub fn finite_locations(values: &[f64]) -> (Vec<usize>, usize) {
    let _ = values;
    todo!()
}

/// Make the report of a constraint kind. Return `None` when nothing is dropped.
pub fn drop_report(name: &str, dropped: usize) -> Option<DroppedCount> {
    let _ = (name, dropped);
    todo!()
}
