"""Three independent Linux release trials. RSS in KiB and durations in seconds."""

import json
import platform
import resource
import subprocess
import tempfile
import time
from pathlib import Path

exe = Path("target/release/lifeline").resolve()
print(
    platform.system(),
    platform.machine(),
    platform.release(),
    subprocess.check_output([exe, "--version"]).decode().strip(),
)
for count, size in [(20, 1024), (2000, 512), (1, 32 * 1024 * 1024)]:
    for trial in range(3):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            timings = []

            def op(*args, root=root, timings=timings):
                start = time.perf_counter()
                result = json.loads(
                    subprocess.check_output(
                        [exe, "--json", *args], cwd=root, timeout=120
                    )
                )
                timings.append(round(time.perf_counter() - start, 4))
                return result

            op("init")
            for i in range(count):
                (root / str(i)).write_bytes(i.to_bytes(4, "little") + bytes(size - 4))
            key = op("checkpoint")["id"]
            op("checkpoint")
            op("verify", key)
            (root / "0").write_bytes(b"edit")
            op("restore", key)
            assert (root / "0").stat().st_size == size
            info = op("storage")
            assert info["physical_blob_bytes"] == count * size + 4
            print(
                count,
                size,
                trial,
                timings[1:],
                info["logical_bytes"],
                info["physical_blob_bytes"],
                resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss,
                flush=True,
            )
