# Lifeline

> Code fearlessly. Break nothing permanently.

**Lifeline** is a local-first, open-source recovery and experimentation toolkit for AI-assisted software development (and ordinary terminal workflows).

**Status:** Release candidate (`0.1.0-dev`). Not yet published to public package registries.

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
- `lifeline run [--profile <name>] <executable> [args...]` — Wrap any command with mandatory pre/post checkpoints (no shell, preserves exit code, never persists env vars or args).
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

See [docs/development/capability-matrix.md](docs/development/capability-matrix.md) for the full verified capability inventory.

## License

MIT — Copyright (c) 2026 Abhinav Sharma.
