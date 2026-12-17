//! The `loop-model` program.

use std::sync::atomic::{AtomicBool, Ordering};

static CANCEL: AtomicBool = AtomicBool::new(false);

fn main() {
    // A failed handler install only means that Ctrl-C ends the program at once.
    let _ = ctrlc::set_handler(|| CANCEL.store(true, Ordering::SeqCst));
    let code = loop_model_cli::run(
        std::env::args_os().skip(1).collect(),
        &CANCEL,
        None,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    std::process::exit(code);
}
