"""Run against an installed executable in a disposable Unicode project."""

import json
import subprocess
import sys
import tempfile
from pathlib import Path

binary = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="lifeline ü ") as tmp:
    root = Path(tmp)

    def run(*args, code=0):
        p = subprocess.run(
            [binary, *args], cwd=root, check=False, capture_output=True, timeout=30
        )
        assert p.returncode == code, (args, p)
        return p.stdout

    assert sys.argv[2].encode() in run("--version")
    for name in [
        "init",
        "status",
        "doctor",
        "checkpoint",
        "history",
        "show",
        "diff",
        "verify",
        "restore",
        "undo",
        "run",
        "sessions",
        "session",
        "watch",
        "storage",
        "gc",
        "policy",
        "audit",
        "fork",
        "forks",
        "compare",
        "accept",
        "discard",
        "ui",
    ]:
        assert b"Usage:" in run(name, "--help")
        run(name, "--bad-option", code=2)
    run("init")
    run("init")
    a, b = root / "app", root / "notes"
    a.write_bytes(b"base\0")
    b.write_bytes(b"keep")
    (root / ".env").write_text("fake")
    cp = json.loads(run("checkpoint", "--json"))
    assert len(cp["files"]) == 2
    key = cp["id"]
    run("show", key)
    a.write_bytes(b"edit")
    run("restore", key, "--path", "app", "--dry-run")
    assert a.read_bytes() == b"edit"
    run("restore", key, "--path", "app")
    assert a.read_bytes() == b"base\0"
    b.write_bytes(b"later")
    run("undo")
    assert a.read_bytes() == b"edit" and b.read_bytes() == b"later"
    child = [sys.executable, "-c", "open('marker','w').close();print(42)"]
    for profile in ("offline", "guarded", "read-only"):
        run("run", "--profile", profile, *child, code=4)
        assert not (root / "marker").exists()
    rec = json.loads(run("--json", "run", *child))
    assert rec["final_checkpoint"] and (root / "marker").exists()
    run("session", rec["id"])
    assert json.loads(run("status", "--json"))["session_count"] == 1
    for name, impl in [("sum", "sum(values)"), ("loop", "for v in values: total += v")]:
        run("fork", name)
        path = root / ".lifeline" / "workspaces" / name / "app"
        assert not path.samefile(a)
        path.write_text(impl)
    run("compare", "sum", "loop")
    run("accept", "sum", "--path", "app")
    assert a.read_text() == "sum(values)"
    run("accept", "loop", code=8)
    run("discard", "loop")
    run("gc", "--apply")
    run("verify", key)
    assert b"Overview" in run("ui", "--snapshot")
    if "--uninstall" in sys.argv:
        assert binary.parent.name == "lifeline-smoke-bin"
        binary.unlink()
        assert a.exists() and (root / ".lifeline/state.json").exists()
print("smoke passed", binary)
