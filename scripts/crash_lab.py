"""Insert barriers in a disposable copy only. Kill at each barrier and inspect disk."""

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

cases = []


def point(module, needle, command, after=False, n=1):
    key = str(len(cases))
    file = copy / "src" / (module + ".rs")
    text = file.read_text()
    assert needle in text, needle
    idx = -1
    for _ in range(n):
        idx = text.index(needle, idx + 1)
    i = text.index("\n", idx) if after else text.rindex("\n", 0, idx) + 1
    barrier = (
        '\nif std::env::var("LAB_POINT").as_deref()==Ok("'
        + key
        + '"){std::fs::write(std::env::var("LAB_FILE").unwrap(),b"ready").unwrap();loop{std::thread::park();}}\n'
    )
    if module == "fs_safety":
        barrier = '\nif label=="restore"{' + barrier + "}\n"
    file.write_text(text[:i] + barrier + text[i:])
    cases.append((key, command, module, needle, after, n))


with tempfile.TemporaryDirectory() as tmp:
    copy = Path(tmp)
    shutil.copytree("src", copy / "src")
    for f in ["Cargo.lock", "Cargo.toml"]:
        shutil.copy(f, copy)
    for after in (False, True):
        for module, needle, cmd in [
            ("project", "let created_dir =", "init"),
            ("project", "write_new_file_atomic(&lifeline_dir, &state_path", "init")
            if after
            else ("project", "let state = ProjectState", "init"),
            ("snapshot", "publish_manifest(project_root", "checkpoint"),
            ("restore", "let plan = plan_restore", "restore"),
            ("restore", "let recovery = create_checkpoint", "restore"),
            ("restore", "write_journal(project_root, &journal)?;", "restore"),
            ("restore", "replace_file_atomic(parent", "restore"),
            ("workspace", "replace_file_atomic(parent, &abs", "fork"),
            ("workspace", "write_workspace_record(project_root, &rec)", "fork"),
            ("workspace", "replace_file_atomic(parent, &dst", "accept"),
            ("workspace", "write_workspace_record(project_root, &updated)", "accept"),
            ("workspace", "ws.status = WorkspaceStatus::Discarded", "discard"),
            ("session", "write_session(project_root, &record)?;", "run"),
            ("main", 'let cp = create_checkpoint(&root, &cfg, "watch', "watch"),
        ]:
            point(module, needle, cmd, after)
        point("session", "write_session(project_root, &record)?;", "run", after, 2)
        point("restore", "write_journal(project_root, &journal)?;", "restore", after, 2)
        point("restore", "replace_file_atomic(parent", "undo", after)
    point("store", "match fs::hard_link", "checkpoint")
    point("store", "Ok((digest, total, false))", "checkpoint")
    point("fs_safety", "if let Err(err) = fs::rename", "restore")
    point("workspace", "fs::remove_dir_all", "discard")
    point("restore", "fs::remove_file(abs)", "undo-delete")
    point("restore", "journal.restored_files =", "undo-delete")
    point("storage_mgmt", "fs::remove_file(&path)", "gc")
    point("storage_mgmt", "deleted_blobs +=", "gc")
    subprocess.run(
        ["cargo", "build", "--locked", "--offline"],
        cwd=copy,
        check=True,
        env=dict(os.environ, CARGO_TARGET_DIR=str(copy / "target")),
    )
    exe = copy / "target/debug" / ("lifeline.exe" if os.name == "nt" else "lifeline")
    for key, cmd, module, needle, after, n in cases:
        print(key, cmd, module, needle, after, flush=True)
        with tempfile.TemporaryDirectory() as work:
            r = Path(work)

            def run(*args, r=r):
                return subprocess.check_output([exe, *args], cwd=r, timeout=20)

            a = r / "a"
            a.write_bytes(b"base")
            (r / "b").write_bytes(b"base")
            keep = r / "keep"
            keep.write_bytes(b"original")
            store = r / ".lifeline/store"
            if cmd != "init":
                run("init")
                cp = json.loads(run("checkpoint", "--json"))["id"]
                if cmd in ("accept", "discard"):
                    run("fork", "exp")
                    for name in ["a", "b"]:
                        (r / ".lifeline/workspaces/exp" / name).write_bytes(b"new")
                else:
                    a.write_bytes(b"new")
                    (r / "b").write_bytes(b"new")
                if cmd.startswith("undo"):
                    if cmd == "undo-delete":
                        a.unlink()
                    run("restore", cp)
                if cmd == "gc":
                    orphan = store / "blobs/ab" / ("ab" * 32)
                    orphan.parent.mkdir(exist_ok=True)
                    orphan.write_bytes(b"orphan")
                keep.write_bytes(b"later")
            args = {
                "fork": ["exp"],
                "accept": ["exp"],
                "discard": ["exp"],
                "restore": [cp, "--path", "a", "--path", "b"]
                if cmd == "restore"
                else [],
                "run": [sys.executable, "-c", "pass"],
                "watch": ["--max-ticks", "1"],
                "gc": ["--apply"],
            }.get(cmd, [])
            flag = copy / key
            p = subprocess.Popen(
                [exe, cmd.split("-")[0], *args],
                cwd=r,
                env=dict(os.environ, LAB_POINT=key, LAB_FILE=str(flag)),
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            try:
                deadline = time.monotonic() + 20
                while not flag.exists():
                    assert p.poll() is None and time.monotonic() < deadline, (
                        cmd,
                        p.poll(),
                    )
                    time.sleep(0.01)
            finally:
                p.kill()
                out, err = p.communicate(timeout=10)
            assert p.returncode and b"[OK] Restored" not in out
            assert keep.read_bytes() == (b"original" if cmd == "init" else b"later")
            if cmd == "init":
                run("init")
            else:
                run("verify", cp)
                if cmd == "undo-delete" and not a.exists():
                    assert "journal.restored" in needle
                else:
                    assert a.read_bytes() in (b"base", b"new")
                assert (r / "b").read_bytes() in (b"base", b"new")
            if cmd in ("restore", "undo", "accept"):
                pair = (a.read_bytes(), (r / "b").read_bytes())
                start, end = (
                    (b"new", b"base") if cmd == "restore" else (b"base", b"new")
                )
                expected = (start, start)
                if "replace_file_atomic" in needle and after:
                    expected = (end, start)
                if "updated" in needle or (cmd == "restore" and n == 2):
                    expected = (end, end)
                assert pair == expected, (key, pair, expected)
            if cmd == "gc":
                assert orphan.exists() == ("remove_file" in needle)
            if cmd == "discard":
                assert (r / ".lifeline/workspaces/exp").exists() == (
                    "remove_dir_all" in needle
                )
            if cmd == "fork":
                assert not (r / ".lifeline/store/workspaces/exp.json").exists() or (
                    after and "write_workspace" in needle
                )
            if cmd == "restore":
                journals = list((store / "journal").glob("*.json"))
                if (
                    ("write_journal" in needle and (after or n == 2))
                    or "replace_file" in needle
                    or "rename" in needle
                ):
                    assert len(journals) == 1
                    assert json.loads(journals[0].read_bytes())["status"] == (
                        "completed" if n == 2 and after else "applying"
                    )
                else:
                    assert not journals
            if cmd == "run":
                records = list((store / "sessions").glob("*.json"))
                assert len(records) == int(n == 2 or after)
                if records:
                    assert json.loads(records[0].read_bytes())["status"] == (
                        "completed" if n == 2 and after else "running"
                    )
            for path in (store / "journal").glob("*.json"):
                j = json.loads(path.read_bytes())
                assert j["status"] in ["applying", "completed"]
                run("verify", j["recovery_checkpoint"])
                if j["status"] == "applying":
                    run("restore", j["recovery_checkpoint"], "--dry-run")
            for path in (store / "sessions").glob("*.json"):
                s = json.loads(path.read_bytes())
                assert (s["status"] == "running") == (s["final_checkpoint"] is None)
            run("gc", "--apply")
            for m in json.loads(run("history", "--json")):
                for f in m["files"]:
                    h = f["digest"]
                    assert (
                        hashlib.sha256(
                            (store / "blobs" / h[:2] / h).read_bytes()
                        ).hexdigest()
                        == h
                    )
            run("checkpoint")
            run("fork", "fresh")
    print(len(cases), "barriers passed")
