# CLI Design

This document distinguishes **implemented commands (Milestone 1)** from **proposed future commands**.

## 1. Implemented Commands (Milestone 1)

| Command | Purpose | Machine-Readable Output |
| --- | --- | --- |
| `lifeline --help` | Accurate help listing only implemented commands. | Plain text |
| `lifeline --version` | Print Lifeline version. | Plain text |
| `lifeline doctor [--json]` | Report OS, arch, Git, storage, isolation capability probes, terminal capabilities, and detected agent executables. | `--json` |
| `lifeline init [--json]` | Safely and idempotently initialize `.lifeline/` metadata in the current directory without touching Git history or unrelated files. | `--json` |
| `lifeline status [--json]` | Report initialization state, metadata schema version, storage status, config summary, capabilities, and checkpoint/session counts. | `--json` |

Global flags:
- `--json`: Emit structured JSON on `stdout` with no decorative formatting or ANSI color.
- `--no-color`: Disable ANSI color output (also respects `NO_COLOR` environment variable and non-TTY stdout).

## 2. Exit Code Contract

| Exit Code | Category | Meaning |
| --- | --- | --- |
| `0` | Success | Operation completed normally. |
| `1` | Internal | Unexpected internal failure. |
| `2` | InvalidInput | Invalid CLI arguments or unknown command (standard `clap` convention). |
| `3` | NotInitialized | Command requires an initialized `.lifeline/` project. |
| `4` | UnsupportedCapability | Requested platform or isolation capability is unavailable. |
| `5` | ConfigError | Malformed or unsupported `config.toml` schema. |
| `6` | StorageError | Failed to create, read, or write local Lifeline storage. |
| `7` | PermissionError | OS permission denied accessing project or storage path. |
| `8` | IntegrityError | Corrupted metadata or failed integrity check. |

## 3. Proposed Future Commands (Not Yet Implemented)

These commands are **design targets**, not present in Milestone 1 help text:

- **Milestone 2 (Core Recovery):**
  - `lifeline checkpoint <message>`
  - `lifeline history`
  - `lifeline diff [<from>] [<to>]`
  - `lifeline undo`
  - `lifeline restore <checkpoint> [--dry-run] [--path <path>]`
- **Milestone 3 (Sessions & Watching):**
  - `lifeline watch`
  - `lifeline inspect <session|checkpoint>`
- **Milestone 4 (Execution & Policy):**
  - `lifeline run <command> [-- <args>...]`
  - `lifeline policy`
  - `lifeline audit`
- **Milestone 5 (Alternate Timelines):**
  - `lifeline fork <name>`
  - `lifeline compare`
  - `lifeline accept <name>`
  - `lifeline discard <name>`
- **Milestone 6+ (Maintenance):**
  - `lifeline gc`

## 4. Usability Principles

1. **Honesty over marketing:** Never advertise unimplemented commands in `--help`. Never report a detected capability as *active* enforcement.
2. **Beginner clarity:** Explain *what* happened, *why*, and *what to do next* in plain language.
3. **Engineer precision:** Provide stable `--json` output on `stdout` and keep diagnostics on `stderr`.
4. **No color dependency:** Every status indicator uses a clear text/symbol marker (`[OK]`, `[WARN]`, `[INFO]`, `[ERR]`, `[N/A]`).
