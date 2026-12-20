use clap::Parser;
use lifeline_cli::capabilities::probe_all;
use lifeline_cli::cli::{Cli, Commands};
use lifeline_cli::config::Config;
use lifeline_cli::error::LifelineError;
use lifeline_cli::output::{render_doctor, render_init, render_status};
use lifeline_cli::project::{discover_project_root, init_project, load_status, LIFELINE_DIR};
use lifeline_cli::restore::{apply_restore, plan_restore, undo_last_restore};
use lifeline_cli::snapshot::{
    create_checkpoint, diff_manifests, diff_working_tree, list_checkpoints, resolve_checkpoint,
    verify_checkpoint,
};
use serde::Serialize;
use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn print_json<T: Serialize>(value: &T) -> Result<(), LifelineError> {
    let json = serde_json::to_string_pretty(value)
        .map_err(|e| LifelineError::Internal(format!("failed to serialize JSON: {e}")))?;
    println!("{json}");
    Ok(())
}

fn require_project(cwd: &Path) -> Result<(PathBuf, Config), LifelineError> {
    let root = discover_project_root(cwd).ok_or(LifelineError::NotInitialized)?;
    let cfg = Config::load_from_path(&root.join(LIFELINE_DIR).join("config.toml"))?;
    Ok((root, cfg))
}

fn run() -> Result<(), LifelineError> {
    let cli = Cli::parse();
    let cwd = env::current_dir()
        .map_err(|e| LifelineError::from_io("failed to determine current directory", e))?;

    match cli.command {
        Commands::Doctor => {
            let report = probe_all();
            if cli.json {
                print_json(&report)?;
            } else {
                print!("{}", render_doctor(&report));
            }
        }
        Commands::Init => {
            let res = init_project(&cwd)?;
            if cli.json {
                print_json(&res)?;
            } else {
                print!("{}", render_init(&res));
            }
        }
        Commands::Status => {
            let report = load_status(&cwd)?;
            if cli.json {
                print_json(&report)?;
            } else {
                print!("{}", render_status(&report));
            }
        }
        Commands::Checkpoint { label } => {
            let (root, cfg) = require_project(&cwd)?;
            let label = label.unwrap_or_else(|| "Checkpoint".to_string());
            let m = create_checkpoint(&root, &cfg, &label)?;
            if cli.json {
                print_json(&m)?;
            } else {
                println!(
                    "[OK] Checkpoint saved: {}\n     Label: {}\n     Files: {} captured ({} bytes, {} deduplicated), {} excluded",
                    m.id, m.label, m.files.len(), m.total_bytes, m.deduplicated_files, m.excluded_count
                );
            }
        }
        Commands::History => {
            let (root, _cfg) = require_project(&cwd)?;
            let list = list_checkpoints(&root)?;
            if cli.json {
                print_json(&list)?;
            } else if list.is_empty() {
                println!(
                    "No checkpoints yet.\nSave your current project with:\n  lifeline checkpoint \"My first safe point\""
                );
            } else {
                for m in list {
                    println!(
                        "{}  {}  ({} files, {} bytes)",
                        m.id,
                        m.label,
                        m.files.len(),
                        m.total_bytes
                    );
                }
            }
        }
        Commands::Show { checkpoint } => {
            let (root, _cfg) = require_project(&cwd)?;
            let m = resolve_checkpoint(&root, &checkpoint)?;
            if cli.json {
                print_json(&m)?;
            } else {
                println!(
                    "Checkpoint: {}\nLabel:      {}\nFiles:      {}\nBytes:      {}\nExcluded:   {}\nConsistency:{:?}",
                    m.id, m.label, m.files.len(), m.total_bytes, m.excluded_count, m.consistency
                );
            }
        }
        Commands::Diff { from, to } => {
            let (root, cfg) = require_project(&cwd)?;
            let report = match (from, to) {
                (Some(a), Some(b)) => {
                    let ma = resolve_checkpoint(&root, &a)?;
                    let mb = resolve_checkpoint(&root, &b)?;
                    diff_manifests(&ma, &mb)
                }
                (Some(a), None) => {
                    let ma = resolve_checkpoint(&root, &a)?;
                    diff_working_tree(&root, &cfg, &ma)?
                }
                (None, None) => {
                    let all = list_checkpoints(&root)?;
                    let latest = all.last().ok_or_else(|| {
                        LifelineError::InvalidInput("no checkpoints exist yet".to_string())
                    })?;
                    diff_working_tree(&root, &cfg, latest)?
                }
                (None, Some(_)) => {
                    return Err(LifelineError::InvalidInput(
                        "unexpected target without base checkpoint".to_string(),
                    ));
                }
            };
            if cli.json {
                print_json(&report)?;
            } else if report.entries.is_empty() {
                println!("No differences between {} and {}.", report.from, report.to);
            } else {
                for e in &report.entries {
                    println!("{:?}  {}  ({})", e.kind, e.path, e.detail);
                }
            }
        }
        Commands::Verify { checkpoint } => {
            let (root, _cfg) = require_project(&cwd)?;
            let m = verify_checkpoint(&root, &checkpoint)?;
            if cli.json {
                print_json(&m)?;
            } else {
                println!(
                    "[OK] Checkpoint {} verified ({} files, all SHA-256 digests valid).",
                    m.id,
                    m.files.len()
                );
            }
        }
        Commands::Restore {
            checkpoint,
            dry_run,
            paths,
        } => {
            let (root, cfg) = require_project(&cwd)?;
            if dry_run {
                let target = verify_checkpoint(&root, &checkpoint)?;
                let plan = plan_restore(&root, &target, &paths)?;
                if cli.json {
                    print_json(&plan)?;
                } else {
                    println!(
                        "[INFO] Dry run for checkpoint {} (\"{}\")\n  Create: {}\n  Replace: {}\n  Unchanged: {}\n  Note: Newly created files are preserved by default.",
                        plan.checkpoint_id, plan.label, plan.create_count, plan.replace_count, plan.unchanged_count
                    );
                }
            } else {
                let (plan, journal) = apply_restore(&root, &cfg, &checkpoint, &paths)?;
                if cli.json {
                    print_json(&journal)?;
                } else {
                    println!(
                        "[OK] Restored checkpoint {} (\"{}\")\n     Files written: {}\n     Recovery checkpoint: {}\n     Note: Newly created files were preserved by default.",
                        journal.target_checkpoint, plan.label, journal.restored_files, journal.recovery_checkpoint
                    );
                }
            }
        }
        Commands::Undo => {
            let (root, cfg) = require_project(&cwd)?;
            let (_plan, journal) = undo_last_restore(&root, &cfg)?;
            if cli.json {
                print_json(&journal)?;
            } else {
                println!(
                    "[OK] Undid previous restore using recovery checkpoint {}.\n     Files written: {}",
                    journal.target_checkpoint, journal.restored_files
                );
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
