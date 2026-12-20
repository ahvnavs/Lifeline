# CLI contract for 0.1.2

Global --json requests a JSON value for commands and errors. Help and version remain text. Watch emits one JSON line per checkpoint and nothing on unchanged ticks. UI in JSON mode returns an overview snapshot. Place global flags before run to keep them separate from child arguments. --no-color and NO_COLOR select monochrome UI.

## Exit Code Contract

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

Run propagates child exits, including 128 plus signal on Unix. Check the session record to distinguish a child failure from a wrapper error.

## Generated command inventory

```text
Checkpoint and recover supported project files.

Usage: lifeline [OPTIONS] <COMMAND>

Commands:
  doctor      Inspect platform, Git, storage, isolation, and agent capabilities
  init        Safely initialize Lifeline metadata in the current directory
  status      Show Lifeline initialization status and project metadata
  checkpoint  Save a content-addressed checkpoint of supported project files
  history     List saved checkpoints in chronological order
  show        Show details of a saved checkpoint
  diff        Compare checkpoints or compare a checkpoint to the working tree
  verify      Verify manifest and blob integrity for a saved checkpoint
  restore     Conservatively restore files from a checkpoint (preserves new files by default)
  undo        Undo the most recent restoration using its automatic recovery checkpoint
  run         Run a coding agent or command with automatic before/after checkpoints
  policy      Inspect and validate security policies and built-in profiles
  audit       View local security audit events
  fork        Create an independent experimental workspace from a verified baseline
  forks       List all experimental workspaces
  compare     Compare experimental workspaces against their baselines
  accept      Conservatively accept non-conflicting changes from an experiment into the original project
  discard     Remove an experimental workspace without deleting the original project or checkpoints
  ui          Open the interactive Lifeline terminal dashboard
  sessions    List recorded sessions in chronological order
  session     Inspect a recorded session by identifier or unambiguous prefix
  storage     Show storage accounting (logical bytes, physical blobs, deduplication, orphans)
  gc          Identify or remove unreferenced orphaned blobs (dry-run by default)
  watch       Periodically watch the project and save automatic checkpoints on changes
  help        Print this message or the help of the given subcommand(s)

Options:
      --json      Emit machine-readable JSON on stdout
      --no-color  Disable colored output (also honors NO_COLOR)
  -h, --help      Print help
  -V, --version   Print version

Usage: lifeline doctor [OPTIONS]


Usage: lifeline init [OPTIONS]


Usage: lifeline status [OPTIONS]


Usage: lifeline checkpoint [OPTIONS] [LABEL]

Arguments:
  [LABEL]  Optional human-readable label for this checkpoint


Usage: lifeline history [OPTIONS]


Usage: lifeline show [OPTIONS] <CHECKPOINT>

Arguments:
  <CHECKPOINT>  Checkpoint identifier or unambiguous prefix


Usage: lifeline diff [OPTIONS] [FROM] [TO]

Arguments:
  [FROM]  Base checkpoint ID (defaults to latest checkpoint)
  [TO]    Target checkpoint ID (defaults to current working tree)


Usage: lifeline verify [OPTIONS] <CHECKPOINT>

Arguments:
  <CHECKPOINT>  Checkpoint identifier or unambiguous prefix


Usage: lifeline restore [OPTIONS] <CHECKPOINT>

Arguments:
  <CHECKPOINT>  Checkpoint identifier or unambiguous prefix

      --dry-run       Preview the restoration plan without modifying any files
      --path <PATHS>  Restore only specific project-relative paths

Usage: lifeline undo [OPTIONS]


Usage: lifeline run [OPTIONS] <EXECUTABLE> [ARGS]...

Arguments:
  <EXECUTABLE>  Executable to run (e.g. codex, claude, gemini, agy, or any command)
  [ARGS]...     Arguments passed verbatim to the executable (no shell interpolation)

      --profile <PROFILE>  Security profile (recovery-only, guarded, offline, read-only)

Usage: lifeline policy [OPTIONS] [ACTION]

Arguments:
  [ACTION]  Action: show, profiles, validate, or explain [default: show]

      --profile <PROFILE>  Optional profile name for show/explain

Usage: lifeline audit [OPTIONS]


Usage: lifeline fork [OPTIONS] <NAME>

Arguments:
  <NAME>  Name of the experimental workspace (ASCII letters, digits, '-', '_')

      --from <FROM>  Optional baseline checkpoint identifier (defaults to a fresh checkpoint)

Usage: lifeline forks [OPTIONS]


Usage: lifeline compare [OPTIONS] [NAMES]...

Arguments:
  [NAMES]...  Optional workspace name(s) to compare (defaults to all)


Usage: lifeline accept [OPTIONS] <WORKSPACE>

Arguments:
  <WORKSPACE>  Experimental workspace name

      --dry-run       Preview the three-way acceptance plan without modifying files
      --path <PATHS>  Accept only specific project-relative paths

Usage: lifeline discard [OPTIONS] <WORKSPACE>

Arguments:
  <WORKSPACE>  Experimental workspace name

      --dry-run   Preview what would be discarded without deleting anything

Usage: lifeline ui [OPTIONS]

      --snapshot       Render a non-interactive plain-text snapshot and exit
      --theme <THEME>  Theme: dark, light, or mono [default: dark] [possible values: dark, light, mono, monochrome]

Usage: lifeline sessions [OPTIONS]


Usage: lifeline session [OPTIONS] <ID>

Arguments:
  <ID>  Session identifier or prefix


Usage: lifeline storage [OPTIONS]


Usage: lifeline gc [OPTIONS]

      --apply     Actually delete eligible unreferenced orphaned blobs

Usage: lifeline watch [OPTIONS]

      --interval <INTERVAL>    Polling interval in seconds (minimum 1) [default: 5]
      --max-ticks <MAX_TICKS>  Maximum number of watch checks before exiting (0 = run until Ctrl+C) [default: 0]
```
