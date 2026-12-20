"""Native release contract, filesystem and deterministic state model."""

import concurrent.futures
import json
import os
import random
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

exe = Path(
    "target/release/" + ("lifeline.exe" if os.name == "nt" else "lifeline")
).resolve()


def invoke(*args, code=0):
    p = subprocess.run(
        [exe, "--json", *args], cwd=root, capture_output=True, timeout=30, check=False
    )
    assert p.returncode in (code if isinstance(code, tuple) else [code]), (args, p)
    data = json.loads(p.stdout)
    if p.returncode:
        assert data["error"]["exit_code"] == p.returncode and data["error"]["message"]
    return data


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    for args in (
        "checkpoint",
        "history",
        "show x",
        "diff",
        "verify x",
        "restore x",
        "undo",
        "run x",
        "policy",
        "audit",
        "fork x",
        "forks",
        "compare",
        "accept x",
        "discard x",
        "session x",
        "sessions",
        "gc",
        "storage",
        "watch --max-ticks 1",
    ):
        invoke(*args.split(), code=3)
    assert not invoke("status")["initialized"]
    assert "version" in invoke("doctor")
    for name in [
        "show",
        "verify",
        "restore",
        "run",
        "fork",
        "accept",
        "discard",
        "session",
    ]:
        invoke(name, code=2)
    invoke("unknown", code=2)
    assert not list(root.iterdir())
    invoke("init")
    for name in ["history", "sessions", "audit", "compare", "forks"]:
        assert invoke(name) == []
    assert "Overview" in invoke("ui")["snapshot"]
    for args in (
        "show x",
        "verify x",
        "restore x",
        "session x",
        "undo",
        "compare x",
        "accept x",
        "discard x",
        "diff",
        "policy bad",
    ):
        invoke(*args.split(), code=2)
    for name in ["CON", "LPT1", "../bad", "bad name"]:
        invoke("fork", name, code=2)
    first = invoke("checkpoint")["id"]
    path = root / "hello é.txt"
    path.write_bytes(b"initial")
    alias = root / "HELLO é.txt"
    insensitive = alias.exists()
    print("case insensitive", insensitive)
    if not insensitive:
        alias.write_bytes(b"other")
        invoke("checkpoint", code=8)
        assert alias.read_bytes() == b"other"
        alias.unlink()
    folder = root / ("deep" * 28)
    folder.mkdir()
    deep = folder / ("x" * 80)
    deep.write_bytes(b"long")
    key = invoke("checkpoint")["id"]
    invoke("show", "cp_", code=2)
    assert invoke("diff", first, key)["entries"]
    for invalid in [
        "../escape",
        "C:/escape",
        "NUL.txt",
        "bad.",
        "bad ",
        "/abs",
        ".git/config",
    ]:
        invoke("restore", key, "--path", invalid, code=8)
    deep.unlink()
    invoke("restore", key, "--path", deep.relative_to(root).as_posix())
    assert deep.read_bytes() == b"long"
    if os.name != "nt":
        deep.chmod(0o700)
        invoke("undo")
        assert deep.exists() and os.access(deep, os.X_OK)
    path.write_bytes(b"new")
    link = root / "linked"
    os.link(path, link)
    path.chmod(stat.S_IREAD)
    try:
        if os.name == "nt":
            invoke("restore", key, "--path", path.name, code=(6, 7))
            assert path.read_bytes() == b"new"
        else:
            invoke("restore", key, "--path", path.name)
            assert path.read_bytes() == b"initial" and link.read_bytes() == b"new"
    finally:
        path.chmod(0o600)
        link.chmod(0o600)
    if os.name == "nt":
        import ctypes

        create = ctypes.windll.kernel32.CreateFileW
        create.restype = ctypes.c_void_p
        handle = create(str(path), 0x80000000, 0, None, 3, 0, None)
        assert handle != ctypes.c_void_p(-1).value
        try:
            invoke("checkpoint", code=(6, 7))
        finally:
            ctypes.windll.kernel32.CloseHandle(ctypes.c_void_p(handle))
    else:
        path.chmod(0)
        try:
            if os.geteuid() != 0:
                invoke("checkpoint", code=7)
        finally:
            path.chmod(0o600)
    with tempfile.TemporaryDirectory() as outside:
        sentinel = Path(outside) / "sentinel"
        sentinel.write_text("keep")
        junction = root / "junction"
        if os.name == "nt":
            subprocess.run(["cmd", "/c", "mklink", "/J", junction, outside], check=True)
        else:
            junction.symlink_to(outside, target_is_directory=True)
        try:
            assert "junction" in invoke("checkpoint")["unsupported_paths"]
            assert sentinel.read_text() == "keep"
        finally:
            if os.name == "nt":
                junction.rmdir()
            else:
                junction.unlink()
    for _ in range(2):
        invoke("run", sys.executable, "-c", "pass")
    invoke("session", "sess_", code=2)
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        results = list(pool.map(lambda _: invoke("checkpoint")["id"], range(6)))
    assert len(set(results)) == 6
    for key in results:
        invoke("verify", key)
    blobs = root / ".lifeline/store/blobs"
    held = blobs.with_name("held")
    blobs.rename(held)
    try:
        blobs.write_bytes(b"unavailable")
        invoke("checkpoint", code=8)
        assert blobs.read_bytes() == b"unavailable"
    finally:
        blobs.unlink()
        held.rename(blobs)
    invoke("verify", results[0])
    cfg = root / ".lifeline/config.toml"
    cfg.write_bytes(b"bad = [")
    for name in [
        "history",
        "status",
        "checkpoint",
        "gc",
        "storage",
        "sessions",
        "policy",
        "forks",
        "audit",
        "ui",
    ]:
        invoke(name, code=5)

for seed in [16, 2026]:
    rng = random.Random(seed)
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        invoke("init")
        model = {}
        saved = []

        def check(root=root, model=model):
            assert {
                p.name: p.read_bytes() for p in root.iterdir() if p.is_file()
            } == model

        for i in range(12):
            name = rng.choice(["a", "b", "c"])
            model[name] = rng.randbytes(18)
            (root / name).write_bytes(model[name])
            saved.append((invoke("checkpoint")["id"], model.copy()))
            if rng.randrange(2):
                (root / name).unlink()
                del model[name]
            else:
                model[name] = b"edit"
                (root / name).write_bytes(model[name])
            key, target = rng.choice(saved)
            before = model.copy()
            invoke("restore", key, "--dry-run")
            check()
            invoke("restore", key)
            model.update(target)
            check()
            invoke("gc", "--apply")
            invoke("undo")
            model.clear()
            model.update(before)
            check()
            if i % 3 == 0:
                ws = invoke("fork", "trial")
                (Path(ws["path"]) / name).write_bytes(b"accepted")
                invoke("accept", "trial", "--dry-run")
                check()
                invoke("accept", "trial")
                model[name] = b"accepted"
                check()
                invoke("discard", "trial")
                assert invoke("compare") == []
        for key, _ in saved:
            invoke("verify", key)
    print("model passed", seed)
