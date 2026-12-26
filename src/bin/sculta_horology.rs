use std::process::ExitCode;

fn main() -> ExitCode {
    sculta_reins::horology::run_horology_os_args(std::env::args_os())
}
