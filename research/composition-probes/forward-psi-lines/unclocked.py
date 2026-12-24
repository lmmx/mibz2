"""Compare the actual uninstrumented streaming builds on the serial and parallel damage set."""

import hashlib
from pathlib import Path
import subprocess as sp
import sys
import tempfile

from oracle import driver

root = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(dir=root) as storage:
    tmp = Path(storage)
    sp.run([sys.executable, "-c", driver.harness("corrupt.py"), tmp], check=True)
    inputs = sorted(tmp.glob("*.bz2"))
    assert len(inputs) == 150
    for variant in ["base", "strip"]:
        transcript = tmp / variant
        with transcript.open("wb") as f:
            sp.run([root / (variant + "-errors"), *inputs], check=True, stdout=f)
        with transcript.open("rb") as f:
            digest = hashlib.file_digest(f, "sha256").hexdigest()
        print(variant, len(inputs), transcript.stat().st_size, digest)
        assert digest == "64836b3e1d61f2414d48eb777351f17ad27ebcfbcc8e558bfb719336df21e123"
    sp.run(["cmp", tmp / "base", tmp / "strip"], check=True)
