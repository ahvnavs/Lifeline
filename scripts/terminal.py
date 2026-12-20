"""Linux PTY and concurrent store checks. Run from repository root."""

import concurrent.futures
import json
import os
import pty
import select
import subprocess
import tempfile
import termios
import time
from pathlib import Path

binary = Path("target/release/lifeline").resolve()
with tempfile.TemporaryDirectory() as tmp:

    def run(*args):
        return subprocess.check_output([binary, *args], cwd=tmp, timeout=15)

    run("init")
    Path(tmp, "demo").write_bytes(b"abc" * 100000)
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        list(
            pool.map(
                lambda i: run("gc", "--apply") if i % 2 else run("checkpoint"),
                range(24),
            )
        )
    history = json.loads(run("history", "--json"))
    assert len(history) == 12
    for item in history:
        run("verify", item["id"])
    stats = json.loads(run("storage", "--json"))
    assert stats["logical_bytes"] == 3600000 and stats["physical_blob_bytes"] == 300000
    run("watch", "--max-ticks", "2", "--interval", "1")
    assert len(json.loads(run("history", "--json"))) == 12
    run("run", "true")
    run("fork", "demo")
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    termios.tcsetwinsize(slave, (32, 110))
    proc = subprocess.Popen(
        [binary, "ui", "--theme", "light"],
        cwd=tmp,
        stdin=slave,
        stdout=slave,
        stderr=slave,
        env={"PATH": os.environ["PATH"]},
    )
    data = bytearray()

    def drain():
        while select.select([master], [], [], 0.15)[0]:
            data.extend(os.read(master, 65536))

    drain()
    for key in b"1234567tr\t":
        os.write(master, bytes([key]))
        drain()
    for size in [(10, 34), (30, 90)]:
        termios.tcsetwinsize(slave, size)
        time.sleep(0.25)
        drain()
    os.write(master, b"\x03")
    drain()
    assert proc.wait(timeout=3) == 0 and termios.tcgetattr(slave) == before
    assert b"1049l" in data and b"light" in data
    Path("docs/development/evidence/dashboard.ansi").write_bytes(data)
    print("PTY and concurrent capture passed", len(data))
