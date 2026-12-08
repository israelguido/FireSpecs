use clap::Parser;
use firespecs::{Cli, ExitCode};

fn main() -> std::process::ExitCode {
    // clap exits with 0 for --help/--version and 2 for usage errors.
    let cli = Cli::parse();
    match firespecs::run(cli.command) {
        Ok(()) => ExitCode::Success.into(),
        Err(err) => {
            eprintln!("error: {err}");
            err.exit_code().into()
        }
    }
}
