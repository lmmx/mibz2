"""Untimed Linux address-space regression probe. Limit only the decoder subprocess.

Replay 39bc105bb927e1b77f5f3afe54dcfa71df0b08bb, diagnostics/pressure.py,
at both widths against a standalone child of the exact transfer build."""

import argparse
import base64
import bz2
import hashlib
import os
from pathlib import Path
import random
import resource
import subprocess
import tempfile


def limits():
    cap = ARGS.limit_mib << 20
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_AS, (cap, cap))


def check(arm, path, expected, width):
    proc = subprocess.Popen(
        [ARGS.binary, arm, path, str(width)],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        preexec_fn=limits,
        env={**os.environ, "MALLOC_ARENA_MAX": "2"},
    )
    with proc:
        actual = hashlib.file_digest(proc.stdout, "sha256").hexdigest()
        info = proc.stderr.read().decode().strip().replace("\n", " ")
        rc = proc.wait(timeout=90)
    print(f"{path.stem} {width}T {arm} exit={rc} {info}", flush=True)
    if rc == 0 and actual != expected:
        raise ValueError("wrong bytes")
    if arm == "shipped" and rc != 0:
        raise ValueError("no successful public control")
    return rc == 0


def probe(directory, size, level):
    raw = base64.b64encode(random.Random(3430).randbytes(3 * size // 4))
    stream = bz2.compress(raw, compresslevel=level)
    count = (80 << 20) // size
    assert len(raw) == size
    assert count * size == 80 << 20
    expected = hashlib.sha256()
    path = directory / f"level{level}-{size >> 10}KiB.bz2"
    with path.open("wb") as fh:
        for _ in range(count):
            fh.write(stream)
            expected.update(raw)
    print(f"{path.stem} input={path.stat().st_size} compressed bytes", flush=True)
    ok = True
    for width in (4, 10):
        for arm in ("shipped", "placed", "recover"):
            ok = check(arm, path, expected.hexdigest(), width) and ok
    path.unlink()
    return ok


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--limit-mib", type=int, default=680)
    ARGS = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        result = [
            probe(Path(tmp), size, level)
            for size, level in [(1 << 20, 9), (1 << 20, 1), (64 << 10, 9)]
        ]
    if not all(result):
        raise SystemExit("research arm exceeds the control envelope")
