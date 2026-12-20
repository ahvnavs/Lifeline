# AGENTS.md — Lifeline Engineering Constitution

Rules for all AI coding agents and human contributors working in this repository:

1. **Data Preservation:** Never lose user data. Never implement recovery by blindly running `git reset --hard`, `git clean -fd`, or `git checkout -- .`. Preserve existing user work, staged changes, and Git history.
2. **Honest Security Claims:** Strictly distinguish *recovery*, *workspace isolation*, and *OS-level security enforcement*. Never advertise a detected capability as *active* enforcement. Fail closed if requested isolation cannot be established.
3. **No Fabricated Verification:** Never claim a command, test, build, or CI workflow passed unless you actually executed it and observed the result.
4. **No Secrets or Telemetry:** Never commit credentials, print sensitive env vars, or add telemetry/cloud uploads to Lifeline core.
5. **Minimal Dependencies:** Justify every new crate in `Cargo.toml`, check license compatibility (MIT-compatible), and avoid speculative dependencies.
6. **Strict Scope & Documentation Accuracy:** Never advertise unfinished commands in `--help` or `README.md`. Clearly label planned features as planned.
7. **Cross-Platform Honesty:** Do not claim Windows or macOS compatibility solely from Linux test runs. Report unsupported capabilities explicitly.
8. **Testing:** Every new behavior requires isolated temporary-directory tests; never run destructive tests against the Lifeline repository or user projects.
9. **Git Operations & Review:** Do not commit, push, publish, or release without explicit owner authorization.
