#!/usr/bin/env python3
"""Retain the exact Callgrind records and selected disassembly, no corpora or executables."""
import argparse
import hashlib
import io
from pathlib import Path
import tarfile

from local import ARMS, COUNTED, LAYOUTS


def inputs(out, bare_only):
    for b in LAYOUTS:
        for arm in ARMS:
            if not bare_only:
                for item in COUNTED:
                    for name in ("ir", "trace"):
                        yield out/f"count-{b}-{arm}-{item}"/name
            yield out/f"dis-{'bare' if bare_only else 'prof'}-{b}"/f"{arm}.dis"


def pack(out, dest, bare_only):
    with tarfile.open(dest, "x:xz", preset=6) as tar:
        for path in inputs(out, bare_only):
            blob = path.read_bytes()
            member = tarfile.TarInfo(str(path.relative_to(out)))
            member.size = len(blob)
            tar.addfile(member, io.BytesIO(blob))
    with tarfile.open(dest, "r:xz") as tar:
        expected = {str(p.relative_to(out)): p for p in inputs(out, bare_only)}
        assert sorted(tar.getnames()) == sorted(expected)
        for m in tar:
            assert tar.extractfile(m).read() == expected[m.name].read_bytes()
    print(hashlib.sha256(dest.read_bytes()).hexdigest(), dest.name)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("dest", type=Path)
    p.add_argument("--bare", action="store_true")
    a = p.parse_args()
    pack(a.root/"out", a.dest, a.bare)
