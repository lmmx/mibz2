#!/usr/bin/env python3
"""Save just the observations including strict failures, without executables or inputs."""

from io import BytesIO
from pathlib import Path
import sys
import tarfile

from collect import ROLES, folder, inputs, local


def members(root, scope):
    """Only the certificates, profiler output, and block witnesses."""
    if scope == "stock":
        for layout in local.LAYOUTS:
            for item in inputs.PRIMARY + inputs.GUARDS:
                for arm in local.ARMS:
                    yield root / "out" / f"stock-{layout}" / f"{item}-{arm}"
        return
    if scope == "recycle":
        for layout in local.LAYOUTS:
            for arm in local.ARMS:
                d = root / "out" / f"recycle-{layout}-{arm}"
                for item in ("wikidata", "wikidata-x4", "held-256"):
                    for w in (1, 8, 10, 20):
                        yield d / f"{item}-{w}"
                yield d / "wikidata-distinct-10"
        return
    for cell in ROLES:
        for name in ("checked", "ir", "trace"):
            yield folder(root, *cell, scope=scope) / name
    if scope == "consumer":
        return
    for layout in local.LAYOUTS:
        for item in local.COUNTED:
            for ext in ("", ".lanes"):
                yield root / "out" / f"mask-{layout}" / (item + ext)


def archive(root, dest, scope="cache"):
    """Require every selected byte to come back unchanged."""
    files = {str(p.relative_to(root)): p for p in members(root, scope)}
    assert len(files) == dict(cache=56, consumer=48, stock=40, recycle=52)[scope]
    with tarfile.open(dest, "x:xz", preset=6) as tar:
        for name, path in sorted(files.items()):
            blob = path.read_bytes()
            member = tarfile.TarInfo(name)
            member.size = len(blob)
            tar.addfile(member, BytesIO(blob))
    with tarfile.open(dest, "r:xz") as tar:
        assert tar.getnames() == sorted(files)
        for m in tar:
            assert tar.extractfile(m).read() == files[m.name].read_bytes()
    print(len(files), dest.name, dest.stat().st_size, inputs.digest(dest))


if __name__ == "__main__":
    assert __debug__
    assert len(sys.argv) in (3, 4)
    archive(Path(sys.argv[1]), Path(sys.argv[2]), *sys.argv[3:])
