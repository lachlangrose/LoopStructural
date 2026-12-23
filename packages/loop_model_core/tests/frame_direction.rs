//! Tests of the users of the frame directions of spec 035 (plan D6, D10).

use std::sync::Arc;

use loop_common_core::bbox::BoundingBox;
use loop_common_core::grid::StructuredGrid3D;
use loop_model_core::fault::{BlockSettings, Extension, FaultChain, GridField};
use loop_model_core::frame_direction::{FrameDirection, FrameHeading};
use loop_model_core::mesh::field::SupportField;
use loop_model_core::model::build::Reference;
use loop_model_core::model::fold::{FoldAxis, FoldSpec, RotationProfile, deformed_orientation};
use loop_model_core::model::{Feature, ModelSnapshot};

type P = [f64; 3];

/// The number of nodes of the grid in each direction.
const N: usize = 11;

/// The fold axis rotation angle of the test, in degrees.
const ANGLE: f64 = 30.0;

fn dot(a: P, b: P) -> f64 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: P) -> P {
    let n = dot(a, a).sqrt();
    a.map(|x| x / n)
}

/// `v` after a rotation of `ANGLE` degrees about the unit vector `n` (Rodrigues).
fn turn(n: P, v: P) -> P {
    let (s, c) = ANGLE.to_radians().sin_cos();
    let (w, d) = (cross(n, v), dot(n, v));
    std::array::from_fn(|k| c * v[k] + s * w[k] + (1.0 - c) * d * n[k])
}

/// The angle in degrees between the unit vectors `a` and `b`.
fn angle(a: P, b: P) -> f64 {
    let c = cross(a, b);
    dot(c, c).sqrt().atan2(dot(a, b)).to_degrees()
}

/// A feature on the grid [-5, 5]^3 with the node values `g . p`.
fn linear(g: P) -> Option<Arc<Feature>> {
    let values = (0..N * N * N)
        .map(|i| dot(g, [i % N, i / N % N, i / N / N].map(|k| k as f64 - 5.0)))
        .collect::<Vec<f64>>();
    Some(Arc::new(Feature {
        name: "frame".into(),
        field: SupportField::Grid(GridField {
            grid: StructuredGrid3D::new([-5.0; 3], [N; 3], [1.0; 3]),
            frame: None,
            data: values.into(),
        }),
        order: vec![],
        regions: vec![],
    }))
}

/// The fold axis follows `t1`, and not the gradient of coordinate 1.
#[test]
fn fold_axis_uses_t1() {
    // The gradients of the coordinates 0 and 1 of the fold frame.
    const G0: P = [1.0, 0.5, 0.0];
    const G1: P = [0.3, 0.0, 1.0];
    // Coordinate 0 is in the slot 1, so the entry of the directions must use this slot.
    let mut view = ModelSnapshot {
        chain: FaultChain {
            faults: vec![],
            block: BlockSettings {
                side_epsilon: 1e-9,
                extension: Extension::Smooth,
                exact: 0.25,
                limit: 0.5,
                step: 1e-3,
            },
        },
        features: vec![linear(G1), linear(G0)],
        groups: Arc::new(vec![]),
        bounds: BoundingBox {
            origin: [-5.0; 3],
            maximum: [5.0; 3],
        },
        basement: None,
        frame_directions: Default::default(),
    };
    // A profile with `c1 = c2 = 0` gives the same angle everywhere.
    let constant = |c0| RotationProfile::Fourier {
        c0,
        c1: 0.0,
        c2: 0.0,
        w: 4.0,
    };
    let fold = FoldSpec {
        frame: [Reference::Feature(1), Reference::Feature(0)],
        scale: [1.0, 1.0],
        axis: FoldAxis::Rotation(constant(ANGLE.to_radians().tan())),
        limb: constant(0.3),
        invert_norm: false,
    };
    let points = [[0.5, 1.0, -1.0], [2.0, -1.0, 0.5], [-1.5, 2.0, 3.0]];
    let n0 = unit(G0);
    let axis_error = |view: &ModelSnapshot, expected: P| {
        let (_, axis, _) = deformed_orientation(view, &fold, &points, 1);
        axis.iter()
            .map(|&a| {
                let error = angle(a, expected);
                assert!(error.is_finite(), "the axis {a:?} is not finite");
                error
            })
            .fold(0.0, f64::max)
    };

    // No entry: the gradient of coordinate 1, as today.
    let today = turn(n0, unit(G1));
    let error = axis_error(&view, today);
    println!("no frame direction: the axis differs by {error} degrees from the axis of today");
    assert!(error <= 1e-6, "the axis differs by {error} degrees");

    let direction = FrameDirection {
        heading: FrameHeading {
            axis: unit([0.2, 1.0, 0.4]),
            pitch: 1.0,
        },
        min_gradient: 0.1,
    };
    view.frame_directions.insert(1, direction);
    let expected = turn(n0, direction.direction(1, G0));
    let apart = angle(expected, today);
    assert!(apart > 20.0, "t1 is only {apart} degrees from the gradient");
    let error = axis_error(&view, expected);
    println!("frame direction: the axis differs by {error} degrees from the axis of t1");
    assert!(
        error <= 1e-6,
        "the axis differs by {error} degrees from the axis of t1 (the gradient of coordinate 1 \
         gives {apart})"
    );
}
