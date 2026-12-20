import hashlib
import json
import os
import subprocess
import tempfile
import time
from pathlib import Path

exe = Path("target/release/lifeline").resolve()
with tempfile.TemporaryDirectory() as tmp:
    r = Path(tmp)

    def run(*args, fail=False):
        p = subprocess.run(
            [exe, *args], cwd=r, check=False, capture_output=True, timeout=10
        )
        assert (p.returncode != 0) == fail, (args, p)
        return p.stdout

    for name in [
        "checkpoint",
        "history",
        "diff",
        "undo",
        "sessions",
        "storage",
        "gc",
        "audit",
        "forks",
        "compare",
        "policy",
    ]:
        run(name, fail=True)
    run("init")
    run("checkpoint", "empty")
    a = r / "app"
    a.write_bytes(bytes(range(256)) * 32768)
    a.chmod(0o700)
    (r / "empty").touch()
    (r / ".env").write_text("fake")
    (r / "large").touch()
    os.truncate(r / "large", 53000000)
    cp = json.loads(run("checkpoint", "--json"))
    assert cp["unsupported_paths"] and len(cp["files"]) == 2
    h = hashlib.sha256(a.read_bytes()).digest()
    a.chmod(0o600)
    run("restore", cp["id"])
    assert os.access(a, os.X_OK)
    run("undo")
    assert not os.access(a, os.X_OK)
    run("run", "nosuchlifelinecommand", fail=True)
    p = subprocess.Popen([exe, "run", "sleep", "2"], cwd=r, stderr=subprocess.DEVNULL)
    time.sleep(0.35)
    p.kill()
    p.wait()
    records = json.loads(run("sessions", "--json"))
    assert any(
        s["status"] == "running" and s["final_checkpoint"] is None for s in records
    )
    run("run", "sh", "-c", "echo altered >app; exit 7", fail=True)
    run("restore", cp["id"])
    assert hashlib.sha256(a.read_bytes()).digest() == h
    run("undo")
    assert a.read_bytes() == b"altered\n"
    for action in ["profiles", "show", "explain", "validate"]:
        json.loads(run("policy", action, "--json"))
    run("fork", "copy", "--from", cp["id"])
    run("forks")
    run("discard", "copy", "--dry-run")
    assert (r / ".lifeline/workspaces/copy/app").exists()
    manifest = r / ".lifeline/store/manifests" / (cp["id"] + ".json")
    old = manifest.read_bytes()
    manifest.write_bytes(b"{")
    for cmd in [["gc", "--apply"], ["ui", "--snapshot"], ["history"]]:
        run(*cmd, fail=True)
    manifest.write_bytes(old)
    run("verify", cp["id"])
    print("additional checks passed")
