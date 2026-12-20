# Security Policy

Lifeline restores supported files in trusted projects. No OS sandbox is active. Do not trust unreviewed metadata or allow concurrent untrusted writers. Path checks cannot prevent races between inspection and use. Keep independent backups.

## Reporting a Vulnerability

Please do not open public issues for security vulnerabilities. Report them privately to the repository owner via GitHub Security Advisories on the repository once enabled.

## Security Guarantees & Non-Guarantees

See [docs/security/threat-model.md](docs/security/threat-model.md) and [docs/security/isolation-model.md](docs/security/isolation-model.md) for current trust boundaries, capability states, and explicit limitations.
