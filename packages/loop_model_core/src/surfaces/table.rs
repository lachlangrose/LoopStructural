//! The case table of the marching cubes kernel.

/// The triangles of each of the 256 cases of a cell.
///
/// Each item is one triangle given as 3 cell-edge numbers from 0 to 11.
#[allow(dead_code)]
pub(crate) struct CaseTable {
    #[allow(dead_code)]
    pub(crate) cases: Vec<Vec<[u8; 3]>>,
}

impl CaseTable {
    /// Make the table. A later task builds the cases. The stub has 256 empty cases.
    #[allow(dead_code)]
    pub(crate) fn new() -> Self {
        CaseTable {
            cases: vec![Vec::new(); 256],
        }
    }
}
