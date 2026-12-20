use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "lifeline",
    version,
    about = "Checkpoint and recover supported project files."
)]
pub struct Cli {
    /// Emit machine-readable JSON on stdout.
    #[arg(long, global = true)]
    pub json: bool,

    /// Disable colored output (also honors NO_COLOR).
    #[arg(long, global = true)]
    pub no_color: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Inspect platform, Git, storage, isolation, and agent capabilities.
    Doctor,
    /// Safely initialize Lifeline metadata in the current directory.
    Init,
    /// Show Lifeline initialization status and project metadata.
    Status,
    /// Save a content-addressed checkpoint of supported project files.
    Checkpoint {
        /// Optional human-readable label for this checkpoint.
        label: Option<String>,
    },
    /// List saved checkpoints in chronological order.
    History,
    /// Show details of a saved checkpoint.
    Show {
        /// Checkpoint identifier or unambiguous prefix.
        checkpoint: String,
    },
    /// Compare checkpoints or compare a checkpoint to the working tree.
    Diff {
        /// Base checkpoint ID (defaults to latest checkpoint).
        from: Option<String>,
        /// Target checkpoint ID (defaults to current working tree).
        to: Option<String>,
    },
    /// Verify manifest and blob integrity for a saved checkpoint.
    Verify {
        /// Checkpoint identifier or unambiguous prefix.
        checkpoint: String,
    },
    /// Conservatively restore files from a checkpoint (preserves new files by default).
    Restore {
        /// Checkpoint identifier or unambiguous prefix.
        checkpoint: String,
        /// Preview the restoration plan without modifying any files.
        #[arg(long)]
        dry_run: bool,
        /// Restore only specific project-relative paths.
        #[arg(long = "path")]
        paths: Vec<String>,
    },
    /// Undo the most recent restoration using its automatic recovery checkpoint.
    Undo,
    /// Run a coding agent or command with automatic before/after checkpoints.
    Run {
        /// Security profile (recovery-only, guarded, offline, read-only).
        #[arg(long)]
        profile: Option<String>,
        /// Executable to run (e.g. codex, claude, gemini, agy, or any command).
        executable: String,
        /// Arguments passed verbatim to the executable (no shell interpolation).
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Inspect and validate security policies and built-in profiles.
    Policy {
        /// Action: show, profiles, validate, or explain.
        #[arg(default_value = "show")]
        action: String,
        /// Optional profile name for show/explain.
        #[arg(long)]
        profile: Option<String>,
    },
    /// View local security audit events.
    Audit,
    /// Create an independent experimental workspace from a verified baseline.
    Fork {
        /// Name of the experimental workspace (ASCII letters, digits, '-', '_').
        name: String,
        /// Optional baseline checkpoint identifier (defaults to a fresh checkpoint).
        #[arg(long)]
        from: Option<String>,
    },
    /// List all experimental workspaces.
    Forks,
    /// Compare experimental workspaces against their baselines.
    Compare {
        /// Optional workspace name(s) to compare (defaults to all).
        names: Vec<String>,
    },
    /// Conservatively accept non-conflicting changes from an experiment into the original project.
    Accept {
        /// Experimental workspace name.
        workspace: String,
        /// Preview the three-way acceptance plan without modifying files.
        #[arg(long)]
        dry_run: bool,
        /// Accept only specific project-relative paths.
        #[arg(long = "path")]
        paths: Vec<String>,
    },
    /// Remove an experimental workspace without deleting the original project or checkpoints.
    Discard {
        /// Experimental workspace name.
        workspace: String,
        /// Preview what would be discarded without deleting anything.
        #[arg(long)]
        dry_run: bool,
    },
    /// Open the interactive Lifeline terminal dashboard.
    Ui {
        /// Render a non-interactive plain-text snapshot and exit.
        #[arg(long)]
        snapshot: bool,
        /// Theme: dark, light, or mono.
        #[arg(long, default_value = "dark", value_parser=["dark","light","mono","monochrome"])]
        theme: String,
    },
    /// List recorded sessions in chronological order.
    Sessions,
    /// Inspect a recorded session by identifier or unambiguous prefix.
    Session {
        /// Session identifier or prefix.
        id: String,
    },
    /// Show storage accounting (logical bytes, physical blobs, deduplication, orphans).
    Storage,
    /// Identify or remove unreferenced orphaned blobs (dry-run by default).
    Gc {
        /// Actually delete eligible unreferenced orphaned blobs.
        #[arg(long)]
        apply: bool,
    },
    /// Periodically watch the project and save automatic checkpoints on changes.
    Watch {
        /// Polling interval in seconds (minimum 1).
        #[arg(long, default_value_t = 5)]
        interval: u64,
        /// Maximum number of watch checks before exiting (0 = run until Ctrl+C).
        #[arg(long, default_value_t = 0)]
        max_ticks: u64,
    },
}
