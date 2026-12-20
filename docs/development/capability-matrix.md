# Lifeline Capability Matrix

**Version:** `0.1.0-dev`
**Last verified:** 2026-12-20

| Capability | CLI / UI Surface | Module | Status | Notes |
| --- | --- | --- | --- | --- |
| Project initialization | `lifeline init [--json]` | `src/project.rs` | `VERIFIED` | Idempotent, rejects symlinks (`F01`), atomic creation (`F02`), `0o700` on Unix. |
| Project status | `lifeline status [--json]` | `src/project.rs` | `VERIFIED` | Refuses unsafe/symlinked metadata. |
| Host capability doctor | `lifeline doctor [--json]` | `src/capabilities.rs` | `VERIFIED` | Probes OS, arch, WSL, Git, isolation headers/binaries, agent executables. |
| Checkpoint creation | `lifeline checkpoint [label]` | `src/snapshot.rs` | `VERIFIED` | SHA-256 streaming blobs, deduplication, `subsec_nanos` ID uniqueness, always excludes `.lifeline/` and `.git/`. |
| Checkpoint history & show | `lifeline history`, `lifeline show <id>` | `src/snapshot.rs` | `VERIFIED` | Unambiguous prefix resolution. |
| Diff engine | `lifeline diff [from] [to]` | `src/snapshot.rs` | `VERIFIED` | Checkpoint-to-checkpoint and checkpoint-to-working-tree. |
| Integrity verification | `lifeline verify <id>` | `src/store.rs` | `VERIFIED` | Re-hashes every referenced blob; detects corruption. |
| Safe restore & dry-run | `lifeline restore <id> [--dry-run] [--path ...]` | `src/restore.rs` | `VERIFIED` | Mandatory recovery checkpoint, pre-mutation journal, symlink-parent check, atomic new-inode replacement (hard-link safe). |
| Restoration undo | `lifeline undo` | `src/restore.rs` | `VERIFIED` | Restores recovery checkpoint and removes unmodified recreated files. |
| Session wrapper | `lifeline run [--profile ...] <exe> [args...]` | `src/session.rs` | `VERIFIED` | Direct exec (no shell), inherited streams, pre/post checkpoints, exit-code propagation, no env/arg persistence. |
| Session inspection | `lifeline sessions`, `lifeline session <id>` | `src/session.rs` | `VERIFIED` | Chronological list & JSON inspection. |
| Standalone watch | `lifeline watch [--interval N] [--max-ticks M]` | `src/main.rs` | `VERIFIED` | Polling watcher skipping unchanged state. |
| Storage accounting & GC | `lifeline storage`, `lifeline gc [--apply]` | `src/storage_mgmt.rs` | `VERIFIED` | Dry-run by default; mark-and-sweep removes only unreferenced blobs. |
| Security policy engine | `lifeline policy [show|profiles|validate|explain]` | `src/policy.rs` | `VERIFIED` | 4 profiles (`recovery-only`, `guarded`, `offline`, `read-only`), SHA-256 digest, invariant validation. |
| Security audit log | `lifeline audit` | `src/security.rs` | `VERIFIED` | Append-only `.lifeline/store/audit.jsonl`, privacy-preserving. |
| Fail-closed enforcement | `lifeline run --profile guarded\|offline\|read-only` | `src/security.rs` | `VERIFIED` | Exits `4` (`UnsupportedCapability`) without launching child. |
| OS sandbox enforcement | Bubblewrap / Landlock runtime | — | `UNSUPPORTED` | Not active on this host; planned post-`v0.1.0`. |
| Experimental workspaces | `lifeline fork <name>`, `lifeline forks` | `src/workspace.rs` | `VERIFIED` | Independent copies under `.lifeline/workspaces/<name>`; NOT a security sandbox. |
| Workspace comparison | `lifeline compare [names...]` | `src/workspace.rs` | `VERIFIED` | Compares against baseline (`+added`, `~modified`, `-deleted`). |
| Three-way acceptance | `lifeline accept <name> [--dry-run] [--path ...]` | `src/workspace.rs` | `VERIFIED` | Preserves original-only edits, pauses on conflicts (exit `8`), mandatory recovery checkpoint, atomic replacement. |
| Workspace discard | `lifeline discard <name> [--dry-run]` | `src/workspace.rs` | `VERIFIED` | Boundary-checked removal; preserves original project and baseline checkpoints. |
| Interactive TUI dashboard | `lifeline ui [--snapshot] [--theme dark\|light\|mono]` | `src/tui/` | `VERIFIED` | 7 real-data screens, 3 themes, narrow-terminal guard, guaranteed terminal restoration. |
| Parallel race orchestrator | `lifeline race` | — | `NOT IMPLEMENTED` | Planned for a future milestone. |
| Workspace verify command | `lifeline fork verify` | — | `NOT IMPLEMENTED` | Planned for a future milestone. |
| Shell completions | `lifeline completions` | — | `NOT IMPLEMENTED` | Planned for a future milestone. |
