# Lifeline Capability Matrix

**Version:** `0.1.2`
**Last verified:** 2026-12-20

| Capability | CLI / UI Surface | Module | Status | Notes |
| --- | --- | --- | --- | --- |
| Project initialization | `lifeline init [--json]` | `src/project.rs` | `IMPLEMENTED` | Idempotent, rejects symlinks (`F01`), atomic creation (`F02`), `0o700` on Unix. |
| Project status | `lifeline status [--json]` | `src/project.rs` | `IMPLEMENTED` | Refuses unsafe/symlinked metadata. |
| Host capability doctor | `lifeline doctor [--json]` | `src/capabilities.rs` | `IMPLEMENTED` | Probes OS, arch, WSL, Git, isolation headers/binaries, agent executables. |
| Checkpoint creation | `lifeline checkpoint [label]` | `src/snapshot.rs` | `IMPLEMENTED` | SHA-256 streaming blobs, deduplication, `subsec_nanos` ID uniqueness, always excludes `.lifeline/` and `.git/`. |
| Checkpoint history & show | `lifeline history`, `lifeline show <id>` | `src/snapshot.rs` | `IMPLEMENTED` | Unambiguous prefix resolution. |
| Diff engine | `lifeline diff [from] [to]` | `src/snapshot.rs` | `IMPLEMENTED` | Checkpoint-to-checkpoint and checkpoint-to-working-tree. |
| Integrity verification | `lifeline verify <id>` | `src/store.rs` | `IMPLEMENTED` | Re-hashes every referenced blob; detects corruption. |
| Safe restore & dry-run | `lifeline restore <id> [--dry-run] [--path ...]` | `src/restore.rs` | `IMPLEMENTED` | Mandatory recovery checkpoint, pre-mutation journal, symlink-parent check, atomic new-inode replacement (hard-link safe). |
| Restoration undo | `lifeline undo` | `src/restore.rs` | `IMPLEMENTED` | Restores recovery checkpoint and removes unmodified recreated files. |
| Session wrapper | `lifeline run [--profile ...] <exe> [args...]` | `src/session.rs` | `IMPLEMENTED` | Direct exec (no shell), inherited streams outside JSON mode, pre/post checkpoints, exit-code propagation, no env/arg persistence. |
| Session inspection | `lifeline sessions`, `lifeline session <id>` | `src/session.rs` | `IMPLEMENTED` | Chronological list & JSON inspection. |
| Standalone watch | `lifeline watch [--interval N] [--max-ticks M]` | `src/main.rs` | `IMPLEMENTED` | Polling watcher skipping unchanged state. |
| Storage accounting & GC | `lifeline storage`, `lifeline gc [--apply]` | `src/storage_mgmt.rs` | `IMPLEMENTED` | Dry-run by default; mark-and-sweep removes only unreferenced blobs. |
| Security policy engine | `lifeline policy [show|profiles|validate|explain]` | `src/policy.rs` | `IMPLEMENTED` | 4 profiles (`recovery-only`, `guarded`, `offline`, `read-only`), SHA-256 digest, invariant validation. |
| Security audit log | `lifeline audit` | `src/security.rs` | `IMPLEMENTED` | Best-effort `.lifeline/store/audit.jsonl`, privacy-preserving. |
| Fail-closed enforcement | `lifeline run --profile guarded\|offline\|read-only` | `src/security.rs` | `IMPLEMENTED` | Exits `4` (`UnsupportedCapability`) without launching child. |
| OS sandbox enforcement | Bubblewrap / Landlock runtime | — | `UNSUPPORTED` | Not active on this host; planned post-`v0.1.0`. |
| Experimental workspaces | `lifeline fork <name>`, `lifeline forks` | `src/workspace.rs` | `IMPLEMENTED` | Independent copies under `.lifeline/workspaces/<name>`; NOT a security sandbox. |
| Workspace comparison | `lifeline compare [names...]` | `src/workspace.rs` | `IMPLEMENTED` | Compares against baseline (`+added`, `~modified`, `-deleted`). |
| Three-way acceptance | `lifeline accept <name> [--dry-run] [--path ...]` | `src/workspace.rs` | `IMPLEMENTED` | Preserves original-only edits, pauses on conflicts (exit `8`), mandatory recovery checkpoint, atomic replacement. |
| Workspace discard | `lifeline discard <name> [--dry-run]` | `src/workspace.rs` | `IMPLEMENTED` | Boundary-checked removal; preserves original project and baseline checkpoints. |
| Interactive TUI dashboard | `lifeline ui [--snapshot] [--theme dark\|light\|mono]` | `src/tui/` | `IMPLEMENTED` | 7 real-data screens, 3 themes, narrow-terminal guard, scoped cleanup on normal return and errors. |
| Parallel race orchestrator | `lifeline race` | — | `NOT IMPLEMENTED` | Planned for a future milestone. |
| Workspace verify command | `lifeline fork verify` | — | `NOT IMPLEMENTED` | Planned for a future milestone. |
| Shell completions | `lifeline completions` | — | `NOT IMPLEMENTED` | Planned for a future milestone. |
