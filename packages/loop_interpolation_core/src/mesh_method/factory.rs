//! Method factory for the mesh methods.

use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_common_core::mesh::Order;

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
        // The order check is here: `new_pli` and `new_p2` give `InvalidInput`
        // for a wrong order, but a factory must give `UnsupportedSetting`.
        match (method, support) {
            ("pli", SupportSpec::Tetra(mesh)) if mesh.order() == Order::P1 => {
                Ok(Box::new(MeshMethod::new_pli(mesh.clone())?))
            }
            ("p2", SupportSpec::Tetra(mesh)) if mesh.order() == Order::P2 => {
                Ok(Box::new(MeshMethod::new_p2(mesh.clone())?))
            }
            _ => Err(CoreError::UnsupportedSetting {
                setting: "method".to_string(),
                method: method.to_string(),
            }),
        }
    }
}
