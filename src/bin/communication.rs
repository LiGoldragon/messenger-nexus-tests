//! `communication <state dir> '<Signal datom>'`: the code repository's one-shot
//! command, the same `Command` its binary runs, built here for the tests.

use std::process::ExitCode;

use communication_commander::Command;

fn main() -> ExitCode {
    Command::Ordinary.run(std::env::args_os().skip(1))
}
