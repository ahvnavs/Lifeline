# Lifeline

> Save a checkpoint before a coding session.

**Lifeline** is a local-first, open-source recovery and experimentation toolkit for AI-assisted software development (and ordinary terminal workflows).

**Status:** See [published archives](https://github.com/ahvnavs/Lifeline/releases) for Linux x86_64, Apple Silicon and Windows x86_64.

## Implemented Commands

### Core & Recovery
- `lifeline init [--json]` — Safely initialize `.lifeline/` metadata (rejects symlinks, atomic creation).
- `lifeline status [--json]` — Show initialization, schema, storage, and capability status.
- `lifeline doctor [--json]` — Probe OS, arch, WSL, Git, isolation headers/binaries, and agent CLIs.
- `lifeline checkpoint [label] [--json]` — Save a SHA-256 content-addressed checkpoint.
- `lifeline history [--json]` / `lifeline show <id> [--json]` — List and inspect checkpoints.
- `lifeline diff [from] [to] [--json]` — Compare checkpoints or checkpoint vs. working tree.
- `lifeline verify <id> [--json]` — Re-hash and verify all blobs in a checkpoint.
- `lifeline restore <id> [--dry-run] [--path <rel>] [--json]` — Conservative restore (preserves new files, creates mandatory recovery checkpoint, atomic new-inode replacement).
- `lifeline undo [--json]` — Reverse the most recent restoration.

### Sessions, Watch & Storage
- `lifeline run [--profile <name>] <executable> [args...]` — Wrap any command with mandatory pre-checkpoint and attempted post-checkpoint (no shell, preserves exit code, never persists env vars or args).
- `lifeline sessions [--json]` / `lifeline session <id> [--json]` — Inspect recorded sessions.
- `lifeline watch [--interval <secs>] [--max-ticks <n>]` — Polling automatic checkpoint watcher.
- `lifeline storage [--json]` — Logical/physical bytes, deduplication savings, orphaned blobs.
- `lifeline gc [--apply] [--json]` — Dry-run by default; removes only unreferenced orphaned blobs.

### Experiments & Interactive UI
- `lifeline fork <name> [--from <checkpoint>] [--json]` — Create an independent workspace copy (NOT a security sandbox).
- `lifeline forks [--json]` — List experimental workspaces.
- `lifeline compare [names...] [--json]` — Compare workspaces against their baselines.
- `lifeline accept <name> [--dry-run] [--path <rel>] [--json]` — Three-way acceptance preserving original-only edits and pausing on conflicts.
- `lifeline discard <name> [--dry-run] [--json]` — Safely remove an experimental workspace (preserves original project and baseline checkpoint).
- `lifeline ui [--snapshot] [--theme dark|light|mono]` — 7-screen Ratatui interactive dashboard.

### Security Policy & Audit
- `lifeline policy [show|profiles|validate|explain] [--profile <name>] [--json]`
- `lifeline audit [--json]`

> **Honest security note:** Operating-system sandbox enforcement (`guarded`, `offline`, `read-only`) is **not currently active** on this host. Requesting those profiles **fails closed** with exit code `4` without executing the command.

## Building & Testing

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo build --locked --release
```

See [docs/development/capability-matrix.md](docs/development/capability-matrix.md) for the capability inventory.

## License

MIT — Copyright (c) 2026 Abhinav Sharma.

## First recovery

Build with current stable Rust using `cargo install --locked --path .` in this checkout.
In your own trusted project, add `.lifeline/` to your Git exclusions, review sensitive files, run
`lifeline init`, then `lifeline checkpoint working`. Save the printed ID.
After editing, replace ID in `lifeline diff ID`, `lifeline restore ID --dry-run`
and finally `lifeline restore ID`. Use `lifeline undo` to reverse the last completed restore.
Legacy journals lack selection data and require manual recovery from the printed backup ID.

Stop other writers first. Checkpoints are local plaintext copies of regular files.
Empty directories, symlinks and files over 50 MiB by default are skipped.
Git ignores do not apply. Review .lifeline/config.toml before capturing secrets.
File modes are reduced to executable status on Unix. New files survive restore.
Sessions run from the project root with your full privileges. In JSON mode child stdout
is discarded. A killed wrapper can leave a running record and no final checkpoint.
No profile currently provides OS isolation. External actions cannot be undone.

## User-local binary installation

Download [install.sh](scripts/install.sh) or [install.ps1](scripts/install.ps1) from the matching release tag and review it first. On Linux x86_64 or Apple Silicon use `LIFELINE_VERSION=v0.1.2 sh install.sh`. On Windows x86_64 use PowerShell 7 with `./install.ps1 -Version v0.1.2`. The installers verify the published SHA-256 and refuse existing binaries. For upgrades install into a fresh directory with LIFELINE_INSTALL_DIR or -InstallDir, test it and update PATH. Remove only the installed executable to uninstall. For Cargo installations use `cargo uninstall lifeline-cli`. Leave project metadata intact.

If a session still says running, confirm the child and its descendants have stopped independently. No PID check can establish this reliably. Copy the project and metadata before inspecting the starting checkpoint. See [recovery](docs/architecture/recovery-and-storage.md) and the [CLI contract](docs/product/cli-design.md).
