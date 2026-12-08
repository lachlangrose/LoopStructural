//! Rules for support constraints that all methods share.

use crate::report::DroppedCount;

/// Find the finite values. Return the indices of the finite values and the count of the dropped values.
pub fn finite_locations(values: &[f64]) -> (Vec<usize>, usize) {
    let indices: Vec<usize> = values
        .iter()
        .enumerate()
        .filter(|(_, value)| value.is_finite())
        .map(|(index, _)| index)
        .collect();
    let dropped = values.len() - indices.len();
    (indices, dropped)
}

/// Make the report of a constraint kind. Return `None` when nothing is dropped.
pub fn drop_report(name: &str, dropped: usize) -> Option<DroppedCount> {
    if dropped == 0 {
        None
    } else {
        Some(DroppedCount {
            constraint: name.to_string(),
            count: dropped,
        })
    }
}
