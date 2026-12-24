"""Demonstrate the sticky CRC test can catch a missing clear in a disposable debug tree."""

import bz2
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from small_audit import patch
from upstream import HERE, populate


def check(src):
    """The intentionally broken reader must fail on fill_buf after a block error."""
    with tempfile.TemporaryDirectory() as tmp:
        dest = Path(tmp) / "negative"
        populate(dest)
        reader = dest / "src/read.rs"
        patch(
            reader,
            "Some(crc) => {\n                            self.out.clear();\n                            Err(ErrorKind::BlockCrc {",
            "Some(crc) => {\n                            Err(ErrorKind::BlockCrc {",
        )
        shutil.copy(HERE / "bufcheck.rs", dest / "examples")
        plain = bz2.BZ2Decompressor().decompress(src.read_bytes(), max_length=99000)
        (dest / "plain").write_bytes(plain)
        (dest / "member").write_bytes(bz2.compress(plain, compresslevel=1))
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "-j2",
                "--example",
                "bufcheck",
                "--target-dir",
                "target",
            ],
            cwd=dest,
            check=True,
        )
        res = subprocess.run(
            ["target/debug/examples/bufcheck", "member", "plain"],
            cwd=dest,
            capture_output=True,
            text=True,
        )
        reason = "fill_buf exposed 99000 bytes after CRC error"
        if not res.returncode or reason not in res.stderr:
            raise ValueError((res.returncode, res.stderr[:1024]))
        print("Negative control correctly rejected:", reason)


if __name__ == "__main__":
    check(Path(sys.argv[1]))
