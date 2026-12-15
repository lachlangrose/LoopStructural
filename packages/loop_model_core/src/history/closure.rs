//! The closure of a fault list: the faults that restore a feature, in restore order.

use std::collections::BTreeMap;

use crate::error::ModelError;
use crate::recipe::Recipe;

/// The faults that restore a feature, in restore order.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) struct FaultClosure {
    /// The faults of the list and all faults of their chains, in restore order.
    /// Each fault is in the list one time.
    pub order: Vec<String>,
    /// The faults of `order` that the list does not name, in the order of `order`.
    pub added: Vec<String>,
}

/// Return the closure of `list` in restore order (spec 020 FR-016, plan OP2).
///
/// `positions` is `History::positions`. A name that is not a fault of `recipe` is
/// not followed. A cycle gives `ModelError::Recipe` with the path `model.features`
/// and the text "cycle of relations among <names>".
#[allow(dead_code)]
pub(crate) fn fault_closure(
    _recipe: &Recipe,
    _positions: &BTreeMap<String, usize>,
    _list: &[String],
) -> Result<FaultClosure, ModelError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fault::{
        BlockSettings, Extension, Fault, FaultChain, GridField, Profile, Profile1, Region, Side,
    };
    use loop_common_core::grid::StructuredGrid3D;
    use std::sync::Arc;

    /// Make a recipe. Each item is a fault (name, displacement, `faults` list) or, when the
    /// displacement is `None`, a foliation with that name.
    fn recipe(items: &[(&str, Option<f64>, &[&str])]) -> Recipe {
        let features: Vec<String> = items
            .iter()
            .map(|(name, displacement, faults)| {
                let list = faults
                    .iter()
                    .map(|f| format!("\"{f}\""))
                    .collect::<Vec<_>>()
                    .join(",");
                match displacement {
                    Some(d) => format!(
                        r#"{{"kind":"fault","name":"{name}","displacement":{d},"faults":[{list}]}}"#
                    ),
                    None => format!(
                        r#"{{"kind":"foliation","name":"{name}","settings":{{}},
                        "data_source":{{"kind":"inline","dataframe":{{
                        "columns":["X","Y","Z","val"],"data":[[0.5,0.5,0.5,1.0]]}}}}}}"#
                    ),
                }
            })
            .collect();
        let text = format!(
            r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":2,"model":{{
            "bounding_box":{{"origin":[0,0,0],"maximum":[1,1,1],"nsteps":[2,2,2]}},
            "features":[{}]}}}}"#,
            features.join(",")
        );
        serde_json::from_str(&text).expect("recipe")
    }

    /// Make a list of names.
    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// Return the closure of `list` as (order, added), with no positions.
    fn closure_of(recipe: &Recipe, list: &[&str]) -> (Vec<String>, Vec<String>) {
        closure_at(recipe, &BTreeMap::new(), list)
    }

    /// Return the closure of `list` as (order, added) for the given positions.
    fn closure_at(
        recipe: &Recipe,
        positions: &BTreeMap<String, usize>,
        list: &[&str],
    ) -> (Vec<String>, Vec<String>) {
        let c = fault_closure(recipe, positions, &names(list)).expect("closure");
        (c.order, c.added)
    }

    /// The chain: C displaces B, and B displaces A.
    fn chain_recipe() -> Recipe {
        recipe(&[
            ("A", Some(50.0), &["B"]),
            ("B", Some(30.0), &["C"]),
            ("C", Some(20.0), &[]),
        ])
    }

    #[test]
    fn the_closure_of_a_chain_follows_each_fault_and_puts_the_displacing_fault_first() {
        let r = chain_recipe();
        assert_eq!(
            closure_of(&r, &["A"]),
            (names(&["C", "B", "A"]), names(&["C", "B"]))
        );
        assert_eq!(closure_of(&r, &["B"]), (names(&["C", "B"]), names(&["C"])));
        assert_eq!(closure_of(&r, &["C"]), (names(&["C"]), Vec::new()));
    }

    #[test]
    fn a_list_with_no_relation_keeps_the_order_of_the_list() {
        let r = recipe(&[("x", Some(1.0), &[]), ("y", Some(1.0), &[])]);
        assert_eq!(
            closure_of(&r, &["x", "y"]),
            (names(&["x", "y"]), Vec::new())
        );
        assert_eq!(
            closure_of(&r, &["y", "x"]),
            (names(&["y", "x"]), Vec::new())
        );
    }

    #[test]
    fn added_faults_with_no_relation_go_by_history_position_with_the_larger_first() {
        let r = recipe(&[
            ("A", Some(1.0), &["P", "Q"]),
            ("P", Some(1.0), &[]),
            ("Q", Some(1.0), &[]),
        ]);
        let positions = BTreeMap::from([("P".to_string(), 5), ("Q".to_string(), 9)]);
        assert_eq!(
            closure_at(&r, &positions, &["A"]),
            (names(&["Q", "P", "A"]), names(&["Q", "P"]))
        );
    }

    #[test]
    fn a_name_that_is_not_a_fault_is_not_followed() {
        let r = recipe(&[("A", Some(1.0), &["s"]), ("s", None, &[])]);
        assert_eq!(closure_of(&r, &["A"]), (names(&["A"]), Vec::new()));
    }

    #[test]
    fn a_fault_with_displacement_0_is_still_followed() {
        let r = recipe(&[
            ("A", Some(5.0), &["B"]),
            ("B", Some(0.0), &["C"]),
            ("C", Some(5.0), &[]),
        ]);
        assert_eq!(
            closure_of(&r, &["A"]),
            (names(&["C", "B", "A"]), names(&["C", "B"]))
        );
    }

    #[test]
    fn a_cycle_of_relations_gives_a_recipe_error() {
        let r = recipe(&[("A", Some(1.0), &["B"]), ("B", Some(1.0), &["A"])]);
        match fault_closure(&r, &BTreeMap::new(), &names(&["A"])) {
            Err(ModelError::Recipe { path, reason }) => {
                assert_eq!(path, "model.features");
                assert!(reason.contains("cycle of relations among"), "{reason}");
                assert!(reason.contains('A') && reason.contains('B'), "{reason}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_chain_of_65_faults_has_65_names_each_one_time() {
        let items: Vec<(String, Vec<String>)> = (0..65)
            .map(|k| {
                let below = if k == 0 {
                    Vec::new()
                } else {
                    vec![format!("f{}", k - 1)]
                };
                (format!("f{k}"), below)
            })
            .collect();
        let refs: Vec<Vec<&str>> = items
            .iter()
            .map(|(_, l)| l.iter().map(String::as_str).collect())
            .collect();
        let rows: Vec<(&str, Option<f64>, &[&str])> = items
            .iter()
            .zip(&refs)
            .map(|((n, _), l)| (n.as_str(), Some(1.0), l.as_slice()))
            .collect();
        let r = recipe(&rows);
        let (order, added) = closure_of(&r, &["f64"]);
        assert_eq!(order.len(), 65);
        let expected: Vec<String> = (0..65).map(|k| format!("f{k}")).collect();
        assert_eq!(order, expected);
        assert_eq!(added.len(), 64);
        let mut sorted = order.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 65);
    }

    /// A planar fault at x = `x`. Its frame has the coordinate 0 along x, the coordinate 1
    /// along y (a unit gradient direction) and the coordinate 2 along z. The hanging wall is
    /// x > `x`. The displacement has the same value everywhere (profile of ones).
    fn planar_fault(
        grid: StructuredGrid3D,
        x: f64,
        displacement: f64,
        cutters: Vec<usize>,
        index: usize,
    ) -> Fault {
        let field = |f: fn([f64; 3], f64) -> f64| {
            let values = (0..grid.n_nodes())
                .map(|n| {
                    let (i, j, k) = grid.node_ijk(n);
                    f([i as f64 * 100.0, j as f64 * 100.0, k as f64 * 100.0], x)
                })
                .collect();
            GridField {
                grid,
                frame: None,
                values,
            }
        };
        Fault {
            frame: [
                field(|p, x| p[0] - x).into(),
                field(|p, _| (p[1] - 500.0) / 500.0).into(),
                field(|p, _| p[2]).into(),
            ],
            cutters,
            regions: [
                Vec::new(),
                vec![Region::Sign {
                    positive: true,
                    fault: index,
                    vector: Some([1.0, 0.0, 0.0]),
                    point: Some([x, 0.0, 0.0]),
                }],
                Vec::new(),
            ],
            profile: Profile {
                scale: 1.0,
                gx: Profile1::Ones,
                gy: Profile1::Ones,
                gz: Profile1::Ones,
            },
            displacement,
            steps: 1,
        }
    }

    #[test]
    fn a_chain_of_3_faults_restores_a_point_of_a_through_c_then_b_then_a() {
        // Chain indices: C is 0, B is 1, A is 2.
        let r = chain_recipe();
        let index = |name: &str| ["C", "B", "A"].iter().position(|n| *n == name).unwrap();
        let as_chain = |list: &[String]| list.iter().map(|n| index(n)).collect::<Vec<_>>();
        let cutters = |name: &str| {
            let c = fault_closure(&r, &BTreeMap::new(), &names(&[name])).expect("closure");
            as_chain(&c.added)
        };
        assert_eq!(cutters("C"), Vec::<usize>::new());
        assert_eq!(cutters("B"), vec![0]);
        assert_eq!(cutters("A"), vec![0, 1]);

        let grid = StructuredGrid3D::new([0.0; 3], [11; 3], [100.0; 3]);
        // The plane x of each fault and its displacement.
        let planes = [(300.0, 20.0), (500.0, 30.0), (700.0, 50.0)];
        let faults = ["C", "B", "A"]
            .iter()
            .enumerate()
            .map(|(k, name)| {
                Arc::new(planar_fault(
                    grid,
                    planes[k].0,
                    planes[k].1,
                    cutters(name),
                    k,
                ))
            })
            .collect();
        let chain = FaultChain {
            faults,
            block: BlockSettings {
                side_epsilon: 1e-6,
                extension: Extension::Mirror,
                exact: 1.0,
                limit: 1.0,
                step: 0.1,
            },
        };

        let order = as_chain(
            &fault_closure(&r, &BTreeMap::new(), &names(&["A"]))
                .expect("closure")
                .order,
        );
        assert_eq!(order, vec![0, 1, 2]);

        let points: Vec<[f64; 3]> = (0..10)
            .map(|k| {
                let k = k as f64;
                [150.0 + 90.0 * k, 100.0 + 20.0 * k, 200.0 + 50.0 * k]
            })
            .collect();
        let sides = [Side::Free; 3];
        let restored = chain.restore_batch(&order, &points, false, &sides, &[false; 3], 1);
        for (p, q) in points.iter().zip(&restored) {
            // Each fault moves the points of its hanging wall (x above its plane) along y.
            let dy: f64 = planes
                .iter()
                .filter(|(x, _)| p[0] > *x)
                .map(|(_, d)| d)
                .sum();
            let expected = [p[0], p[1] + dy, p[2]];
            for i in 0..3 {
                assert!(
                    (q[i] - expected[i]).abs() < 1e-6 * 50.0,
                    "{p:?} -> {q:?}, expected {expected:?}"
                );
            }
        }
    }
}
