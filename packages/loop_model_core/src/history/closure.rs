//! The closure of a fault list: the faults that restore a feature, in restore order.

use std::collections::BTreeMap;

use crate::error::ModelError;
use crate::recipe::{FaultEntry, Feature, Recipe};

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
    recipe: &Recipe,
    positions: &BTreeMap<String, usize>,
    list: &[String],
) -> Result<FaultClosure, ModelError> {
    let declared = recipe.model.features.as_deref().unwrap_or(&[]);
    let entries: BTreeMap<&str, &FaultEntry> = declared
        .iter()
        .filter_map(|f| match f {
            Feature::Fault(e) => Some((e.name.as_str(), &**e)),
            _ => None,
        })
        .collect();
    // Step 1 and 2: the names of the list, then the faults of their chains.
    let mut names: Vec<&str> = Vec::new();
    for name in list {
        if !names.contains(&name.as_str()) {
            names.push(name);
        }
    }
    let mut next = 0;
    while next < names.len() {
        let name = names[next];
        next += 1;
        if let Some(entry) = entries.get(name) {
            for f in entry.faults.iter().flatten() {
                if entries.contains_key(f.as_str()) && !names.contains(&f.as_str()) {
                    names.push(f);
                }
            }
        }
    }
    // Step 3: the key of each name.
    let key = |name: &str| -> (u8, usize, &str) {
        if let Some(k) = list.iter().position(|n| n == name) {
            (0, k, "")
        } else if let Some(p) = positions.get(name) {
            (1, usize::MAX - p, "")
        } else {
            (1, usize::MAX, "")
        }
    };
    let mut keyed: Vec<(&str, (u8, usize, &str))> = names
        .iter()
        .map(|&n| {
            let (a, b, _) = key(n);
            (n, (a, b, n))
        })
        .collect();
    keyed.sort_by(|x, y| x.1.cmp(&y.1));
    // Step 4: `a` is restored before `b`.
    let before = |a: &str, b: &str| {
        let displaces = entries
            .get(b)
            .is_some_and(|e| e.faults.iter().flatten().any(|f| f == a));
        let joins = entries.get(a).is_some_and(|e| {
            e.abuts.iter().flatten().any(|x| x.fault == b)
                || e.splays.iter().flatten().any(|s| s == b)
        });
        displaces || joins
    };
    // Step 5: a stable topological sort.
    let mut left: Vec<&str> = keyed.iter().map(|k| k.0).collect();
    let mut order: Vec<String> = Vec::new();
    while !left.is_empty() {
        let pick =
            (0..left.len()).find(|&i| !left.iter().any(|&o| o != left[i] && before(o, left[i])));
        match pick {
            Some(i) => order.push(left.remove(i).to_string()),
            None => {
                return Err(ModelError::Recipe {
                    path: "model.features".into(),
                    reason: format!("cycle of relations among {}", left.join(", ")),
                });
            }
        }
    }
    // Step 6: the faults that the list does not name.
    let added = order
        .iter()
        .filter(|n| !list.contains(n))
        .cloned()
        .collect();
    Ok(FaultClosure { order, added })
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
    /// along the unit vector `slip` and the coordinate 2 along z. The hanging wall is
    /// x > `x`. The displacement has the same value everywhere (profile of ones), and
    /// the move of a point is `displacement` along `slip`.
    fn planar_fault(
        grid: StructuredGrid3D,
        x: f64,
        slip: [f64; 3],
        displacement: f64,
        cutters: Vec<usize>,
        index: usize,
    ) -> Fault {
        let field = |f: &dyn Fn([f64; 3]) -> f64| {
            let values = (0..grid.n_nodes())
                .map(|n| {
                    let (i, j, k) = grid.node_ijk(n);
                    f([i as f64 * 100.0, j as f64 * 100.0, k as f64 * 100.0])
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
                field(&|p| p[0] - x).into(),
                field(&|p| (0..3).map(|i| p[i] * slip[i]).sum::<f64>() / 500.0).into(),
                field(&|p| p[2]).into(),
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

    /// The plane x, the unit slip direction and the displacement of a chain fault
    /// (C, B and A, in this order). The slip of each fault has an x part, so a point
    /// that one fault moves can cross the plane of the next fault.
    const PLANES: [f64; 3] = [300.0, 500.0, 700.0];
    const SLIPS: [[f64; 3]; 3] = [[0.8, 0.6, 0.0], [0.8, 0.6, 0.0], [0.6, 0.8, 0.0]];
    const DISPLACEMENTS: [f64; 3] = [20.0, 30.0, 50.0];

    /// Move `p` through the fault `k`, as the kernel does, with the planes above. The
    /// fault reads its hanging-wall test at `p` moved through its own cutters, and it
    /// moves `p` itself by its displacement along its slip.
    fn hand_apply(k: usize, p: [f64; 3], cutters: &[Vec<usize>]) -> [f64; 3] {
        let q = cutters[k].iter().fold(p, |q, &c| hand_apply(c, q, cutters));
        if q[0] - PLANES[k] > 0.0 {
            std::array::from_fn(|i| p[i] + SLIPS[k][i] * DISPLACEMENTS[k])
        } else {
            p
        }
    }

    /// Move `p` through the faults in `order`, one after the other.
    fn hand_restore(order: &[usize], p: [f64; 3], cutters: &[Vec<usize>]) -> [f64; 3] {
        order.iter().fold(p, |p, &k| hand_apply(k, p, cutters))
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
        let cutter_lists: Vec<Vec<usize>> = ["C", "B", "A"].iter().map(|n| cutters(n)).collect();
        let faults = (0..3)
            .map(|k| {
                Arc::new(planar_fault(
                    grid,
                    PLANES[k],
                    SLIPS[k],
                    DISPLACEMENTS[k],
                    cutter_lists[k].clone(),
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

        // Points near the planes of B and A: the move through C or B can cross the plane
        // of the next fault.
        let xs = [
            250.0, 350.0, 470.0, 485.0, 495.0, 560.0, 660.0, 680.0, 690.0, 750.0,
        ];
        let points: Vec<[f64; 3]> = xs
            .iter()
            .enumerate()
            .map(|(k, &x)| [x, 200.0 + 30.0 * k as f64, 200.0 + 50.0 * k as f64])
            .collect();

        // At least 2 points are on the other side of a plane after an earlier fault moves them.
        let side = |p: [f64; 3]| [p[0] > PLANES[1], p[0] > PLANES[2]];
        let crossing = points
            .iter()
            .filter(|&&p| side(p) != side(hand_restore(&[0], p, &cutter_lists)))
            .count();
        assert!(crossing >= 2, "{crossing} points cross a plane");

        let sides = [Side::Free; 3];
        let restore =
            |order: &[usize]| chain.restore_batch(order, &points, false, &sides, &[false; 3], 1);
        let restored = restore(&order);
        for ((p, q), &x) in points.iter().zip(&restored).zip(&xs) {
            let expected = hand_restore(&order, *p, &cutter_lists);
            assert_eq!(p[0], x);
            for i in 0..3 {
                assert!(
                    (q[i] - expected[i]).abs() < 1e-6 * 50.0,
                    "{p:?} -> {q:?}, expected {expected:?}"
                );
            }
        }

        // A wrong order gives another point for at least one point.
        let wrong = restore(&[2, 1, 0]);
        let differs = wrong
            .iter()
            .zip(&restored)
            .any(|(w, q)| (0..3).any(|i| (w[i] - q[i]).abs() > 1e-3));
        assert!(differs, "the order [2, 1, 0] gives the same points");
    }
}
