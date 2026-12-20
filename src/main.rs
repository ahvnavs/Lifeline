use clap::Parser;
use lifeline_cli::capabilities::probe_all;
use lifeline_cli::cli::{Cli, Commands};
use lifeline_cli::error::LifelineError;
use lifeline_cli::output::{render_doctor, render_init, render_status};
use lifeline_cli::project::{init_project, load_status};
use std::env;
use std::process::ExitCode;

fn run() -> Result<(), LifelineError> {
    let cli = Cli::parse();
    let cwd = env::current_dir()
        .map_err(|e| LifelineError::from_io("failed to determine current directory", e))?;

    match cli.command {
        Commands::Doctor => {
            let report = probe_all();
            if cli.json {
                let json = serde_json::to_string_pretty(&report).map_err(|e| {
                    LifelineError::Internal(format!("failed to serialize JSON: {e}"))
                })?;
                println!("{json}");
            } else {
                print!("{}", render_doctor(&report));
            }
        }
        Commands::Init => {
            let res = init_project(&cwd)?;
            if cli.json {
                let json = serde_json::to_string_pretty(&res).map_err(|e| {
                    LifelineError::Internal(format!("failed to serialize JSON: {e}"))
                })?;
                println!("{json}");
            } else {
                print!("{}", render_init(&res));
            }
        }
        Commands::Status => {
            let report = load_status(&cwd)?;
            if cli.json {
                let json = serde_json::to_string_pretty(&report).map_err(|e| {
                    LifelineError::Internal(format!("failed to serialize JSON: {e}"))
                })?;
                println!("{json}");
            } else {
                print!("{}", render_status(&report));
            }
        }
    }

    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let wants_json = env::args().any(|a| a == "--json");
            if wants_json {
                if let Ok(json) = serde_json::to_string_pretty(&err.to_json()) {
                    println!("{json}");
                } else {
                    eprintln!("[ERR] {err}");
                }
            } else {
                eprintln!("[ERR] {err}");
            }
            ExitCode::from(err.exit_code().as_i32() as u8)
        }
    }
}
