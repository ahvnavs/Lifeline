# Recovery Contract & Storage Architecture

**Status:** Architectural contract (Milestone 1). Snapshot capture and destructive restoration are **not** implemented yet and await independent review of this contract.

---

## 1. Recovery Contract

A Lifeline checkpoint captures the **supported local project files** inside the validated project root at a point in time, excluding configured ignore patterns and Lifeline's own `.lifeline/` directory.

| Item Type | Planned Status | Notes |
| --- | --- | --- |
| Tracked, modified, untracked, deleted files | **Supported** | Captured independently of Git commits. |
| Empty files & binary files | **Supported** | Stored verbatim by content digest. |
| Unicode paths, spaces, nested directories | **Supported** | Stored as normalized UTF-8 relative paths where representable; non-UTF-8 paths handled explicitly or rejected with clear warnings. |
| Executable permissions (Unix `+x`) | **Supported (Unix)** / Platform-dependent | Recorded in manifest mode field. |
| Empty directories | **Supported** | Recorded as directory entries in manifest. |
| Symbolic links | **Recorded as link target, never followed outward** | Restoration refuses symlinks escaping the project root. |
| File renames | **Represented as delete + add** | Content deduplication preserves blob storage efficiency. |
| Hard links | **Unsupported (captured as independent entries)** | Link topology is not guaranteed to be preserved. |
| Git submodules & nested repos | **Excluded by default** | Must be opted in explicitly; never silently mutated. |
| Ignored/generated/cache files (`node_modules/`, `target/`, etc.) | **Excluded by default** | Configurable via `config.toml`. |
| Sensitive files (`.env`, private keys, credentials) | **Excluded by default (best-effort)** | Filename patterns cannot detect secrets embedded inside ordinary source files. |
| Large files (above configured threshold) | **Excluded or warned by policy** | Prevents runaway local disk usage. |
| Files modified during snapshot | **Detected via stat/digest re-check** | Marked or retried; never silently published as consistent if changed mid-read. |

**Git Preservation Rule:** Lifeline must **never** invoke `git reset --hard`, `git clean -fd`, or `git checkout -- .` as recovery shortcuts. Existing Git history, branches, staged changes, and uncommitted work remain untouched unless the user explicitly runs an operation targeting them.

---

## 2. Content-Addressed Snapshot Storage

**Chosen design:** Hybrid independent content-addressed blob store + immutable JSON manifests + lightweight metadata index (SQLite planned for Milestone 2/3 when query volume justifies adding `rusqlite`).

### Directory Layout (`.lifeline/`)

```text
.lifeline/
├── config.toml          # Versioned user configuration (schema_version = 1)
├── state.json           # Project metadata (project_id, schema_version, created_at)
├── store/
│   └── blobs/           # (Milestone 2+) Content-addressed blobs (sharded by digest prefix)
├── manifests/           # (Milestone 2+) Immutable checkpoint manifests
└── tmp/                 # (Milestone 2+) Staging area for atomic writes before rename
```

### Integrity & Atomicity

- **Blobs & manifests:** Write to `.lifeline/tmp/<uuid>`, `fsync` file, rename into final path, and `fsync` parent directory where supported.
- **Interrupted checkpoints:** A checkpoint is only visible after its manifest is atomically renamed into `manifests/`. Partial files in `tmp/` are ignored and cleaned by future `gc`.
- **Crash windows:** Multi-file operations across a working tree are **not** globally atomic on POSIX/Windows filesystems. Lifeline explicitly documents this rather than claiming transactional multi-file atomicity.

---

## 3. Safe Restoration Architecture (Planned Milestone 2)

```text
1. Inspect target checkpoint manifest & verify integrity
2. Compare checkpoint against current working tree
3. Detect conflicts & newly created files
4. Create an automatic safety recovery checkpoint of current state
5. Generate human-readable restoration plan (and --dry-run preview)
6. Obtain confirmation when overwriting or deleting
7. Apply changes strictly within validated project root (no escaping symlinks)
8. Verify resulting file digests & modes
9. Record restoration outcome
```

---

## 4. Alternate Timelines & Agent Execution (Planned Milestones 4–5)

- **Alternate timelines (`fork`, `compare`, `accept`, `discard`):** Prefer Git worktrees when in a Git repo (plus optional overlay/copy of uncommitted starting state), clearly labeled as *workspace isolation* rather than OS security sandboxing. Acceptance is always explicit and conflict-checked.
- **Agent execution (`run`):** Generic argv-based subprocess runner with session ID, exit-code propagation, signal forwarding, and optional provider-specific adapters. Does not capture terminal keystrokes, shell history, or private AI conversations.
