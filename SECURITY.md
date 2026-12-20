# Security Policy

Lifeline is in early foundation development (Milestone 1). It currently only inspects host capabilities and initializes local `.lifeline/` metadata; it does not yet enforce OS sandboxing or restore files.

## Reporting a Vulnerability

Please do not open public issues for security vulnerabilities. Report them privately to the repository owner via GitHub Security Advisories on the repository once enabled.

## Security Guarantees & Non-Guarantees

See [docs/security/threat-model.md](docs/security/threat-model.md) and [docs/security/isolation-model.md](docs/security/isolation-model.md) for current trust boundaries, capability states, and explicit limitations.
