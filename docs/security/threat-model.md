# Threat Model

**Status:** Foundational design document (Milestone 1).

---

## 1. Security Philosophy

- A recovery tool that loses user data is worse than having no recovery tool.
- A protection tool that falsely claims isolation is worse than having no protection tool.
- **Fail closed:** If a user explicitly requests a security enforcement capability that cannot be established, Lifeline must refuse to execute rather than silently falling back to unrestricted execution.

## 2. Trust Boundaries

1. **User ↔ Lifeline CLI:** Trusted local operator invoking `lifeline`.
2. **Lifeline CLI ↔ Project Directory:** Untrusted or partially trusted project contents (may contain hostile symlinks, path-traversal names, malformed configs, or secrets).
3. **Lifeline CLI ↔ Executed Subprocess / AI Agent:** Untrusted code/commands run inside a project.
4. **Local Storage (`.lifeline/`) ↔ Other Local Users:** Protected with restrictive directory/file permissions where supported (e.g., `0700`/`0600` on Unix).
5. **Local Host ↔ External Network:** Lifeline core sends **zero** data over the network. External effects caused by wrapped agents are **outside** Lifeline's recovery boundary.

## 3. Attack Surfaces & Mitigations

| Attack Surface | Threat | Planned / Implemented Mitigation |
| --- | --- | --- |
| **Symlink & path traversal** | Malicious symlink inside project causes restore or read to escape the project root. | Canonicalize and validate every path stays within the project root; do not follow untrusted symlinks into external directories during restoration (Milestone 2). |
| **Malformed config** | Crafted `config.toml` causes panic, unexpected behavior, or silently disables exclusions. | Strict schema versioning and validation (`serde` with `deny_unknown_fields`); reject unsupported versions with exit code `5` (Milestone 1). |
| **Secret leakage** | Snapshots inadvertently store `.env`, SSH keys, cloud credentials, or auth tokens. | Default exclusion list for common sensitive filenames/dirs (documented as *best-effort*, not a complete secret scanner); no automatic capture of shell history, full env vars, or AI conversations. |
| **Argument injection** | Passing user arguments through a shell (`sh -c`). | Never pass structured arguments through a shell; execute subprocesses directly with argv arrays (Milestone 4). |
| **Destructive recovery** | Blind `git reset --hard` / `git clean -fd` wipes uncommitted work. | Explicitly prohibited. Restore will compare state, detect conflicts, take a recovery checkpoint first, and verify afterward (Milestone 2). |
| **False isolation claims** | Users assume `lifeline init` or a Git worktree blocks malicious code. | Distinct capability reporting (`available`, `active`, `unsupported`, `misconfigured`, `failed`, `explicitly_disabled`) in `doctor` and `status`. |

## 4. What Lifeline Cannot Reverse or Guarantee

Lifeline **cannot** undo or prevent (without genuine OS/VM isolation):
- External API calls, webhooks, or HTTP requests.
- Financial transactions, payments, or billing changes.
- Sent emails, messages, or notifications.
- Published deployments or package releases.
- Remote Git operations (`git push --force`, tag deletion).
- Cloud infrastructure mutations.
- External database modifications outside managed project files.
- Arbitrary system-wide modifications outside the project directory.
