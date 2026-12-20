# Architecture Overview

## 1. Modular Monolith Design

Lifeline is structured as a single Rust binary crate with clean internal module boundaries so it remains simple to build, audit, and maintain:

- `cli`: `clap` argument parsing, global flags (`--json`, `--no-color`), and command dispatch.
- `error`: Structured error categories (`LifelineError`), user-facing remediation hints, and deterministic exit codes (`0`–`8`).
- `config`: Versioned TOML configuration (`schema_version = 1`), strict validation (`deny_unknown_fields`), and safe default exclusions.
- `project`: Managed project discovery, safe `.lifeline/` initialization (idempotent, restrictive permissions on Unix), and status inspection.
- `capabilities`: Host capability probes (OS, arch, Git, isolation headers/binaries, agent executables, terminal traits) using the explicit 6-state model.
- `output`: Human-readable plain/colorless rendering and strict JSON rendering on `stdout`.

## 2. Technology Selection & Rationale

- **Rust (stable, MSRV 1.85+):** Memory safety, deterministic filesystem error handling, single native binary distribution, strong cross-platform support, and low memory overhead.
- **Minimal dependencies (Milestone 1):**
  - `clap` (derive) — battle-tested CLI parsing with accurate help/version output.
  - `serde` / `serde_json` / `toml` — strict, typed serialization and config validation.
  - `thiserror` — ergonomic, structured error types.
  - `tempfile` (dev-dependency) — isolated temporary directories for tests.
- **Deferred dependencies (not added prematurely):**
  - `rusqlite` (SQLite metadata index), `blake3`/`sha2` (content hashing), `walkdir`/`ignore` (traversal), `notify` (watching), `ratatui`/`crossterm` (TUI) — add only in the milestone that uses them.
- **Git strategy:** Prefer shelling out to the system `git` binary via structured argv calls rather than bundling `libgit2` (`git2`), avoiding heavy C build dependencies and matching the user's actual Git config and version.

## 3. Data Flow (Milestone 1)

```text
User CLI args
    │
    ▼
cli::Cli (clap)
    │
    ├── doctor  ──► capabilities::probe() ──► output::{human,json}
    ├── init    ──► project::init_project() ──► .lifeline/{config.toml,state.json,store/}
    └── status  ──► project::load_status() + capabilities::probe() ──► output::{human,json}
```

## 4. Future Extension Points

- **Milestone 2:** `snapshot`, `store`, `restore` modules for content-addressed blobs, immutable manifests, and conflict-checked restoration.
- **Milestone 3:** `watch` and `session` modules.
- **Milestone 4:** `runner`, `isolation`, and `agent` modules (generic subprocess execution + optional adapters).
- **Milestone 5:** `timeline` module (worktree/copy-based alternate timelines).
