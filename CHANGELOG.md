# Changelog

## Unreleased — Milestone 1 (Foundation)

### Added
- Rust modular-monolith CLI foundation with `--help`, `--version`, `doctor`, `init`, and `status`.
- Versioned TOML configuration (`schema_version = 1`) with strict validation and safe default exclusions.
- Structured error categories, deterministic exit codes (`0`–`8`), and strict `--json` output mode.
- Host capability probing (`available`, `active`, `unsupported`, `misconfigured`, `failed`, `explicitly_disabled`).
- Competitive research, product definition, CLI design, architecture, recovery/storage contract, threat model, isolation model, terminal design system, and roadmap documentation.
- Governance files (`LICENSE`, `AGENTS.md`, `CONTRIBUTING.md`, `SECURITY.md`, `README.md`) and cross-platform GitHub Actions CI workflow.
- Unit and integration tests using isolated temporary directories.
