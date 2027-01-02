//! Tests of the command line `loop-model` (plan D8).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Stdio;
use std::process::{Command, Output};
use std::sync::atomic::AtomicBool;

use loop_model_core::convert::convert_file;
use serde_json::Value;
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_loop-model");

/// The path of the recipe of a golden case.
fn case_recipe(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/model_golden/cases")
        .join(case)
        .join("recipe.yaml")
}

/// Convert a golden case to a version 3 recipe in a new folder. Return the folder and the
/// path of the recipe.
fn v3_recipe(case: &str) -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let recipe = dir.path().join("recipe.yaml");
    convert_file(&case_recipe(case), &recipe).unwrap();
    // These tests use the old frame model.
    edit_recipe(
        &recipe,
        "\nmodel:\n",
        "\nmodel:\n  frame_model: scalar\n",
        1,
    );
    (dir, recipe)
}

/// Change the text of a recipe. The old text must be in the recipe.
fn edit_recipe(recipe: &Path, old: &str, new: &str, count: usize) {
    let text = std::fs::read_to_string(recipe).unwrap();
    assert!(text.contains(old), "the recipe has no text '{old}'");
    std::fs::write(recipe, text.replacen(old, new, count)).unwrap();
}

/// Make a version 3 recipe with the features `fault`, `S` and `strati` blocked: the
/// fault has a region on a foliation and `S` is a splay of it.
fn blocked_recipe() -> (TempDir, PathBuf) {
    let (dir, recipe) = v3_recipe("an_fault_throw");
    edit_recipe(
        &recipe,
        "  - kind: fault\n    feature: fault\n  features:",
        "  - kind: fault\n    feature: fault\n  - kind: fault\n    feature: S\n  features:",
        1,
    );
    edit_recipe(
        &recipe,
        "    regions: []\n    settings:\n      fault_buffer",
        "    regions:\n    - kind: positive\n      feature: SRC\n      point: [500.0, 500.0, 250.0]\n      vector: [1.0, 0.0, 0.0]\n    settings:\n      fault_buffer",
        1,
    );
    let text = std::fs::read_to_string(&recipe).unwrap();
    // The text of the fault feature is the base of the fault `S`.
    let start = text.find("  - kind: fault\n    abuts").unwrap();
    let end = text.find("  - kind: foliation").unwrap();
    let fault = &text[start..end];
    let second = fault
        .replace("name: fault", "name: S")
        .replace("    regions:\n    - kind: positive\n      feature: SRC\n      point: [500.0, 500.0, 250.0]\n      vector: [1.0, 0.0, 0.0]\n", "    regions: []\n")
        .replace("splays: []", "splays:\n    - fault");
    let source = "  - kind: foliation\n    cut_by: []\n    faults: []\n    name: SRC\n    regions: []\n    settings:\n      interpolatortype: FDI\n      nelements: 5000.0\n";
    let new = format!("{}{second}{source}{}", &text[..end], &text[end..]);
    std::fs::write(&recipe, new).unwrap();
    // Data rows for `S` (on the fault plane) and for the foliation `SRC` (x increases).
    // Each row has one field for each column of the header of the converted table.
    let data = recipe.with_file_name("data.csv");
    let mut text = std::fs::read_to_string(&data).unwrap();
    let header: Vec<String> = text
        .lines()
        .next()
        .unwrap()
        .split(',')
        .map(|name| name.trim().to_lowercase())
        .collect();
    let row = |fields: &[(&str, String)]| -> String {
        let cells: Vec<String> = header
            .iter()
            .map(|name| {
                fields
                    .iter()
                    .find(|(key, _)| key == name)
                    .map(|(_, value)| value.clone())
                    .unwrap_or_default()
            })
            .collect();
        format!("{}\n", cells.join(","))
    };
    let mut rows = String::new();
    for y in [450.0, 550.0] {
        for (x, z) in [(586.6, 100.0), (500.0, 250.0), (413.4, 400.0)] {
            rows += &row(&[
                ("x", x.to_string()),
                ("y", y.to_string()),
                ("z", z.to_string()),
                ("val", "0.0".to_string()),
                ("feature_name", "S".to_string()),
            ]);
        }
    }
    for x in [100.0, 300.0, 500.0, 700.0, 900.0] {
        for (y, z) in [(100.0, 100.0), (500.0, 300.0), (900.0, 100.0)] {
            let at = [
                ("x", x.to_string()),
                ("y", y.to_string()),
                ("z", z.to_string()),
                ("feature_name", "SRC".to_string()),
            ];
            let mut value = at.to_vec();
            value.push(("val", (x - 500.0).to_string()));
            rows += &row(&value);
            let mut vector = at.to_vec();
            vector.extend([
                ("vx", "1".to_string()),
                ("vy", "0".to_string()),
                ("vz", "0".to_string()),
                ("vector_type", "normal".to_string()),
            ]);
            rows += &row(&vector);
        }
    }
    text += &rows;
    std::fs::write(&data, text).unwrap();
    (dir, recipe)
}

/// The result of a call of `run`.
struct Run {
    code: i32,
    out: String,
    err: String,
}

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

/// Call `loop_model_cli::run`.
fn run_lib(list: &[&str], poll: Option<&(dyn Fn() -> bool + Sync)>) -> Run {
    let cancel = AtomicBool::new(false);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = loop_model_cli::run(args(list), &cancel, poll, &mut out, &mut err);
    Run {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

fn s(path: &Path) -> &str {
    path.to_str().unwrap()
}

/// The sorted names of the files under `dir`, with the text of each file.
fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, dir: &Path, found: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(base, &path, found);
            } else {
                let name = path.strip_prefix(base).unwrap().display().to_string();
                found.push((name, std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut found = Vec::new();
    walk(dir, dir, &mut found);
    found.sort();
    found
}

fn names(dir: &Path) -> Vec<String> {
    snapshot(dir).into_iter().map(|(n, _)| n).collect()
}

fn json_of(text: &str) -> Value {
    serde_json::from_str(text.trim()).unwrap()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

/// The names in the folder `dir` that start with `prefix`, next to `out`.
fn leftovers(out: &Path) -> Vec<String> {
    let stem = out.file_name().unwrap().to_str().unwrap().to_string();
    std::fs::read_dir(out.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with(&format!("{stem}.")))
        .collect()
}

#[test]
fn build_writes_the_output_set_and_exit_0() {
    let (dir, recipe) = v3_recipe("an_fault_throw");
    let out = dir.path().join("out");
    let run = run_lib(&["build", s(&recipe), "--out", s(&out)], None);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        names(&out),
        ["data.csv", "recipe.fields.npz", "recipe.yaml"]
    );
    assert!(run.out.contains("built: "), "{}", run.out);
    assert!(run.out.contains("fault"), "{}", run.out);
}

#[test]
fn build_with_surfaces_and_block_model_writes_vtp_and_vti() {
    let (dir, recipe) = v3_recipe("an_fault_throw");
    let out = dir.path().join("out");
    let run = run_lib(
        &[
            "build",
            s(&recipe),
            "--out",
            s(&out),
            "--surfaces",
            "--block-model",
            "--cells",
            "4",
            "4",
            "3",
        ],
        None,
    );
    assert_eq!(run.code, 0, "{}", run.err);
    let found = names(&out);
    assert!(
        found
            .iter()
            .any(|n| n.starts_with("surfaces") && n.ends_with(".vtp")),
        "{found:?}"
    );
    assert!(found.iter().any(|n| n.ends_with(".vti")), "{found:?}");
}

#[test]
fn blocked_features_give_exit_1_and_the_output_set() {
    let (dir, recipe) = blocked_recipe();
    let out = dir.path().join("out");
    let run = run_lib(
        &[
            "build",
            s(&recipe),
            "--out",
            s(&out),
            "--surfaces",
            "--json",
        ],
        None,
    );
    assert_eq!(run.code, 1, "{}{}", run.out, run.err);
    let found = names(&out);
    assert!(found.contains(&"recipe.yaml".to_string()), "{found:?}");
    assert!(found.contains(&"data.csv".to_string()), "{found:?}");
    assert!(
        !found.iter().any(|n| n.ends_with(".fields.npz")),
        "{found:?}"
    );
    let summary = json_of(&run.out);
    assert_eq!(summary["status"], "incomplete");
    let warnings = strings(&summary["warnings"]);
    assert!(
        warnings
            .iter()
            .any(|w| w.starts_with("solved fields not written: ")),
        "{warnings:?}"
    );
    for name in ["fault", "S"] {
        let wanted = format!("left out: {name}: the feature is blocked");
        assert!(warnings.contains(&wanted), "{wanted}: {warnings:?}");
    }
    // The summary names each feature that the engine did not build.
    assert!(summary["built"].is_array(), "{summary}");
    let blocked = strings(&summary["blocked"]);
    let not_built = strings(&summary["not_built_events"]);
    assert!(blocked.contains(&"strati".to_string()), "{summary}");
    for name in ["fault", "S"] {
        assert!(not_built.contains(&name.to_string()), "{summary}");
    }
}

#[test]
fn bad_recipe_gives_exit_2_one_line_and_no_output() {
    let dir = TempDir::new().unwrap();
    let out = dir.path().join("out");
    let one_line = |run: &Run| {
        assert_eq!(run.code, 2, "{}", run.err);
        assert!(run.err.starts_with("error: "), "{}", run.err);
        assert_eq!(run.err.trim_end().lines().count(), 1, "{}", run.err);
        assert!(!out.exists());
        assert!(leftovers(&out).is_empty());
    };
    // Bad YAML.
    let bad = dir.path().join("bad.yaml");
    std::fs::write(&bad, "schema: [unclosed\n  : :\n").unwrap();
    one_line(&run_lib(&["build", s(&bad), "--out", s(&out)], None));
    // A version 2 recipe: the text names `loop-model convert`.
    let v2 = case_recipe("an_fault_throw");
    let run = run_lib(&["build", s(&v2), "--out", s(&out)], None);
    one_line(&run);
    assert!(run.err.contains("loop-model convert"), "{}", run.err);
    // An unknown data file.
    let (rdir, recipe) = v3_recipe("an_fault_throw");
    edit_recipe(&recipe, "path: data.csv", "path: no_such_file.csv", 1);
    one_line(&run_lib(&["build", s(&recipe), "--out", s(&out)], None));
    drop(rdir);
}

#[test]
fn an_output_folder_without_force_is_not_changed() {
    let (dir, recipe) = v3_recipe("an_fault_throw");
    let out = dir.path().join("out");
    std::fs::create_dir(&out).unwrap();
    std::fs::write(out.join("keep.txt"), "old").unwrap();
    let before = snapshot(&out);
    let run = run_lib(&["build", s(&recipe), "--out", s(&out)], None);
    assert_eq!(run.code, 2, "{}", run.err);
    assert!(run.err.contains("--force"), "{}", run.err);
    assert_eq!(snapshot(&out), before);
    assert!(leftovers(&out).is_empty());
}

#[test]
fn cancel_gives_exit_130_and_leaves_the_folder_as_it_was() {
    let (dir, recipe) = v3_recipe("an_fault_throw");
    let out = dir.path().join("out");
    let first = run_lib(&["build", s(&recipe), "--out", s(&out)], None);
    assert_eq!(first.code, 0, "{}", first.err);
    let before = snapshot(&out);
    let run = run_lib(
        &[
            "build",
            s(&recipe),
            "--out",
            s(&out),
            "--force",
            "--no-saved-fields",
        ],
        Some(&|| true),
    );
    assert_eq!(run.code, 130, "{}", run.err);
    assert_eq!(snapshot(&out), before);
    assert!(leftovers(&out).is_empty());
}

#[test]
fn a_cancel_flag_set_before_the_update_gives_exit_130() {
    let (dir, recipe) = v3_recipe("an_fault_throw");
    let out = dir.path().join("out");
    let cancel = AtomicBool::new(true);
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let code = loop_model_cli::run(
        args(&["build", s(&recipe), "--out", s(&out), "--no-saved-fields"]),
        &cancel,
        None,
        &mut o,
        &mut e,
    );
    assert_eq!(code, 130, "{}", String::from_utf8_lossy(&e));
    assert!(!out.exists());
    assert!(leftovers(&out).is_empty());
}

#[test]
fn a_poll_that_fires_after_the_update_gives_exit_130_and_no_output() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let (dir, recipe) = v3_recipe("an_fault_throw");
    let out = dir.path().join("out");
    // The first call is the check after the load. Each later call says stop.
    let calls = AtomicUsize::new(0);
    let poll = || calls.fetch_add(1, Ordering::SeqCst) >= 1;
    let run = run_lib(
        &["build", s(&recipe), "--out", s(&out), "--no-saved-fields"],
        Some(&poll),
    );
    assert_eq!(run.code, 130, "{}", run.err);
    assert!(!out.exists());
    assert!(leftovers(&out).is_empty());
}

#[test]
fn convert_does_not_replace_an_existing_data_file() {
    let dir = TempDir::new().unwrap();
    let old = dir.path().join("data.csv");
    std::fs::write(&old, "old").unwrap();
    let recipe = dir.path().join("recipe.yaml");
    let run = run_lib(
        &["convert", s(&case_recipe("an_fault_throw")), s(&recipe)],
        None,
    );
    assert_eq!(run.code, 2, "{}", run.err);
    assert!(
        run.err.contains("exists; convert would replace it"),
        "{}",
        run.err
    );
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "old");
    assert!(!recipe.exists());
    assert!(leftovers(&recipe).is_empty());
}

#[cfg(unix)]
#[test]
fn interrupt_signal_gives_exit_130() {
    use std::io::{BufRead, BufReader};
    let (dir, recipe) = v3_recipe("an_fault_throw");
    // A bigger grid: each solve takes more than 0.5 s.
    edit_recipe(
        &recipe,
        "    nsteps:\n    - 28\n    - 28\n    - 14",
        "    nsteps:\n    - 60\n    - 60\n    - 30",
        1,
    );
    let out = dir.path().join("out");
    // The guard stops the child if an assertion fails.
    struct Guard(std::process::Child);
    impl Drop for Guard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut child = Guard(
        Command::new(BIN)
            .args(["build", s(&recipe), "--out", s(&out), "--progress"])
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut reader = BufReader::new(child.0.stderr.take().unwrap());
    let mut line = String::new();
    loop {
        line.clear();
        assert!(reader.read_line(&mut line).unwrap() > 0, "no start line");
        if line.starts_with("start ") {
            break;
        }
    }
    let status = Command::new("kill")
        .args(["-INT", &child.0.id().to_string()])
        .status()
        .unwrap();
    assert!(status.success());
    // The solve that started does not run to its end.
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut reader, &mut rest).unwrap();
    assert!(!rest.contains("end "), "the solve ended: {rest}");
    let status = child.0.wait().unwrap();
    assert_eq!(status.code(), Some(130));
    assert!(!out.exists());
    assert!(leftovers(&out).is_empty());
}

#[test]
fn saved_fields_next_to_the_recipe_give_no_solve() {
    let (dir, recipe) = v3_recipe("an_fault_throw");
    let first_out = dir.path().join("first");
    let run = run_lib(
        &["build", s(&recipe), "--out", s(&first_out), "--json"],
        None,
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(!strings(&json_of(&run.out)["built"]).is_empty());
    let saved = first_out.join("recipe.yaml");
    let second_out = dir.path().join("second");
    let run = run_lib(
        &["build", s(&saved), "--out", s(&second_out), "--json"],
        None,
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(
        strings(&json_of(&run.out)["built"]).is_empty(),
        "{}",
        run.out
    );
}

#[test]
fn json_summary_parses_and_has_the_keys() {
    let (dir, recipe) = v3_recipe("an_fault_throw");
    let out = dir.path().join("out");
    let run = run_lib(&["build", s(&recipe), "--out", s(&out), "--json"], None);
    assert_eq!(run.code, 0, "{}", run.err);
    let summary = json_of(&run.out);
    for key in [
        "status",
        "built",
        "blocked",
        "not_built_events",
        "warnings",
        "seconds",
        "output",
        "report",
    ] {
        assert!(summary.get(key).is_some(), "no key {key}: {summary}");
    }
    assert_eq!(summary["status"], "ok");
    assert!(summary["seconds"].is_number());
    assert_eq!(summary["output"], s(&out));
}

#[test]
fn update_report_has_the_frames_key() {
    let report = |dir: &TempDir, recipe: &Path| {
        let out = dir.path().join("out");
        let run = run_lib(&["build", s(recipe), "--out", s(&out), "--json"], None);
        assert_eq!(run.code, 0, "{}", run.err);
        json_of(&run.out)["report"].clone()
    };
    // The old model has no frame check.
    let (dir, recipe) = v3_recipe("an_fault_throw");
    assert_eq!(report(&dir, &recipe)["frames"], serde_json::json!([]));

    let dir = TempDir::new().unwrap();
    let recipe = dir.path().join("recipe.yaml");
    convert_file(&case_recipe("an_fault_throw"), &recipe).unwrap();
    let report = report(&dir, &recipe);
    let frames = report["frames"].as_array().expect("an array");
    assert_eq!(frames.len(), 2, "{report}");
    for (frame, coordinate) in frames.iter().zip([1, 2]) {
        assert_eq!(frame["frame"], "fault");
        assert_eq!(frame["coordinate"], coordinate);
        for key in ["nodes", "unconnected", "closed", "undefined"] {
            assert!(frame[key].is_u64(), "no count {key}: {frame}");
        }
        assert!(frame["nodes"].as_u64() > Some(0), "{frame}");
        assert!(frame["data_offset"].is_number(), "{frame}");
        assert!(frame.get("flags").is_none());
        for datum in frame["data"].as_array().expect("an array") {
            for key in [
                "row",
                "point",
                "value",
                "path_value",
                "difference",
                "partner",
            ] {
                assert!(datum.get(key).is_some(), "no key {key}: {datum}");
            }
        }
    }
}

#[test]
fn each_command_gives_help_with_exit_0() {
    for list in [
        vec!["--help"],
        vec!["build", "--help"],
        vec!["evaluate", "--help"],
        vec!["convert", "--help"],
    ] {
        let run = run_lib(&list, None);
        assert_eq!(run.code, 0, "{list:?}: {}", run.err);
        assert!(run.out.contains("Usage"), "{list:?}: {}", run.out);
        let binary = Command::new(BIN).args(&list).output().unwrap();
        assert_eq!(binary.status.code(), Some(0), "{list:?}");
    }
}

/// Read the values of a one dimensional or two dimensional `.npy` file of `f64`.
fn read_npy(path: &Path) -> Vec<f64> {
    let file = std::fs::File::open(path).unwrap();
    npyz::NpyFile::new(std::io::BufReader::new(file))
        .unwrap()
        .into_vec::<f64>()
        .unwrap()
}

#[test]
fn evaluate_csv_and_npy_give_the_same_values() {
    use npyz::WriterBuilder;
    let (dir, recipe) = v3_recipe("an_fault_throw");
    let points: Vec<[f64; 3]> = (0..20)
        .map(|i| {
            let t = i as f64;
            [100.0 + 40.0 * t, 900.0 - 37.0 * t, 20.0 + 11.0 * t]
        })
        .collect();
    let points_csv = dir.path().join("points.csv");
    let mut text = String::from("X,Y,Z\n");
    for p in &points {
        text += &format!("{},{},{}\n", p[0], p[1], p[2]);
    }
    std::fs::write(&points_csv, text).unwrap();
    let points_npy = dir.path().join("points.npy");
    {
        let file = std::fs::File::create(&points_npy).unwrap();
        let mut w = npyz::WriteOptions::new()
            .default_dtype()
            .shape(&[points.len() as u64, 3])
            .writer(file)
            .begin_nd()
            .unwrap();
        w.extend(points.iter().flatten().copied()).unwrap();
        w.finish().unwrap();
    }
    let result_csv = dir.path().join("values.csv");
    let result_npy = dir.path().join("values.npy");
    for (input, output) in [(&points_csv, &result_csv), (&points_npy, &result_npy)] {
        let run = run_lib(
            &[
                "evaluate",
                s(&recipe),
                "--points",
                s(input),
                "--out",
                s(output),
                "--what",
                "value:strati",
            ],
            None,
        );
        assert_eq!(run.code, 0, "{}", run.err);
    }
    let from_npy = read_npy(&result_npy);
    assert_eq!(from_npy.len(), points.len());
    let text = std::fs::read_to_string(&result_csv).unwrap();
    let from_csv: Vec<f64> = text
        .lines()
        .skip(1)
        .map(|l| l.rsplit(',').next().unwrap().parse().unwrap())
        .collect();
    assert_eq!(from_csv.len(), from_npy.len());
    for (a, b) in from_csv.iter().zip(&from_npy) {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    assert!(from_npy.iter().all(|v| v.is_finite()));
}

#[test]
fn the_binary_does_not_link_python() {
    let (tool, flag) = if cfg!(target_os = "macos") {
        ("otool", "-L")
    } else {
        ("ldd", "")
    };
    let mut command = Command::new(tool);
    if !flag.is_empty() {
        command.arg(flag);
    }
    let output: Output = command.arg(BIN).output().unwrap();
    assert!(output.status.success(), "{tool} failed");
    let text = String::from_utf8_lossy(&output.stdout).to_lowercase();
    assert!(text.lines().count() > 1, "no output of {tool}");
    assert!(!text.contains("python"), "{text}");
}

#[test]
fn build_runs_with_an_empty_environment() {
    for case in ["an_fault_throw", "ex_basic_6_unconformities_and_faults"] {
        let (dir, recipe) = v3_recipe(case);
        let out = dir.path().join("out");
        let output = Command::new(BIN)
            .env_clear()
            .args(["build", s(&recipe), "--out", s(&out)])
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{case}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(out.join("recipe.yaml").exists(), "{case}");
    }
}

/// The header columns of a CSV file.
fn csv_header(path: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap();
    text.lines()
        .next()
        .unwrap()
        .split(',')
        .map(str::to_string)
        .collect()
}

/// Write `text` to `name` in a new folder. Return the folder and the path of the file.
fn csv_file(name: &str, text: &str) -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

#[test]
fn convert_orientations_import_strike_dip() {
    let (dir, input) = csv_file("in.csv", "X,Y,Z,strike,dip,polarity\n1,2,3,90,45,1\n");
    let out = dir.path().join("out.csv");
    let run = run_lib(
        &["convert", "--orientations", "import", s(&input), s(&out)],
        None,
    );
    assert_eq!(run.code, 0, "{}", run.err);
    let header = csv_header(&out);
    for name in ["vx", "vy", "vz", "vector_type"] {
        assert!(header.iter().any(|h| h == name), "{header:?}");
    }
    for name in ["strike", "dip", "polarity"] {
        assert!(!header.iter().any(|h| h == name), "{header:?}");
    }
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("gradient"), "{text}");
    assert!(
        run.out
            .contains("note: imported 1 strike and dip rows as gradient"),
        "{}",
        run.out
    );
    assert!(
        run.out.contains(&format!("wrote: {}", s(&out))),
        "{}",
        run.out
    );
}

#[test]
fn convert_orientations_import_vector_type_normal() {
    let (dir, input) = csv_file("in.csv", "X,Y,Z,strike,dip,polarity\n1,2,3,90,45,1\n");
    let out = dir.path().join("out.csv");
    let run = run_lib(
        &[
            "convert",
            "--orientations",
            "import",
            "--vector-type",
            "normal",
            s(&input),
            s(&out),
        ],
        None,
    );
    assert_eq!(run.code, 0, "{}", run.err);
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("normal"), "{text}");
    assert!(!text.contains("gradient"), "{text}");
    assert!(
        run.out
            .contains("note: imported 1 strike and dip rows as normal"),
        "{}",
        run.out
    );
}

#[test]
fn convert_orientations_import_bad_polarity_gives_exit_2() {
    let (dir, input) = csv_file("in.csv", "X,Y,Z,strike,dip,polarity\n1,2,3,90,45,7\n");
    let out = dir.path().join("out.csv");
    let run = run_lib(
        &["convert", "--orientations", "import", s(&input), s(&out)],
        None,
    );
    assert_eq!(run.code, 2, "{}", run.err);
    assert!(run.err.contains("error:"), "{}", run.err);
    assert!(!run.err.contains("unexpected argument"), "{}", run.err);
    assert!(!out.exists());
}

#[test]
fn convert_orientations_export_strike_dip() {
    let (dir, input) = csv_file(
        "in.csv",
        "X,Y,Z,vx,vy,vz,vector_type\n1,2,3,0,0,1,gradient\n4,5,6,1,0,0,tangent\n",
    );
    let out = dir.path().join("out.csv");
    let run = run_lib(
        &["convert", "--orientations", "export", s(&input), s(&out)],
        None,
    );
    assert_eq!(run.code, 0, "{}", run.err);
    let header = csv_header(&out);
    for name in ["strike", "dip"] {
        assert!(header.iter().any(|h| h == name), "{header:?}");
    }
    assert!(
        run.out
            .contains("note: 1 tangent rows have no strike and dip"),
        "{}",
        run.out
    );
    assert!(
        run.out.contains(&format!("wrote: {}", s(&out))),
        "{}",
        run.out
    );
}

#[test]
fn convert_orientations_export_rejects_vector_type() {
    let (dir, input) = csv_file(
        "in.csv",
        "X,Y,Z,vx,vy,vz,vector_type\n1,2,3,0,0,1,gradient\n",
    );
    let out = dir.path().join("out.csv");
    let run = run_lib(
        &[
            "convert",
            "--orientations",
            "export",
            "--vector-type",
            "normal",
            s(&input),
            s(&out),
        ],
        None,
    );
    assert_eq!(run.code, 2, "{}", run.err);
    assert!(
        run.err
            .contains("error: --vector-type is not used with --orientations export"),
        "{}",
        run.err
    );
    assert!(!out.exists());
}

#[test]
fn convert_orientations_import_rejects_accept_differences() {
    let (dir, input) = csv_file("in.csv", "X,Y,Z,strike,dip,polarity\n1,2,3,90,45,1\n");
    let out = dir.path().join("out.csv");
    let run = run_lib(
        &[
            "convert",
            "--orientations",
            "import",
            "--accept-differences",
            s(&input),
            s(&out),
        ],
        None,
    );
    assert_eq!(run.code, 2, "{}", run.err);
    assert!(
        run.err
            .contains("error: --accept-differences is not used with --orientations import"),
        "{}",
        run.err
    );
    assert!(!out.exists());
}
