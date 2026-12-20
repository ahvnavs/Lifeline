# Lifeline

> Code fearlessly. Break nothing permanently.

**Lifeline** is a local-first, open-source recovery, controlled experimentation, and protection tool for AI-assisted software development (and ordinary terminal workflows).

**Status:** Early foundation (Milestone 1). Not yet published for general use.

## Implemented Today (Milestone 1)

- `lifeline --help` / `lifeline --version`
- `lifeline doctor [--json]` — Inspects OS, architecture, Git, storage, isolation capability probes, terminal traits, and detected AI coding agent executables.
- `lifeline init [--json]` — Safely and idempotently initializes `.lifeline/` local metadata without altering Git history or unrelated files.
- `lifeline status [--json]` — Reports initialization state, schema version, storage status, configuration, capabilities, and checkpoint/session counts.
- Versioned, strictly validated `.lifeline/config.toml` (`schema_version = 1`).
- Structured error categories, deterministic exit codes (`0`–`8`), and strict JSON output honoring `NO_COLOR` / `--no-color`.

## Planned Roadmap (Not Yet Implemented)

- Content-addressed local snapshots, `checkpoint`, `history`, `diff`, `undo`, and safe conflict-checked `restore` (Milestone 2 / `v0.1.0`).
- Automatic file watching and session tracking (Milestone 3).
- Generic subprocess execution (`run`) and opt-in OS isolation backends with fail-closed semantics (Milestone 4).
- Alternate timelines (`fork`, `compare`, `accept`, `discard`) (Milestone 5).
- Interactive terminal UI (Milestone 6).

See [docs/development/roadmap.md](docs/development/roadmap.md) for details.

## Principles

- **Local-first & offline-capable:** No account, subscription, hosted backend, or telemetry.
- **Honest security boundaries:** Clearly separates *recovery*, *workspace isolation*, and *OS-level security enforcement*. Never silently falls back from enforced isolation to unrestricted execution.
- **Non-destructive by design:** Never uses `git reset --hard`, `git clean -fd`, or `git checkout -- .` as recovery shortcuts.

## Documentation

- [Competitive Landscape & Naming Assessment](docs/research/competitive-landscape.md)
- [Product Definition](docs/product/product-definition.md)
- [CLI Design & Exit Codes](docs/product/cli-design.md)
- [Architecture Overview](docs/architecture/overview.md)
- [Recovery Contract & Storage](docs/architecture/recovery-and-storage.md)
- [Threat Model](docs/security/threat-model.md)
- [Isolation Model](docs/security/isolation-model.md)
- [Terminal Design System](docs/design/terminal-design-system.md)
- [Development Roadmap](docs/development/roadmap.md)

## Building & Testing

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
cargo build --release
```

## License

MIT — Copyright (c) 2026 Abhinav Sharma.
