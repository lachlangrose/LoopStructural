//! The displacement profile of a fault entry.

use crate::error::ModelError;
use crate::fault::Profile;
use crate::recipe::FaultEntry;

/// The profile of a fault entry. No `profile` block gives `BaseFault`.
///
/// This stub always gives `Instructions`.
#[allow(dead_code)]
pub(crate) fn profile_of(entry: &FaultEntry) -> Result<Profile, ModelError> {
    Err(ModelError::Instructions {
        feature: entry.name.clone(),
        reason: "the fault profile is not built yet".to_string(),
    })
}
