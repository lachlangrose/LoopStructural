#![cfg(feature = "recipe")]
//! Probe: the Rust solve of the base `strati2` converges.

use loop_model_core::recipe::{CutEntry, Keep, UnconformityType};
use loop_model_core::{Edit, Engine, LoadOptions, Relationship};
use std::path::Path;
use std::sync::Arc;

/// Remove the relations that block `strati2`, update, and check each solve.
fn probe(case: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
        .join("recipe.yaml");
    let mut engine = Engine::from_recipe_file(
        &path,
        Arc::new(loop_interpolation_core::StandardFactory),
        LoadOptions {
            solved_fields: false,
            threads: 1,
        },
    )
    .unwrap();
    // The job of a feature holds no region. Thus the solve is the same as with the cut.
    let relations = [
        Relationship::Cut {
            target: "strati".to_string(),
            entry: CutEntry {
                feature: "strati2".to_string(),
                keep: Keep::Below,
                value: 1.0,
            },
        },
        Relationship::UnconformityBase {
            feature: "strati2".to_string(),
            value: 1.0,
            kind: UnconformityType::Erosional,
        },
    ];
    for relation in relations {
        engine.edit(Edit::RemoveRelationship(relation)).unwrap();
    }

    let report = engine.update().unwrap();

    let i = report.built.iter().position(|n| n == "strati2").unwrap();
    assert_eq!(report.reports.len(), report.built.len());
    assert!(report.reports.iter().all(|r| r.converged));
    // Use `--nocapture` to see these numbers.
    println!(
        "{case}: strati2 iterations={} nodes={} residual={:e}",
        report.reports[i].iterations,
        engine.instructions("strati2").unwrap().grid.n_nodes(),
        report.reports[i].residual,
    );
}

#[test]
fn probe_ex_basic_4() {
    probe("ex_basic_4_multiple_groups");
}

#[test]
fn probe_ex_basic_5() {
    probe("ex_basic_5_using_stratigraphic_column");
}
