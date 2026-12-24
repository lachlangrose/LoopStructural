//! The frame of a region entry: the reference point and the direction of its plane.

use crate::definition::Definition;
use crate::error::ModelError;
use crate::fault::Side;
use crate::mesh::field::{FieldEval, SupportField};
use crate::model::ModelSnapshot;
use crate::recipe::RegionEntry;
use std::collections::HashMap;

/// The point and the unit vector of a region entry. The plane through the point with the
/// vector as normal gives the side where the field of the source has no value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegionFrame {
    /// The reference point.
    pub point: [f64; 3],
    /// The direction vector.
    pub vector: [f64; 3],
}

/// Below this length the gradient has no direction.
const MIN_LENGTH: f64 = 1e-12;

/// Below this ratio of the horizontal length to the full length of the gradient, the
/// horizontal gradient has no direction. A solved flat field has a small horizontal part.
const MIN_RATIO: f64 = 1e-5;

/// Return the frame of the region entry `entry` (the entry number `index`) of `feature`.
///
/// A `point` or a `vector` of the entry is kept, and only the missing one is set. The
/// point is the data point of the source with the smallest absolute field value, with the
/// source restored by its faults, and the first one in row order on a tie. The rows are the
/// prepared data of the source (a fault source: only the rows of coordinate 0). The vector
/// is the gradient of the source field at the restored point, with z set to 0, divided by
/// its length. A source with no usable data row, or a gradient with no direction, gives
/// `ModelError::Instructions`.
pub(crate) fn region_frame(
    def: &Definition,
    model: &ModelSnapshot,
    indices: &HashMap<String, usize>,
    fault_indices: &HashMap<String, usize>,
    feature: &str,
    index: usize,
    entry: &RegionEntry,
) -> Result<RegionFrame, ModelError> {
    if let (Some(point), Some(vector)) = (entry.point, entry.vector) {
        return Ok(RegionFrame { point, vector });
    }
    let fail = |reason: String| ModelError::Instructions {
        feature: feature.to_string(),
        reason: format!("regions[{index}]: {reason}"),
    };
    let Some(source) = entry.feature.as_deref() else {
        return Err(fail("the entry has no feature".to_string()));
    };
    // The field and the faults that restore the points of the source.
    let (field, order): (&SupportField, &[usize]) = if let Some(&i) = fault_indices.get(source) {
        let fault = model
            .chain
            .faults
            .get(i)
            .ok_or_else(|| fail(format!("the fault {source} is not in the chain")))?;
        (&fault.frame[0], &fault.cutters)
    } else {
        let built = indices
            .get(source)
            .and_then(|&i| model.features.get(i))
            .and_then(Option::as_ref)
            .ok_or_else(|| fail(format!("the source {source} has no field")))?;
        (&built.field, &built.order)
    };
    let is_fault = fault_indices.contains_key(source);
    let n = model.chain.faults.len();
    let (free, none) = (vec![Side::Free; n], vec![false; n]);
    let restore = |p: [f64; 3]| model.chain.restore(order, p, false, &free, &none);

    let point = match entry.point {
        Some(point) => point,
        None => {
            let data = def.prepared_data(source)?;
            let column = |name: &str| -> &[f64] {
                data.columns
                    .iter()
                    .find(|(c, _)| *c == name)
                    .map_or(&[][..], |(_, v)| v.as_slice())
            };
            let (x, y, z, coord) = (column("X"), column("Y"), column("Z"), column("coord"));
            let mut best: Option<([f64; 3], f64)> = None;
            for r in 0..data.rows {
                if is_fault && coord.get(r) != Some(&0.0) {
                    continue;
                }
                let (Some(&x), Some(&y), Some(&z)) = (x.get(r), y.get(r), z.get(r)) else {
                    continue;
                };
                let p = [x, y, z];
                let v = field.value(restore(p)).abs();
                if v.is_nan() {
                    continue;
                }
                if best.is_none_or(|(_, b)| v < b) {
                    best = Some((p, v));
                }
            }
            let Some((p, _)) = best else {
                return Err(fail(format!(
                    "the source {source} has no data point with a field value"
                )));
            };
            p
        }
    };
    let vector = match entry.vector {
        Some(vector) => vector,
        None => {
            let g = field.gradient(restore(point));
            let length = (g[0] * g[0] + g[1] * g[1]).sqrt();
            let full = (length * length + g[2] * g[2]).sqrt();
            // A NaN length is not above the limit.
            if length.is_nan() || length < MIN_LENGTH || length < MIN_RATIO * full {
                return Err(fail(format!(
                    "the gradient of the source {source} at the point has the length 0"
                )));
            }
            [g[0] / length, g[1] / length, 0.0]
        }
    };
    Ok(RegionFrame { point, vector })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fault::{BlockSettings, Extension, Fault, FaultChain, GridField, Profile, Profile1};
    use crate::model::Feature as ModelFeature;
    use crate::recipe::RegionKind;
    use loop_common_core::bbox::BoundingBox;
    use loop_common_core::grid::StructuredGrid3D;
    use std::sync::Arc;

    /// A field on a grid from 0 to 10 with the value `f` at each node.
    fn field(f: impl Fn([f64; 3]) -> f64) -> SupportField {
        let grid = StructuredGrid3D::new([0.0; 3], [11; 3], [1.0; 3]);
        let mut values = vec![0.0; grid.n_nodes()];
        for (m, v) in values.iter_mut().enumerate() {
            let (i, j, k) = grid.node_ijk(m);
            *v = f([i as f64, j as f64, k as f64]);
        }
        SupportField::Grid(GridField {
            grid,
            frame: None,
            data: values.into(),
        })
    }

    /// A definition with the data rows `rows` (X, Y, Z, owner, coord).
    fn definition(rows: &[[&str; 5]]) -> Definition {
        let data: Vec<String> = rows
            .iter()
            .map(|r| format!("[{}, {}, {}, {}, {}]", r[0], r[1], r[2], r[3], r[4]))
            .collect();
        let text = format!(
            r#"
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box: {{origin: [0, 0, 0], maximum: [10, 10, 10], nsteps: [2, 2, 2]}}
  history:
    - {{kind: unit, name: u, id: 1, group: {{name: gg, feature: g}}}}
    - {{kind: fault, feature: src, acts_on: [gg]}}
    - {{kind: fault, feature: f, acts_on: [gg]}}
  data_source:
    kind: inline
    dataframe:
      columns: [X, Y, Z, feature_name, coord]
      data: [{}]
  features:
    - {{kind: fault, name: src, displacement: 1}}
    - {{kind: fault, name: f, displacement: 1}}
    - {{kind: foliation, name: s}}
    - {{kind: foliation, name: g}}
"#,
            data.join(", ")
        );
        let source = crate::history::parse_history(&text, false).expect("history");
        Definition::load(source, None).expect("definition")
    }

    /// A snapshot with the fault `src` (coordinate 0 is `x - 5`) and the foliation `s`
    /// (the field is `y - 5`, or `scale` times `y - 5`).
    fn snapshot(scale: f64) -> ModelSnapshot {
        let profile = Profile {
            scale: 1.0,
            gx: Profile1::Ones,
            gy: Profile1::Ones,
            gz: Profile1::Ones,
        };
        let src = Fault {
            frame: [field(|p| p[0] - 5.0), field(|p| p[1]), field(|p| p[2])],
            cutters: Vec::new(),
            regions: Default::default(),
            profile,
            displacement: 1.0,
            steps: 1,
            direction: None,
        };
        let s = ModelFeature {
            name: "s".to_string(),
            field: field(|p| scale * (p[1] - 5.0)),
            order: Vec::new(),
            regions: Vec::new(),
        };
        ModelSnapshot {
            chain: FaultChain {
                faults: vec![Arc::new(src)],
                block: BlockSettings {
                    side_epsilon: 1e-6,
                    extension: Extension::Mirror,
                    exact: 1.0,
                    limit: 1.0,
                    step: 0.1,
                },
            },
            features: vec![None, None, Some(Arc::new(s))],
            groups: Arc::new(Vec::new()),
            bounds: BoundingBox {
                origin: [0.0; 3],
                maximum: [10.0; 3],
            },
            basement: None,
            frame_directions: Default::default(),
        }
    }

    fn maps() -> (HashMap<String, usize>, HashMap<String, usize>) {
        (
            HashMap::from([("s".to_string(), 2)]),
            HashMap::from([("src".to_string(), 0)]),
        )
    }

    fn entry(feature: &str, point: Option<[f64; 3]>, vector: Option<[f64; 3]>) -> RegionEntry {
        RegionEntry {
            feature: Some(feature.to_string()),
            kind: RegionKind::Positive,
            point,
            vector,
        }
    }

    fn frame(def: &Definition, scale: f64, e: &RegionEntry) -> Result<RegionFrame, ModelError> {
        let (indices, faults) = maps();
        region_frame(def, &snapshot(scale), &indices, &faults, "f", 3, e)
    }

    #[test]
    fn the_point_is_the_data_point_with_the_smallest_absolute_value() {
        let def = definition(&[
            ["1", "9", "2", "s", "0"],
            ["4", "6", "3", "s", "0"],
            ["7", "1", "4", "s", "0"],
        ]);
        let got = frame(&def, 1.0, &entry("s", None, None)).expect("a frame");
        assert_eq!(got.point, [4.0, 6.0, 3.0]);
        assert_eq!(got.vector, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_tie_goes_to_the_first_row() {
        let def = definition(&[
            ["1", "9", "2", "s", "0"],
            ["2", "1", "2", "s", "0"],
            ["3", "9", "2", "s", "0"],
        ]);
        let got = frame(&def, 1.0, &entry("s", None, None)).expect("a frame");
        // |y - 5| is 4 in all rows: the first row wins.
        assert_eq!(got.point, [1.0, 9.0, 2.0]);
    }

    #[test]
    fn a_fault_source_reads_only_the_rows_of_coordinate_0() {
        let def = definition(&[
            // The row of coordinate 1 has the smallest value of x - 5, but it does not count.
            ["5", "0", "0", "src", "1"],
            ["8", "0", "0", "src", "0"],
            ["3", "0", "0", "src", "0"],
        ]);
        let got = frame(&def, 1.0, &entry("src", None, None)).expect("a frame");
        assert_eq!(got.point, [3.0, 0.0, 0.0]);
        assert_eq!(got.vector, [1.0, 0.0, 0.0]);
    }

    #[test]
    fn the_vector_has_z_0_and_length_1() {
        let def = definition(&[["4", "6", "3", "s", "0"]]);
        let got = frame(&def, 3.0, &entry("s", None, None)).expect("a frame");
        assert_eq!(got.vector, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_point_of_the_recipe_is_kept() {
        let def = definition(&[["4", "6", "3", "s", "0"]]);
        let e = entry("s", Some([9.0, 9.0, 9.0]), None);
        let got = frame(&def, 1.0, &e).expect("a frame");
        assert_eq!(got.point, [9.0, 9.0, 9.0]);
        assert_eq!(got.vector, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_vector_of_the_recipe_is_kept() {
        let def = definition(&[["4", "6", "3", "s", "0"]]);
        let e = entry("s", None, Some([0.0, 0.0, 1.0]));
        let got = frame(&def, 1.0, &e).expect("a frame");
        assert_eq!(got.point, [4.0, 6.0, 3.0]);
        assert_eq!(got.vector, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_gradient_of_length_0_is_an_error() {
        let def = definition(&[["4", "6", "3", "s", "0"]]);
        match frame(&def, 0.0, &entry("s", None, None)) {
            Err(ModelError::Instructions { feature, reason }) => {
                assert_eq!(feature, "f");
                assert!(reason.contains("regions[3]"), "{reason}");
            }
            other => panic!("wrong result: {other:?}"),
        }
    }

    #[test]
    fn a_source_with_no_data_row_is_an_error() {
        let def = definition(&[["4", "6", "3", "src", "0"]]);
        assert!(matches!(
            frame(&def, 1.0, &entry("s", None, None)),
            Err(ModelError::Instructions { .. })
        ));
    }
}
