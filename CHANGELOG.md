# Changelog

## 0.1.2

Preserve executable edits during undo, refuse stale undo after interrupted restore, validate portable paths and limit experiment scans. Improve JSON errors and dashboard output, installer publication and playground accessibility.

## 0.1.1

Scoped undo, stricter metadata validation, serialized GC and capture, session exit and JSON fixes, dashboard cleanup and updated terminal dependencies. Older restore journals require manual selection of recovery files.

## 0.1.0 — 2026-12-20

First public release of **Lifeline**, a local-first recovery and experimentation toolkit for AI-assisted software development.

### Added
- Secure foundation: `init`, `status`, `doctor`, versioned TOML config, symlink/hard-link protection, atomic metadata publication, JSON output, and deterministic exit codes (`0`–`8`).
- Recovery engine: SHA-256 content-addressed checkpoints (`checkpoint`, `history`, `show`, `diff`, `verify`), conservative `restore` (`--dry-run`, `--path`, mandatory recovery checkpoint, pre-mutation journal, atomic new-inode replacement), and `undo`.
- Session engine & storage: `run [--profile ...]`, `sessions`, `session <id>`, `watch`, `storage`, and `gc [--apply]`.
- Security policy & audit: `policy [show|profiles|validate|explain]`, `audit`, and strict fail-closed enforcement gate for `guarded`, `offline`, and `read-only` profiles (exit `4`).
- Experimental workspaces: `fork`, `forks`, `compare`, three-way `accept` (`--dry-run`, `--path`), and boundary-checked `discard`.
- Interactive TUI: 7-screen Ratatui dashboard (`ui [--snapshot] [--theme dark|light|mono]`) with Dark, Light, and Monochrome themes.
- Cross-platform release packaging (`.github/workflows/release.yml`), user-local installers (`scripts/install.sh`, `scripts/install.ps1`), product website (`site/`), and interactive browser playground.

### Known Limitations
- OS sandbox enforcement (`guarded`, `offline`, `read-only`) is not currently active and fails closed with exit code `4`.
- `lifeline race`, `lifeline fork verify`, and `lifeline completions` are deferred to a future release.
