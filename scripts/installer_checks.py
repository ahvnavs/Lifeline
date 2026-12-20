import hashlib
import io
import os
import platform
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
    a = d / (
        "lifeline-linux-x86_64.tar.gz"
        if platform.system() == "Linux"
        else "lifeline-macos-aarch64.tar.gz"
    )

    def archive(name, kind=tarfile.REGTYPE):
        with tarfile.open(a, "w:gz") as f:
            h = tarfile.TarInfo(name)
            h.type = kind
            h.linkname = "other" if kind != tarfile.REGTYPE else ""
            h.size = 3
            f.addfile(h, io.BytesIO(b"abc"))
        Path(str(a) + ".sha256").write_text(
            hashlib.sha256(a.read_bytes()).hexdigest() + "  " + a.name + "\n"
        )

    for kind in [tarfile.SYMTYPE, tarfile.LNKTYPE]:
        archive("lifeline", kind)
        test()
    archive(str(d / "absolute"))
    test()
    assert not (d / "absolute").exists()
    archive("lifeline")
    side = Path(str(a) + ".sha256")
    side.unlink()
    test()
    for invalid in ["bad", "0" * 64 + "  " + a.name]:
        side.write_text(invalid)
        test()
    a.write_bytes(b"bad")
    side.write_text(hashlib.sha256(a.read_bytes()).hexdigest() + "  " + a.name)
    test()
    uname = d / "uname"
    for system, arch in [("Other", "x86_64"), ("Linux", "unknown")]:
        uname.write_text(
            f'#!/bin/sh\nif [ "$1" = "-s" ]; then echo {system}; else echo {arch}; fi\n'
        )
        uname.chmod(0o700)
        archive("lifeline")
        test()
    uname.unlink()
    archive("../invalid")
    test()
    archive("lifeline")
    a.write_bytes(b"corrupt")
    test()
    archive("lifeline")
    # Fail at the final link and simulate termination before publication.
    link = d / "ln"
    link.write_text("#!/bin/sh\nkill -KILL $PPID\nexit 1\n")
    link.chmod(0o700)
    test()
    assert not (d / "bin/lifeline").exists()
    link.unlink()
    if os.geteuid() != 0:
        (d / "bin").chmod(0o500)
        try:
            test()
        finally:
            (d / "bin").chmod(0o700)
    test(True)
    test()
    assert (d / "bin/lifeline").read_bytes() == b"abc"
    (d / "bin/lifeline").unlink()
    test(True)
    assert (d / "bin/lifeline").read_bytes() == b"abc"
    env["LIFELINE_INSTALL_DIR"] = str(curl)
    test()
    env["LIFELINE_VERSION"] = "v1.2.3x"
    test()
    print("installer failures passed")
