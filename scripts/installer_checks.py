import hashlib
import io
import os
import subprocess
import tarfile
import tempfile
from pathlib import Path

with tempfile.TemporaryDirectory() as t:
    d = Path(t)
    curl = d / "curl"
    curl.write_text("""#!/bin/sh
while [ "$1" != "-o" ];do shift;done
cp "$FIX/$(basename "$2")" "$2"
""")
    curl.chmod(0o700)
    env = dict(
        os.environ,
        PATH=t + ":" + os.environ["PATH"],
        FIX=t,
        LIFELINE_VERSION="v0.1.1",
        LIFELINE_INSTALL_DIR=t + "/bin",
    )

    def test(ok=False):
        out = subprocess.run(
            ["sh", "scripts/install.sh"], env=env, check=False, capture_output=True
        )
        assert (out.returncode == 0) == ok, out

    test()
    a = d / "lifeline-linux-x86_64.tar.gz"

    def archive(name):
        with tarfile.open(a, "w:gz") as f:
            h = tarfile.TarInfo(name)
            h.size = 3
            f.addfile(h, io.BytesIO(b"abc"))
        Path(str(a) + ".sha256").write_text(
            hashlib.sha256(a.read_bytes()).hexdigest() + "  " + a.name + "\n"
        )

    archive("../invalid")
    test()
    archive("lifeline")
    a.write_bytes(b"corrupt")
    test()
    archive("lifeline")
    test(True)
    test()
    assert (d / "bin/lifeline").read_bytes() == b"abc"
    env["LIFELINE_INSTALL_DIR"] = str(curl)
    test()
    env["LIFELINE_VERSION"] = "v1.2.3x"
    test()
    print("installer failures passed")
