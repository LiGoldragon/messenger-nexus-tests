//! `communication-meta <state dir> '<meta Signal datom>'`: the code
//! repository's one-shot command of the meta Signal, the same `Command` its
//! binary runs, built here for the tests.

use std::process::ExitCode;

use communication_commander::Command;

fn main() -> ExitCode {
    Command::Meta.run(std::env::args_os().skip(1))
}
