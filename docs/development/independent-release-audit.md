# Independent release audit • 2026-12-20

## Follow-up for 0.1.2

See [final assurance](final-assurance.md) for the subsequent native model, crash, installer and accessibility checks and release provenance. The following assessment records 0.1.1 only.

Initial clean main and remote HEAD were 0d8533042e1b83e80508e3831ff7e006595463a5.
First correction 99b31a4a39091cccc8fa25e3afd4873e934f945b passed
[CI](https://github.com/ahvnavs/Lifeline/actions/runs/50654650512).
Final release source 951b967fed9e49220b123eb4cd6c008d78447f10 passed
[CI](https://github.com/ahvnavs/Lifeline/actions/runs/50655111650),
[packaging](https://github.com/ahvnavs/Lifeline/actions/runs/50655110770) and
[automatic Pages deployment](https://github.com/ahvnavs/Lifeline/actions/runs/50655111684).
The subsequent evidence commit is identified by git log -1 -- docs/development/independent-release-audit.md.

## Discrepancies

- [Original push](https://github.com/ahvnavs/Lifeline/actions/runs/50643506014) failed because configure-pages received Not Found then lacked permission to create the site. The [manual deployment](https://github.com/ahvnavs/Lifeline/actions/runs/50643882511) succeeded. Removed automatic provisioning for the existing site. Two separate new pushes deployed successfully.
- [Original packaging](https://github.com/ahvnavs/Lifeline/actions/runs/50643505898) targeted macos-13 for Intel. Three other jobs succeeded. Cancelled the obsolete queue and removed that target. Intel remains unsupported.
- [Original CI](https://github.com/ahvnavs/Lifeline/actions/runs/50643505877) had a successful Security audit check with one unmaintained and two unsound warnings. Ratatui 0.29 pulled [paste 1.0.15](https://rustsec.org/advisories/RUSTSEC-2024-0436.html) (archived, no patch) and lru 0.12.5 ([iterator aliasing](https://rustsec.org/advisories/RUSTSEC-2026-0002.html) fixed in 0.16.3 and [panic safety](https://rustsec.org/advisories/RUSTSEC-2026-0253.html) fixed in 0.18.2). Upgraded Ratatui to 0.30.2 with Crossterm 0.29. New tree uses lru 0.18.5 and omits paste. cargo-deny 0.22.3 passed advisories, licenses, bans and sources with duplicate dependency and unused license allowance warnings. No advisory exceptions added. Action references are pinned. Node 20 deprecation annotations remain.

## Claim and defect evidence

| Surface | Observation and regression coverage |
|---|---|
| help, version, init, status, doctor | scripts/smoke.py exercises help and bad flags on every command. cli_integration covers nested discovery, Git preservation, invalid config and links. Fixed stale zero counters by enumerating records. |
| checkpoint, history, show, diff, verify | recovery_engine and scripts/recovery_checks.py cover binary bytes, empty files, 8 MiB digest, oversized file exclusion and corruption. Subsecond sorting replaces random ID tie breaking for new manifests. |
| restore, undo | High. Published Linux partial restore of a followed by editing b and undo wrote two files and reverted b. New smoke confirms b survives. Journal now records replacement paths. Executable-only changes trigger replacement. Recovery coverage is checked before overwrites. |
| run, sessions, session | Published Linux returned zero for SIGTERM and printed hello before JSON. Signal regression asserts 143 and parses a single record. Abrupt wrapper kill left running metadata with no final checkpoint. |
| watch, storage, gc | Initial concurrent setup returned 6 when another process created blobs. Moved initialization under lock. Three repeated PTY runs each mixed 12 captures and 12 collections, verified all IDs, measured 3,600,000 logical vs 300,000 blob bytes and checked unchanged watch suppression. Final rerun passed after reference checks. |
| policy, audit | Native smoke asserts exit 4 and absent marker for guarded, offline and read-only. Tightened policy invariants. Audit records are best effort. Recovery-only has unrestricted user privileges. |
| fork, forks, compare, accept, discard | Separate sum and loop copies had different inodes from original. Accepted sum, rejected conflicting loop with 8, discarded loop. Workspace test also covers three-way preservation. |
| ui, themes and color | Linux [PTY recording](evidence/dashboard.ansi) includes screen keys 1–7, theme, refresh, Tab, resize and Ctrl+C with termios equality. Rust rendering tests exercise snapshots. No assurance for SIGKILL. |
| Website | Chromium via scripts/browser.py exercised simulation chips, history, status, forks, dry run, unknown command, reset, theme and keyboard focus. No failed requests, page exceptions or viewport overflow. Deployed HTML matched source. [Desktop](evidence/site-1280.png), [mobile](evidence/site-390.png), [narrow](evidence/site-320.png). |
| Installers | Linux installer fetched v0.1.0. Synthetic fixtures covered missing download, bad hash, unexpected member, existing binary and invalid destination. Extract only named executable. Checksums share the release trust boundary. |

## Reproduction

Use Linux with stable Rust, Python 3.11+, Playwright Chromium, cargo-deny and GitHub CLI. Terminal and browser checks regenerate evidence files.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo build --locked --release
cargo deny check
cargo tree --locked -i lru
python3 scripts/smoke.py target/release/lifeline 0.1.1
python3 scripts/terminal.py
python3 scripts/recovery_checks.py
python3 scripts/installer_checks.py
(cd docs/development/evidence && python3 ../../../scripts/browser.py)
git diff --check
```

Local Rust checks passed with 25 integration tests. See the [recovery contract](../architecture/recovery-and-storage.md).
This is bounded evidence. No exhaustive command-by-condition matrix, native junction or Unicode alias race proof, power-loss testing, complete accessibility assessment or independent authentication of local manifests. Recovery depends on trusted metadata and quiescent files. No tooling can reverse arbitrary child side effects.

## Published archive SHA-256

### v0.1.0

```
05fe4a6a44d1083f723d9dd56e5b9344894765de14c770d9d65e2d51193a1d81  lifeline-linux-x86_64.tar.gz
5e9ed1fff083bbc11ba96aadff3af282f1d8ecfaba7c43137b86766d93855526  lifeline-macos-aarch64.tar.gz
52dff77aee3156941554c84c0c50408758a521d9401ad48774375035dd6013fc  lifeline-windows-x86_64.zip
```

### v0.1.1

```
d0a3a9aed2d0ab6b29db25c9332a31b796accf95dbf00f48d9d3175ad6f4563e  lifeline-linux-x86_64.tar.gz
4a07d44cd6782d0680c2e3d311ea91d5e52e97305faddbf5b89f6a7413889a47  lifeline-macos-aarch64.tar.gz
f27e221eec1a38731e0a60ba6ddec7ab50c19e69178d3792ed94081d7f87c3a3  lifeline-windows-x86_64.zip
```

All six archives matched their respective sidecars. All three v0.1.1 archives and sidecars also matched the downloaded workflow artifacts byte for byte. The [public installer run](https://github.com/ahvnavs/Lifeline/actions/runs/50655721133) passed on Ubuntu x86_64, Apple Silicon and Windows x86_64, including an installed binary session, policy markers, restore, undo, snapshot and removal with project data retained. Reproduce with `gh workflow run installed.yml -f version=v0.1.1`. The [tag run](https://github.com/ahvnavs/Lifeline/actions/runs/50655703668) passed as a separate rebuild.

## Verdict

LIFELINE NOT ACCEPTED — SPECIFIC BLOCKERS REMAIN

The corrective release has direct execution evidence. The stricter independent acceptance gate still lacks systematic fault injection at each publication and recovery boundary, full platform-specific filesystem and installer failure coverage, and exhaustive validation of every advertised interaction. The previous binaries were checksum verified on all platforms but only executed locally on Linux. This review did not establish a line-by-line audit of every authored file.
