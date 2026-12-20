# Development Roadmap

Historical milestone plan. See capability-matrix.md for shipped behavior.

## Milestone 1: Foundation & Engineering Contracts *(Current)*
- **Deliverables:** Repository structure, competitive & naming research, product/CLI/security/architecture/design docs, governance files, cross-platform CI workflow, Rust CLI (`--help`, `--version`, `doctor`, `init`, `status`), versioned config, structured errors, JSON output, permanent tests.
- **Exit Gate:** Independent review before first commit.

## Milestone 2: Content-Addressed Snapshots & Safe Restoration *(Target: `v0.1.0`)*
- **Deliverables:** Blob store (sharded content-addressed hashing), immutable manifests, default secret/cache exclusion engine, `checkpoint`, `history`, `diff`, `undo`, and conservative conflict-checked `restore` (`--dry-run`, automatic safety checkpoint, symlink escape protection).
- **Acceptance:** Zero destructive Git commands; interrupted checkpoint cannot publish corrupt state; full round-trip tests with Unicode, spaces, binaries, permissions, symlinks, and conflicts.

## Milestone 3: Automatic Checkpoints & Session History
- **Deliverables:** `watch` (filesystem notifications), session identity, `inspect`, and retention/`gc`.

## Milestone 4: Agent Execution & OS Protection Backends
- **Deliverables:** Generic argv-based `run`, signal forwarding, exit-code propagation, Landlock/Bubblewrap Linux backend with runtime ABI probing, fail-closed `--isolate`, `policy`, `audit`.

## Milestone 5: Alternate Timelines
- **Deliverables:** `fork`, `compare`, `accept`, `discard` built on Git worktrees (with explicit uncommitted-state handling), never misrepresented as OS sandboxing.

## Milestone 6: Interactive Terminal UI
- **Deliverables:** Optional `ratatui`/`crossterm` interactive timeline, diff, and restoration preview honoring `NO_COLOR` and narrow terminals.

## Milestone 7–9: Packaging, Docs, Website & Public Release
- **Deliverables:** Cross-platform release binaries, performance benchmarks, security audit, website/docs, and resolution of the `crates.io` `lifeline` crate naming collision.
