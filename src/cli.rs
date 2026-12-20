use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "lifeline",
    version,
    about = "Code fearlessly. Break nothing permanently. (Milestone 1 foundation)"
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
}
