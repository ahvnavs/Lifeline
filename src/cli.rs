use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "lifeline",
    version,
    about = "Code fearlessly. Break nothing permanently."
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
}
