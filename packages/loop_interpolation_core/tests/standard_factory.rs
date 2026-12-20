//! Tests for the standard factory (spec 015, D7).

use std::sync::Arc;

use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::mesh::{Order, TetraSupport};
use loop_interpolation_core::{CoreError, StandardFactory, StructuredGrid3D};

/// The factory as a trait object.
fn factory() -> Arc<dyn MethodFactory> {
    Arc::new(StandardFactory)
}

fn grid() -> StructuredGrid3D {
    // `nsteps` counts nodes.
    StructuredGrid3D::new([0.0; 3], [4; 3], [1.0 / 3.0; 3])
}

fn grid_support() -> SupportSpec {
    SupportSpec::Grid {
        grid: grid(),
        frame: None,
    }
}

fn tetra_support(order: Order) -> SupportSpec {
    SupportSpec::Tetra(Arc::new(
        TetraSupport::from_grid(&grid(), order, None).expect("a mesh"),
    ))
}

#[test]
fn creates_each_method_on_its_support() {
    for (method, support) in [
        ("pli", tetra_support(Order::P1)),
        ("p2", tetra_support(Order::P2)),
        ("fdi", grid_support()),
    ] {
        let made = factory()
            .create(method, &support)
            .unwrap_or_else(|e| panic!("{method}: {e:?}"));
        assert_eq!(made.capabilities().method, method);
    }
}

#[test]
fn rejects_a_wrong_method_or_support() {
    for (case, method, support) in [
        ("pli with a P2 mesh", "pli", tetra_support(Order::P2)),
        ("p2 with a P1 mesh", "p2", tetra_support(Order::P1)),
        ("pli with a grid", "pli", grid_support()),
        ("p2 with a grid", "p2", grid_support()),
        ("fdi with a mesh", "fdi", tetra_support(Order::P1)),
        ("an unknown method", "rbf", grid_support()),
        (
            "an unknown method on a mesh",
            "rbf",
            tetra_support(Order::P1),
        ),
    ] {
        // `Box<dyn Interpolator>` is not `Debug`, so `expect_err` is not possible.
        match factory().create(method, &support).err() {
            Some(CoreError::UnsupportedSetting {
                setting,
                method: named,
            }) => {
                assert_eq!(setting, "method", "{case}");
                assert_eq!(named, method, "{case}");
            }
            other => panic!("{case}: expected UnsupportedSetting, got {other:?}"),
        }
    }
}
