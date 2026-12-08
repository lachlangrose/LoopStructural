//! Method factory for all the methods of this crate.

use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;

use crate::{CoreError, fdi_method, mesh_method};

/// Factory that makes the FDI, PLI and P2 methods.
pub struct StandardFactory;

impl MethodFactory for StandardFactory {
    fn create(
        &self,
        method: &str,
        support: &SupportSpec,
    ) -> Result<Box<dyn Interpolator>, CoreError> {
        match method {
            "fdi" => fdi_method::Factory.create(method, support),
            "pli" | "p2" => mesh_method::factory::Factory.create(method, support),
            _ => Err(CoreError::UnsupportedSetting {
                setting: "method".to_string(),
                method: method.to_string(),
            }),
        }
    }
}
