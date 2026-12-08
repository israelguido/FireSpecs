use clap::Parser;
use firespecs::{Cli, Error, ExitCode};

fn main() -> std::process::ExitCode {
    // clap exits with 0 for --help/--version and 2 for usage errors.
    let cli = Cli::parse();
    let result = std::env::current_dir()
        .map_err(Error::from)
        .and_then(|root| firespecs::run(cli.command, &root));
    match result {
        Ok(()) => ExitCode::Success.into(),
        Err(err) => {
            eprintln!("error: {err}");
            err.exit_code().into()
        }
    }
}
