// Deterministic, safe browser simulation of Lifeline CLI workflows.
// Does NOT execute real shell commands or access local user files.
(() => {
  const outputEl = document.getElementById("pg-output");
  const formEl = document.getElementById("pg-form");
  const inputEl = document.getElementById("pg-input");
  const resetBtn = document.getElementById("pg-reset");
  const themeBtn = document.getElementById("theme-toggle");

  // Theme persistence
  const savedTheme = localStorage.getItem("lifeline-site-theme");
  if (savedTheme === "dark" || savedTheme === "light") {
    document.documentElement.setAttribute("data-theme", savedTheme);
  }
  themeBtn.addEventListener("click", () => {
    const cur = document.documentElement.getAttribute("data-theme") || (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
    const next = cur === "dark" ? "light" : "dark";
    document.documentElement.setAttribute("data-theme", next);
    localStorage.setItem("lifeline-site-theme", next);
  });

  function initialState() {
    return {
      initialized: false,
      files: {
        "app.js": 'export function greet(name) {\n  return "Hello, " + name;\n}\n',
        "README.md": "# Demo App\nWorking baseline.\n",
      },
      checkpoints: [],
      forks: Object.create(null),
      lastRestoreBackup: null,
      seq: 1,
    };
  }

  let state = initialState();

  function appendLine(text) {
    outputEl.append(document.createTextNode(text + "\n"));
    outputEl.scrollTop = outputEl.scrollHeight;
  }

  function nextCpId() {
    const id = `cp_sim_${String(state.seq).padStart(4, "0")}`;
    state.seq += 1;
    return id;
  }

  function cloneFiles(files) {
    return JSON.parse(JSON.stringify(files));
  }

  function runCommand(raw) {
    const cmd = raw.trim();
    if (!cmd) return;
    appendLine(`$ ${cmd}`);

    if (cmd === "clear") {
      outputEl.textContent = "";
      return;
    }
    if (cmd === "help") {
      appendLine(
        "Simulated Lifeline commands:\n" +
        "  lifeline init\n" +
        "  lifeline status\n" +
        "  lifeline checkpoint \"label\"\n" +
        "  lifeline history\n" +
        "  lifeline break-app        (simulates an AI edit breaking app.js)\n" +
        "  lifeline diff\n" +
        "  lifeline restore <id> --dry-run\n" +
        "  lifeline restore <id>\n" +
        "  lifeline undo\n" +
        "  lifeline fork <name>\n" +
        "  lifeline forks\n" +
        "  lifeline run --profile guarded codex\n" +
        "  clear"
      );
      return;
    }
    if (cmd === "lifeline init") {
      if (state.initialized) {
        appendLine("[INFO] Lifeline is already initialized. Existing config preserved.");
      } else {
        state.initialized = true;
        appendLine("[OK] Initialized Lifeline in /virtual/demo-app\n     Schema version: v1 (simulated browser environment)");
      }
      return;
    }
    if (cmd === "lifeline status") {
      if (!state.initialized) {
        appendLine("[INFO] Not initialized. Run: lifeline init");
      } else {
        appendLine(
          `[OK] Project initialized\n  Checkpoints: ${state.checkpoints.length}\n  Experiments: ${Object.keys(state.forks).length}\n  Protection:  OS isolation unavailable (fail-closed)`
        );
      }
      return;
    }
    if (!state.initialized) {
      appendLine("[ERR] Project is not initialized. Run `lifeline init` first.");
      return;
    }
    if (cmd.startsWith("lifeline checkpoint")) {
      const label = cmd.replace("lifeline checkpoint", "").trim().replace(/^"|"$/g, "") || "Checkpoint";
      const cp = { id: nextCpId(), label, files: cloneFiles(state.files) };
      state.checkpoints.push(cp);
      appendLine(`[OK] Checkpoint saved: ${cp.id}\n     Label: ${cp.label}\n     Files: ${Object.keys(cp.files).length} captured`);
      return;
    }
    if (cmd === "lifeline history") {
      if (state.checkpoints.length === 0) {
        appendLine("No checkpoints yet. Try: lifeline checkpoint \"Working app\"");
      } else {
        for (const cp of state.checkpoints) {
          appendLine(`${cp.id}  ${cp.label}  (${Object.keys(cp.files).length} files)`);
        }
      }
      return;
    }
    if (cmd === "lifeline break-app") {
      state.files["app.js"] = "export function greet() {\n  throw new Error('broken by simulated edit');\n}\n";
      appendLine("[SIM] Simulated edit modified app.js (now broken). Try: lifeline diff");
      return;
    }
    if (cmd === "lifeline diff") {
      if (state.checkpoints.length === 0) {
        appendLine("[ERR] No checkpoints exist yet.");
        return;
      }
      const last = state.checkpoints[state.checkpoints.length - 1];
      const keys = new Set([...Object.keys(last.files), ...Object.keys(state.files)]);
      let changes = 0;
      for (const k of keys) {
        if (!(k in last.files)) { appendLine(`Added     ${k}`); changes++; }
        else if (!(k in state.files)) { appendLine(`Deleted   ${k}`); changes++; }
        else if (last.files[k] !== state.files[k]) { appendLine(`Modified  ${k}`); changes++; }
      }
      if (changes === 0) appendLine("No differences from latest checkpoint.");
      return;
    }
    if (cmd.startsWith("lifeline restore ")) {
      const dryRun = cmd.includes("--dry-run");
      const id = cmd.split(/\s+/)[2];
      const cp = state.checkpoints.find((c) => c.id === id || c.id.startsWith(id));
      if (!cp) {
        appendLine(`[ERR] No checkpoint found matching '${id}'`);
        return;
      }
      if (dryRun) {
        appendLine(`[INFO] Dry run for ${cp.id} ("${cp.label}")\n  No files modified. Newly created files are preserved by default.`);
        return;
      }
      state.lastRestoreBackup = cloneFiles(state.files);
      state.checkpoints.push({id:nextCpId(), label:"Pre-restore", files:cloneFiles(state.files)});
      Object.assign(state.files, cp.files);
      appendLine(`[OK] Restored ${cp.id} ("${cp.label}")\n     Recovery backup saved. Run \`lifeline undo\` to reverse.`);
      return;
    }
    if (cmd === "lifeline undo") {
      if (!state.lastRestoreBackup) {
        appendLine("[ERR] No previous restoration found to undo.");
        return;
      }
      state.files = cloneFiles(state.lastRestoreBackup);
      state.lastRestoreBackup = null;
      appendLine("[OK] Undid previous restoration and recovered prior state.");
      return;
    }
    if (cmd.startsWith("lifeline fork ")) {
      const name = cmd.split(/\s+/)[2];
      if (!name || name.length > 64 || Object.hasOwn(state.forks,name) || !/^[A-Za-z0-9_-]+$/.test(name)) {
        appendLine("[ERR] Invalid workspace name (use letters, digits, '-', '_').");
        return;
      }
      state.forks[name] = cloneFiles(state.files);
      appendLine(`[OK] Experiment '${name}' created (workspace separation only; NOT a security sandbox).`);
      return;
    }
    if (cmd === "lifeline forks") {
      const names = Object.keys(state.forks);
      appendLine(names.length ? names.map((n) => `- ${n} (ready)`).join("\n") : "No experiments yet.");
      return;
    }
    if (cmd.startsWith("lifeline run --profile guarded")) {
      appendLine(
        "[ERR] Protection could not be established for profile 'guarded'.\n" +
        "      No verified OS isolation backend is active on this host.\n" +
        "      Your command was NOT executed (exit code 4, fail-closed)."
      );
      return;
    }
    appendLine(`[INFO] Unsupported simulated command: ${cmd}. Type \`help\` for available commands.`);
  }

  formEl.addEventListener("submit", (e) => {
    e.preventDefault();
    const val = inputEl.value;
    inputEl.value = "";
    runCommand(val);
  });

  document.querySelectorAll("[data-cmd]").forEach((btn) => {
    btn.addEventListener("click", () => {
      runCommand(btn.getAttribute("data-cmd"));
    });
  });

  resetBtn.addEventListener("click", () => {
    state = initialState();
    outputEl.textContent = "Simulator reset. Type `help` or click a quick command below.\n";
  });

  outputEl.textContent =
    "Lifeline interactive browser simulation (safe, offline, no real files touched).\n" +
    "Type `help` or click a suggested command below.\n";
})();
