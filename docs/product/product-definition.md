# Lifeline — Product Definition

**Tagline:** Code fearlessly. Break nothing permanently.
**Category:** Local-first recovery, controlled experimentation, and protection infrastructure for AI-assisted software development.

---

## 1. Primary User Problem

Developers increasingly run AI coding agents and unfamiliar terminal commands directly against their working project directories—often with uncommitted, unstaged, or untracked work in progress. When an agent makes a bad edit, runs a destructive shell command, or goes off the rails across multiple files:

- Native agent undo (e.g., `/rewind`, `/undo`) only covers one agent and often misses raw shell commands.
- Standard Git recovery shortcuts (`git reset --hard`, `git clean -fd`) silently destroy uncommitted work.
- Beginners and "vibe coders" do not know how to inspect Git reflogs, worktrees, or Linux sandboxes.

## 2. Target Users

- **Vibe coders & complete beginners** who want a clear, reassuring safety net without mastering Git internals.
- **AI-assisted developers & engineers** switching between Codex, Antigravity, Claude Code, Gemini CLI, Cursor, and plain terminal commands.
- **Independent developers & open-source contributors** who want local-first, zero-account, auditable tooling.

## 3. Genuine Product Differentiation

Lifeline does not claim to be the first snapshot tool or the first sandbox. Its value is the **honest, cohesive combination** of:

1. **Agent-independent recovery** — works for any terminal command or coding agent, and works with no agent at all.
2. **Preservation of uncommitted work** — never requires polluting Git history or running destructive `git reset --hard` shortcuts.
3. **Understandable session history** — plain-language summaries for beginners alongside precise JSON/technical output for engineers.
4. **Safe, conflict-checked restoration** — creates a recovery checkpoint first, previews changes, detects conflicts, and refuses unsafe writes.
5. **Capability-aware protection** — explicitly distinguishes *recovery*, *workspace isolation*, and *OS-level security enforcement*, and fails closed when requested isolation is unavailable.
6. **Alternate development timelines** — future isolated experiment branches/workspaces with explicit comparison and acceptance.
7. **Local-first & zero-telemetry** — offline-capable, no account, no subscription, no external uploads.

## 4. First-Use & Recurring Experience

- **First use:** Run `lifeline doctor` to see what your machine actually supports, `lifeline init` to initialize local metadata safely, and `lifeline status` to confirm project state.
- **Recurring use (planned Milestones 2–5):** Create named checkpoints before risky edits, wrap agent runs (`lifeline run <agent>`), inspect changes (`lifeline history`, `lifeline diff`), and safely restore (`lifeline restore <checkpoint>`) when needed.

## 5. Minimum Viable Release (`v0.1.0`)

The smallest genuinely useful release includes:
- Safe `init`, `status`, `doctor`, versioned config, structured errors, and JSON output (Milestone 1 — **implemented**).
- Content-addressed local snapshots, secret-aware default exclusions, `checkpoint`, `history`, `diff`, and safe conflict-checked `restore` / `undo` (Milestone 2 — **planned**).

## 6. Longer-Term Capabilities

- Automatic background watching & session tracking (Milestone 3).
- Generic subprocess execution (`lifeline run`) and opt-in OS isolation backends with fail-closed semantics (Milestone 4).
- Alternate timelines (`fork`, `compare`, `accept`, `discard`) (Milestone 5).
- Interactive terminal UI built with Ratatui/Crossterm (Milestone 6).

## 7. Reasons to Adopt vs. Reasons to Reject

- **Adopt:** Works across all agents; preserves uncommitted files; honest about security; single native binary; local-first.
- **Reject:** If a developer already uses Jujutsu exclusively, already runs everything inside disposable VMs/containers, or wants cloud-synced backup (explicit non-goal).

## 8. Explicit Non-Goals

- No cloud sync, hosted backend, user accounts, or telemetry.
- No guarantee of reversing external side effects (API calls, emails, payments, deployments, `git push`, external databases).
- No promise that filename exclusion patterns are a complete secret scanner.
- No silent fallback from enforced OS sandboxing to unrestricted execution.
- No built-in AI model calls or proprietary API dependencies.
