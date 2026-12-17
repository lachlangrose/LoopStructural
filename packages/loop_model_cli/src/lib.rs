//! The command line library of `loop-model`.

mod args;

use std::ffi::OsString;
use std::io::Write;
use std::sync::atomic::AtomicBool;

use clap::Parser;
use clap::error::ErrorKind;

use args::Cli;

/// Run the command line with `args` (without the program name). `cancel` is the cancel
/// flag. `poll` runs at each progress event; when it returns `true`, the command sets
/// `cancel`. Return the exit code. All output goes to `out` and `err`.
pub fn run(
    args: Vec<OsString>,
    cancel: &AtomicBool,
    poll: Option<&(dyn Fn() -> bool + Sync)>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let _ = (cancel, poll);
    let argv = std::iter::once(OsString::from("loop-model")).chain(args);
    let cli = match Cli::try_parse_from(argv) {
        Ok(cli) => cli,
        Err(e) => {
            return match e.kind() {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
                    let _ = write!(out, "{e}");
                    0
                }
                _ => {
                    let _ = write!(err, "{e}");
                    2
                }
            };
        }
    };
    let _ = cli.command;
    let _ = writeln!(err, "error: not built");
    2
}
