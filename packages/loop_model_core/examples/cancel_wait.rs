//! Measure the wait after a cancel, and the time cost of a cancel flag (spec 037, plan D6).
//!
//! `cancel_wait RECIPE THREADS ELEMENTS METHOD wait SECONDS...` cancels an update after each of
//! the times and prints the wait. `cancel_wait RECIPE THREADS ELEMENTS METHOD cost ROUNDS`
//! compares updates with no flag and with a flag that is never set. ELEMENTS 0 and METHOD `-`
//! keep the values of the recipe. METHOD is `FDI`, `PLI` or `P2`.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use loop_interpolation_core::StandardFactory;
use loop_model_core::{Edit, LoadOptions, Model, SettingsBlock, UpdateControl};

struct Case {
    recipe: String,
    threads: usize,
    elements: f64,
    method: String,
}

impl Case {
    /// Load the recipe and set the elements and the method of each feature.
    fn model(&self) -> Model {
        let options = LoadOptions {
            solved_fields: false,
            threads: self.threads,
        };
        let path = Path::new(&self.recipe);
        let mut model =
            Model::from_recipe_file(path, Arc::new(StandardFactory), options).expect("load");
        let mut settings: Vec<(&str, serde_json::Value)> = Vec::new();
        if self.elements > 0.0 {
            settings.push(("nelements", self.elements.into()));
        }
        if self.method != "-" {
            settings.push(("interpolatortype", self.method.as_str().into()));
        }
        let features = &model.recipe().model.features;
        let names: Vec<String> = features
            .iter()
            .flatten()
            .map(|f| f.name().to_string())
            .collect();
        for name in names {
            for (key, value) in &settings {
                let edit = Edit::Setting {
                    feature: name.clone(),
                    block: SettingsBlock::Main,
                    key: key.to_string(),
                    value: Some(value.clone()),
                };
                model.edit(edit).expect("setting");
            }
        }
        model
    }
}

/// Cancel an update after `delay` and print the wait.
fn wait(case: &Case, delay: Duration) {
    let mut model = case.model();
    let flag = AtomicBool::new(false);
    let (result, end, set) = std::thread::scope(|scope| {
        let timer = scope.spawn(|| {
            std::thread::sleep(delay);
            let set = Instant::now();
            flag.store(true, Ordering::Relaxed);
            set
        });
        let result = model.update_with(UpdateControl {
            progress: None,
            cancel: Some(&flag),
        });
        (result, Instant::now(), timer.join().expect("the timer"))
    });
    match result {
        Ok(_) => println!("cancel at {delay:?}: the update was complete before the cancel"),
        Err(e) => {
            let wait = end.duration_since(set).as_secs_f64() * 1e3;
            println!("cancel at {delay:?}: wait {wait:.1} ms ({e})");
        }
    }
}

/// Print the best time of `rounds` updates with no flag, and with a flag that is never set.
fn cost(case: &Case, rounds: usize) {
    let never = AtomicBool::new(false);
    let mut best = [f64::INFINITY; 2];
    for round in 0..2 * rounds {
        // The order changes in each pair, so a slow drift of the computer has less effect.
        let k = (round + round / 2) % 2;
        let mut model = case.model();
        let start = Instant::now();
        model
            .update_with(UpdateControl {
                progress: None,
                cancel: (k == 1).then_some(&never),
            })
            .expect("update");
        best[k] = best[k].min(start.elapsed().as_secs_f64());
    }
    println!(
        "best of {rounds}: no flag {:.3} s, with a flag {:.3} s, ratio {:.3}",
        best[0],
        best[1],
        best[1] / best[0]
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [recipe, threads, elements, method, mode, values @ ..] = args.as_slice() else {
        eprintln!("usage: cancel_wait RECIPE THREADS ELEMENTS METHOD wait|cost VALUE...");
        std::process::exit(2);
    };
    let case = Case {
        recipe: recipe.clone(),
        threads: threads.parse().expect("THREADS"),
        elements: elements.parse().expect("ELEMENTS"),
        method: method.clone(),
    };
    for value in values {
        match mode.as_str() {
            "wait" => {
                let seconds = value.parse().expect("SECONDS");
                wait(&case, Duration::from_secs_f64(seconds));
            }
            "cost" => cost(&case, value.parse().expect("ROUNDS")),
            _ => panic!("the mode must be wait or cost"),
        }
    }
}
