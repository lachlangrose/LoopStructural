//! Method factory for the mesh methods.

use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_common_core::mesh::{MeshOverrides, Order};

use super::MeshMethod;
use crate::CoreError;

/// Factory that makes the PLI and P2 methods.
pub struct Factory;

impl MethodFactory for Factory {
    fn create(
        &self,
        method: &str,
        support: &SupportSpec,
    ) -> Result<Box<dyn Interpolator>, CoreError> {
        let unsupported = || CoreError::UnsupportedSetting {
            setting: "method".to_string(),
            method: method.to_string(),
        };
        let (mesh, overrides) = match support {
            SupportSpec::Tetra(mesh) => (mesh, MeshOverrides::default()),
            SupportSpec::TetraWith { mesh, overrides } => (mesh, overrides.clone()),
            SupportSpec::Grid { .. } => return Err(unsupported()),
        };
        // The order check is here: `new_pli` and `new_p2` give `InvalidInput`
        // for a wrong order, but a factory must give `UnsupportedSetting`.
        let made = match (method, mesh.order()) {
            ("pli", Order::P1) => MeshMethod::new_pli(mesh.clone())?,
            ("p2", Order::P2) => MeshMethod::new_p2(mesh.clone())?,
            _ => return Err(unsupported()),
        };
        Ok(Box::new(made.with_overrides(overrides)?))
    }
}
