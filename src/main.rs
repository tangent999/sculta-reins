use std::process::ExitCode;

fn main() -> ExitCode {
    sculta_reins::run_cli_os_args(std::env::args_os())
}
