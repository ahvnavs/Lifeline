# Terminal Design System

**Status:** Proposed design system (Milestone 1). Mockups below are **proposed interfaces** for future milestones; only `doctor`, `init`, `status`, `--help`, and `--version` are currently implemented.

---

## 1. Visual Directions Explored

1. **Precision Instrument (Selected Direction):** Clean, calm, high-contrast layout inspired by modern Rust CLIs (`cargo`, `uv`, `ripgrep`). Clear bracketed/symbolic text markers (`[OK]`, `[WARN]`, `[INFO]`, `[ERR]`, `[N/A]`) paired with restrained semantic color when enabled. Works identically in monochrome, `NO_COLOR`, and narrow terminals.
2. **Minimalist Editorial:** Prose-heavy, conversational output. Good for beginners, but too verbose for repeat power users and harder to scan quickly.
3. **Rich Dashboard (Deferred to Milestone 6 TUI):** Full-screen `ratatui` panels and timeline graphs. Ideal for interactive `history`/`diff` browsing, but too noisy for ordinary CLI commands.

## 2. Core Principles

- **Dark, light, and monochrome safe:** Never hardcode unreadable background colors; respect `NO_COLOR`, `--no-color`, and non-TTY detection.
- **Never color-only:** Every state pairs a text label/symbol with optional color.
- **Narrow-terminal friendly:** Wrap cleanly at 80 columns without overflowing ASCII tables.
- **No decorative bloat:** Zero startup banners or unnecessary animation on routine commands.

## 3. Proposed Interface Mockups (Future Milestones)

### Checkpoint Creation (Proposed)
```text
[OK] Checkpoint saved: cp_20261220_01a2b3
     Message: Before adding authentication
     Files:   42 captured, 18 excluded (default policy)
     Note:    Local files only. External effects are not captured.
```

### Restoration Preview (Proposed)
```text
[INFO] Dry run: restoring cp_20261220_01a2b3 ("Before adding authentication")
  ~ modify  src/auth.rs
  + restore src/config.rs
  ? keep    notes.txt (created after checkpoint; use --include-new to remove)
  [WARN] A safety checkpoint of your current state will be created first.
```

### Protection Capability Failure (Proposed)
```text
[ERR] Cannot start command with --isolate (exit code 4)
      Requested isolation backend (landlock/bubblewrap) is unavailable.
      Lifeline will not silently fall back to unrestricted execution.
      Run `lifeline doctor` to inspect supported capabilities.
```
