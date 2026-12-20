# Isolation Model

**Status:** Foundational design document (Milestone 1).

---

## 1. Three Distinct Concepts

Lifeline strictly separates three capabilities that other tools frequently blur:

1. **Recovery:** Restoring supported local project files after changes occur. Does **not** prevent a command from damaging the host or exfiltrating data.
2. **Workspace Isolation:** Running experimental edits in a separate directory (e.g., Git worktree or copy) so the original working tree stays clean until accepted. Does **not** prevent a process from reading `~/.ssh` or writing outside the workspace.
3. **Security Enforcement:** OS-level kernel/process restrictions limiting what an executed process (and its children) can read, write, or execute.

## 2. Capability State Model

Every isolation or platform capability is reported using one of six explicit states:

| State | Meaning |
| --- | --- |
| `available` | Detected as present/supported on this host, **not** currently enforced. |
| `active` | Actively enforced for the current session/process. |
| `unsupported` | Not supported by the current OS, kernel, or environment. |
| `misconfigured` | Present, but configuration or kernel policy prevents use. |
| `failed` | Attempted to activate and encountered an error. |
| `explicitly_disabled` | Turned off by user configuration. |

Milestone 1 only **probes** availability (`doctor` / `status`); it does **not** activate any OS sandbox.

## 3. OS Backend Evaluation

| Mechanism | Platform | Status in Current Environment | Notes |
| --- | --- | --- | --- |
| **Landlock LSM** | Linux (5.13+) | Header `/usr/include/linux/landlock.h` present on WSL2 kernel 6.18.33.2. | Strong filesystem access restriction without root; ABI version must be probed at runtime in Milestone 4. |
| **Seccomp** | Linux | Header `/usr/include/linux/seccomp.h` present. | Syscall filtering; complements Landlock. |
| **Bubblewrap (`bwrap`)** | Linux | Not installed in current environment. | User-namespace mount/PID/net isolation; depends on unprivileged userns availability. |
| **Firejail** | Linux | Not installed in current environment. | SUID-based sandbox; less ideal as a minimal embedded dependency than Landlock/bwrap. |
| **Docker / Podman** | Cross-platform | Not installed in current environment. | Optional future heavyweight backend. |
| **Seatbelt / sandbox-exec** | macOS | N/A (not macOS). | Deprecated in name by Apple but still widely used (e.g., Codex CLI); evaluate carefully on macOS. |
| **Restricted Tokens / AppContainer** | Windows | N/A (not Windows). | Requires Windows-specific backend implementation and verification. |

## 4. Fail-Closed Contract

For `lifeline run --profile guarded`, `offline` or `read-only` on all supported systems:
- If requested enforcement cannot be activated, Lifeline **exits with code `4` (`UnsupportedCapability`)** and does **not** run the command.
- Command string filtering (e.g., blocking `rm -rf`) is **never** treated as a security boundary.
