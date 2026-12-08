//! Read a recipe and write it again, to check that Python loads the output.
//! Use: resave_recipe INPUT OUTPUT
//! Exit code: 0 done, 2 usage, read or write error.
use loop_model_core::recipe::parse;

fn fail(message: String) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        fail("use: resave_recipe INPUT OUTPUT".to_string());
    }
    let (input, output) = (&args[1], &args[2]);
    let text = std::fs::read_to_string(input)
        .unwrap_or_else(|e| fail(format!("cannot read {input}: {e}")));
    let recipe = parse(&text, input.ends_with(".json"))
        .unwrap_or_else(|e| fail(format!("cannot parse {input}: {e}")));
    let yaml = serde_yaml_ng::to_string(&recipe)
        .unwrap_or_else(|e| fail(format!("cannot serialise the recipe: {e}")));
    std::fs::write(output, yaml).unwrap_or_else(|e| fail(format!("cannot write {output}: {e}")));
}
