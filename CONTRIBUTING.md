# Contributing to Lifeline

Thank you for your interest in contributing to Lifeline!

## Development Setup

- Install a stable Rust toolchain (MSRV `1.85+`).
- Run local verification before opening a pull request:
  ```bash
  cargo fmt --all -- --check
  cargo clippy --all-targets --all-features -- -D warnings
  cargo test --all-targets --all-features
  cargo build --release
  git diff --check
  ```

## Guidelines

- Read [AGENTS.md](AGENTS.md) before making architectural or security-sensitive changes.
- Keep dependencies minimal and MIT-compatible.
- Write tests using isolated temporary directories (`tempfile`).
- Distinguish implemented behavior from planned behavior in all docs and help text.
