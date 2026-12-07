//! Two engines in one process share nothing (FR-019, FR-020).
#![cfg(feature = "recipe")]

mod common;

use common::{FlatJobs, PROBE, Spec, make_engine, recipe_text};

const RECIPE_A: [Spec; 2] = [
    ("foliation", "base", &[]),
    ("foliation", "upper", &["base"]),
];
const RECIPE_B: [Spec; 3] = [
    ("foliation", "base", &[]),
    ("foliation", "mid", &[]),
    ("foliation", "top", &["mid"]),
];
const NAMES_A: [&str; 2] = ["base", "upper"];
const NAMES_B: [&str; 3] = ["base", "mid", "top"];

/// The thread count of both engines. More than one thread shows a shared pool or a shared state.
const THREADS: usize = 2;

/// Build an engine, change `base` with a new job source, update, and give the values of `base`.
fn flow(text: &str, names: &[&str], first: f64, second: f64) -> Vec<f64> {
    let mut engine = make_engine(text, THREADS);
    engine.set_job_source(FlatJobs::new(names, first));
    engine.update().expect("first update");
    engine.set_job_source(FlatJobs::new(names, second));
    engine.mark_changed("base").expect("mark base");
    engine.update().expect("second update");
    engine.evaluate_feature("base", &PROBE).expect("base")
}

#[test]
fn an_update_of_one_engine_does_not_change_the_other() {
    let mut a = make_engine(&recipe_text(&RECIPE_A), THREADS);
    let mut b = make_engine(&recipe_text(&RECIPE_B), THREADS);
    let jobs_a = FlatJobs::new(&NAMES_A, 0.0);
    let jobs_b = FlatJobs::new(&NAMES_B, 50.0);
    a.set_job_source(jobs_a.clone());
    b.set_job_source(jobs_b.clone());
    a.update().expect("update a");
    b.update().expect("update b");
    let b_before = b.evaluate_feature("base", &PROBE).expect("b base");
    let a_before = a.evaluate_feature("base", &PROBE).expect("a base");
    let b_calls = jobs_b.calls();

    a.set_job_source(FlatJobs::new(&NAMES_A, 300.0));
    a.mark_changed("base").expect("mark base");
    a.update().expect("second update a");

    assert_eq!(
        b.evaluate_feature("base", &PROBE).expect("b base"),
        b_before
    );
    assert_eq!(jobs_b.calls(), b_calls, "the job source of b is not called");
    assert!(b.stale().is_empty());
    assert_ne!(
        a.evaluate_feature("base", &PROBE).expect("a base"),
        a_before,
        "the update changed engine a"
    );
}

#[test]
fn two_engines_in_two_threads_give_the_sequential_result() {
    let (text_a, text_b) = (recipe_text(&RECIPE_A), recipe_text(&RECIPE_B));
    let expected_a = flow(&text_a, &NAMES_A, 0.0, 300.0);
    let expected_b = flow(&text_b, &NAMES_B, 50.0, 150.0);
    assert!(expected_a.iter().chain(&expected_b).all(|v| v.is_finite()));
    for _ in 0..4 {
        let (got_a, got_b) = std::thread::scope(|s| {
            let ta = s.spawn(|| flow(&text_a, &NAMES_A, 0.0, 300.0));
            let tb = s.spawn(|| flow(&text_b, &NAMES_B, 50.0, 150.0));
            (ta.join().expect("thread a"), tb.join().expect("thread b"))
        });
        assert_eq!(got_a, expected_a);
        assert_eq!(got_b, expected_b);
    }
}
