use clap::Parser;
use lifeline_cli::capabilities::probe_all;
use lifeline_cli::cli::{Cli, Commands};
use lifeline_cli::config::Config;
use lifeline_cli::error::LifelineError;
use lifeline_cli::output::{render_doctor, render_init, render_status};
use lifeline_cli::policy::{all_profiles, resolve_policy};
use lifeline_cli::project::{discover_project_root, init_project, load_status, LIFELINE_DIR};
use lifeline_cli::restore::{apply_restore, plan_restore, undo_last_restore};
use lifeline_cli::security::{enforce_or_fail_closed, read_audit_events};
use lifeline_cli::session::{list_sessions, resolve_session, run_command_session};
use lifeline_cli::snapshot::{
    create_checkpoint, diff_manifests, diff_working_tree, list_checkpoints, resolve_checkpoint,
    verify_checkpoint,
};
use lifeline_cli::storage_mgmt::{compute_storage_report, run_gc};
use lifeline_cli::tui::theme::ThemeKind;
use lifeline_cli::tui::{render_snapshot, run_dashboard, Screen};
use lifeline_cli::workspace::{
    apply_accept, compare_workspace, create_workspace, discard_workspace, list_workspaces,
    plan_accept,
};
use serde::Serialize;
use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

fn print_json<T: Serialize>(value: &T) -> Result<(), LifelineError> {
    let json = serde_json::to_string_pretty(value)
        .map_err(|e| LifelineError::Internal(format!("failed to serialize JSON: {e}")))?;
    println!("{json}");
    Ok(())
}

fn require_project(cwd: &Path) -> Result<(PathBuf, Config), LifelineError> {
    let root = discover_project_root(cwd).ok_or(LifelineError::NotInitialized)?;
    lifeline_cli::store::check_layout(&root)?;
    let cfg = Config::load_from_path(&root.join(LIFELINE_DIR).join("config.toml"))?;
    Ok((root, cfg))
}

fn run() -> Result<Option<i32>, LifelineError> {
    let cli = Cli::try_parse().unwrap_or_else(|err| {
        if err.use_stderr() && env::args_os().any(|a| a == "--json") {
            let _ = print_json(&LifelineError::InvalidInput(err.to_string()).to_json());
            std::process::exit(2)
        }
        err.exit()
    });
    let cwd = env::current_dir()
        .map_err(|e| LifelineError::from_io("failed to determine current directory", e))?;

    let _mutation = if matches!(
        &cli.command,
        Commands::Restore { dry_run: false, .. }
            | Commands::Undo
            | Commands::Accept { dry_run: false, .. }
            | Commands::Discard { dry_run: false, .. }
            | Commands::Fork { .. }
    ) {
        let (root, _) = require_project(&cwd)?;
        Some(lifeline_cli::store::writer_lock(&root, "mutation.lock")?)
    } else {
        None
    };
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
                let plan = plan_restore(&root, &cfg, &target, &paths)?;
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
        Commands::Run {
            profile,
            executable,
            args,
        } => {
            let (root, cfg) = require_project(&cwd)?;
            let policy = resolve_policy(&root, profile.as_deref())?;
            enforce_or_fail_closed(&root, &policy)?;
            let rec = run_command_session(&root, &cfg, &executable, &args, cli.json)?;
            if cli.json {
                print_json(&rec)?;
            } else {
                eprintln!(
                    "\nSession finished ({})\n  Duration:       {} ms\n  Start cp:       {}\n  Final cp:       {}\n  Files added:    {}\n  Files modified: {}\n  Files deleted:  {}\n  See session:    lifeline session {}",
                    rec.id,
                    rec.duration_ms,
                    rec.initial_checkpoint,
                    rec.final_checkpoint.as_deref().unwrap_or("none"),
                    rec.files_added,
                    rec.files_modified,
                    rec.files_deleted,
                    rec.id
                );
            }
            if rec.final_checkpoint.is_none() {
                eprintln!(
                    "Final checkpoint failed: {}",
                    rec.error.as_deref().unwrap_or("unknown error")
                );
                return Ok(Some(rec.exit_code.filter(|c| *c != 0).unwrap_or(8)));
            }
            return Ok(Some(rec.exit_code.unwrap_or(1)));
        }
        Commands::Policy { action, profile } => {
            let (root, _cfg) = require_project(&cwd)?;
            match action.as_str() {
                "profiles" => {
                    let list = all_profiles();
                    if cli.json {
                        print_json(&list)?;
                    } else {
                        for p in list {
                            println!(
                                "{:<15}  writes={}  network={:?}  enforce={}",
                                p.profile.as_str(),
                                p.project_write,
                                p.network,
                                p.require_enforcement
                            );
                        }
                    }
                }
                "show" | "explain" | "validate" => {
                    let p = resolve_policy(&root, profile.as_deref())?;
                    if cli.json {
                        print_json(&p)?;
                    } else {
                        println!("{}", p.explain());
                    }
                }
                other => {
                    return Err(LifelineError::InvalidInput(format!(
                        "unknown policy action '{other}' (expected: show, profiles, validate, explain)"
                    )));
                }
            }
        }
        Commands::Audit => {
            let (root, _cfg) = require_project(&cwd)?;
            let events = read_audit_events(&root)?;
            if cli.json {
                print_json(&events)?;
            } else if events.is_empty() {
                println!("No audit events recorded yet.");
            } else {
                for ev in events {
                    println!(
                        "{}  {}  profile={}  enforced={}  {}",
                        ev.timestamp_unix, ev.event, ev.profile, ev.enforced, ev.detail
                    );
                }
            }
        }
        Commands::Fork { name, from } => {
            let (root, cfg) = require_project(&cwd)?;
            let ws = create_workspace(&root, &cfg, &name, from.as_deref())?;
            if cli.json {
                print_json(&ws)?;
            } else {
                println!(
                    "[OK] Experiment '{}' created\n     Path:     {}\n     Baseline: {}\n     Note:     {}",
                    ws.name,
                    ws.path.display(),
                    ws.baseline_checkpoint,
                    ws.protection
                );
            }
        }
        Commands::Forks => {
            let (root, _cfg) = require_project(&cwd)?;
            let list = list_workspaces(&root)?;
            if cli.json {
                print_json(&list)?;
            } else if list.is_empty() {
                println!("No experiments yet.\nCreate one with:\n  lifeline fork <name>");
            } else {
                for ws in list {
                    println!(
                        "{}  ({:?}, baseline={}, path={})",
                        ws.name,
                        ws.status,
                        ws.baseline_checkpoint,
                        ws.path.display()
                    );
                }
            }
        }
        Commands::Compare { names } => {
            let (root, cfg) = require_project(&cwd)?;
            let targets = if names.is_empty() {
                list_workspaces(&root)?
                    .into_iter()
                    .filter(|w| w.status != lifeline_cli::workspace::WorkspaceStatus::Discarded)
                    .map(|w| w.name)
                    .collect()
            } else {
                names
            };
            let mut comps = Vec::new();
            for n in &targets {
                comps.push(compare_workspace(&root, &cfg, n)?);
            }
            if cli.json {
                print_json(&comps)?;
            } else if comps.is_empty() {
                println!("No experiments to compare.");
            } else {
                for c in comps {
                    println!(
                        "{}  (baseline={}): +{} added, ~{} modified, -{} deleted",
                        c.name, c.baseline_checkpoint, c.added, c.modified, c.deleted
                    );
                }
            }
        }
        Commands::Accept {
            workspace,
            dry_run,
            paths,
        } => {
            let (root, cfg) = require_project(&cwd)?;
            if dry_run {
                let plan = plan_accept(&root, &cfg, &workspace, &paths)?;
                if cli.json {
                    print_json(&plan)?;
                } else {
                    println!(
                        "[INFO] Accept dry run for '{}' (baseline={})\n  Create: {}\n  Replace: {}\n  Preserve original: {}\n  Unchanged: {}\n  Conflicts: {}",
                        plan.workspace,
                        plan.baseline_checkpoint,
                        plan.create_count,
                        plan.replace_count,
                        plan.preserve_original_count,
                        plan.unchanged_count,
                        plan.conflict_count
                    );
                }
            } else {
                let (plan, recovery_id) = apply_accept(&root, &cfg, &workspace, &paths)?;
                if cli.json {
                    print_json(&serde_json::json!({
                        "plan": plan,
                        "recovery_checkpoint": recovery_id
                    }))?;
                } else {
                    println!(
                        "[OK] Accepted '{}' ({} created, {} replaced, {} original changes preserved)\n     Recovery checkpoint: {}",
                        plan.workspace,
                        plan.create_count,
                        plan.replace_count,
                        plan.preserve_original_count,
                        recovery_id
                    );
                }
            }
        }
        Commands::Discard { workspace, dry_run } => {
            let (root, _cfg) = require_project(&cwd)?;
            let ws = discard_workspace(&root, &workspace, dry_run)?;
            if cli.json {
                print_json(&ws)?;
            } else if dry_run {
                println!(
                    "[INFO] Dry run: would remove workspace '{}' at {} (baseline {} preserved).",
                    ws.name,
                    ws.path.display(),
                    ws.baseline_checkpoint
                );
            } else {
                println!(
                    "[OK] Discarded workspace '{}' (baseline checkpoint {} preserved).",
                    ws.name, ws.baseline_checkpoint
                );
            }
        }
        Commands::Ui { snapshot, theme } => {
            let kind = if cli.no_color || env::var_os("NO_COLOR").is_some() {
                ThemeKind::Monochrome
            } else {
                match theme.as_str() {
                    "light" => ThemeKind::Light,
                    "mono" | "monochrome" => ThemeKind::Monochrome,
                    _ => ThemeKind::Dark,
                }
            };
            if snapshot || cli.json {
                let text = render_snapshot(&cwd, 80, 24, kind, Screen::Overview)?;
                if cli.json {
                    print_json(&serde_json::json!({"snapshot":text}))?;
                } else {
                    print!("{text}");
                }
            } else {
                run_dashboard(
                    &cwd,
                    kind,
                    cli.no_color || env::var_os("NO_COLOR").is_some(),
                )?;
            }
        }
        Commands::Sessions => {
            let (root, _cfg) = require_project(&cwd)?;
            let list = list_sessions(&root)?;
            if cli.json {
                print_json(&list)?;
            } else if list.is_empty() {
                println!("No sessions yet.\nRun a command with:\n  lifeline run <executable>");
            } else {
                for s in list {
                    println!(
                        "{}  {}  ({:?}, {} ms, +{}/~{}/-{})",
                        s.id,
                        s.executable,
                        s.status,
                        s.duration_ms,
                        s.files_added,
                        s.files_modified,
                        s.files_deleted
                    );
                }
            }
        }
        Commands::Session { id } => {
            let (root, _cfg) = require_project(&cwd)?;
            let s = resolve_session(&root, &id)?;
            if s.final_checkpoint.is_none() && !cli.json {
                eprintln!("No final checkpoint recorded. The child may still be running. Check for active writers before inspecting the starting checkpoint with lifeline diff {}",s.initial_checkpoint);
            }
            if cli.json {
                print_json(&s)?;
            } else {
                println!(
                    "Session:        {}\nExecutable:     {}\nStatus:         {:?}\nDuration:       {} ms\nStart cp:       {}\nFinal cp:       {}\nObserved delta: +{} added, ~{} modified, -{} deleted\nProtection:     {}",
                    s.id,
                    s.executable,
                    s.status,
                    s.duration_ms,
                    s.initial_checkpoint,
                    s.final_checkpoint.as_deref().unwrap_or("none"),
                    s.files_added,
                    s.files_modified,
                    s.files_deleted,
                    s.protection
                );
            }
        }
        Commands::Storage => {
            let (root, _cfg) = require_project(&cwd)?;
            let report = compute_storage_report(&root)?;
            if cli.json {
                print_json(&report)?;
            } else {
                println!(
                    "Storage summary\n  Checkpoints:      {}\n  Sessions:         {}\n  Logical bytes:    {}\n  Physical blobs:   {} ({} bytes)\n  Dedup savings:    {} bytes\n  Orphaned blobs:   {}\n  Manifest bytes:   {}\n  Journal bytes:    {}",
                    report.checkpoint_count,
                    report.session_count,
                    report.logical_bytes,
                    report.blob_count,
                    report.physical_blob_bytes,
                    report.deduplicated_savings_bytes,
                    report.orphaned_blob_count,
                    report.manifest_bytes,
                    report.journal_bytes
                );
            }
        }
        Commands::Gc { apply } => {
            let (root, _cfg) = require_project(&cwd)?;
            let report = run_gc(&root, apply)?;
            if cli.json {
                print_json(&report)?;
            } else if apply {
                println!(
                    "[OK] GC complete: deleted {} orphaned blob(s), reclaimed {} bytes ({} referenced blobs kept).",
                    report.deleted_blobs, report.reclaimed_bytes, report.referenced_blobs
                );
            } else {
                println!(
                    "[INFO] GC dry run: {} orphaned blob(s) eligible ({} bytes). Re-run with --apply to remove.",
                    report.orphaned_blobs, report.reclaimed_bytes
                );
            }
        }
        Commands::Watch {
            interval,
            max_ticks,
        } => {
            let (root, cfg) = require_project(&cwd)?;
            let secs = interval.max(1);
            let mut last = list_checkpoints(&root)?.pop();
            let mut ticks = 0u64;
            loop {
                if max_ticks > 0 && ticks >= max_ticks {
                    break;
                }
                let changed = match &last {
                    None => true,
                    Some(prev) => !diff_working_tree(&root, &cfg, prev)?.entries.is_empty(),
                };
                if changed {
                    let cp = create_checkpoint(&root, &cfg, "watch: automatic checkpoint")?;
                    if cli.json {
                        println!("{}", serde_json::json!({"checkpoint":cp.id}));
                    } else {
                        println!("[OK] Watch checkpoint saved: {}", cp.id);
                    }
                    last = Some(cp);
                }
                ticks += 1;
                if max_ticks > 0 && ticks >= max_ticks {
                    break;
                }
                thread::sleep(Duration::from_secs(secs));
            }
        }
    }

    Ok(None)
}

fn main() -> ExitCode {
    match run() {
        Ok(Some(code)) => ExitCode::from(code as u8),
        Ok(None) => ExitCode::SUCCESS,
        Err(err) => {
            let wants_json = env::args_os().any(|a| a == "--json");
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
