#!/usr/bin/env python3
"""Save just the observations including strict failures, without executables or inputs."""

from io import BytesIO
from pathlib import Path
import sys
import tarfile

from collect import ROLES, folder, inputs, local


def members(root):
    """Only the certificates, profiler output, and block witnesses."""
    for cell in ROLES:
        for name in ("checked", "ir", "trace"):
            yield folder(root, *cell) / name
    for layout in local.LAYOUTS:
        for item in local.COUNTED:
            for ext in ("", ".lanes"):
                yield root / "out" / f"mask-{layout}" / (item + ext)


def archive(root, dest):
    """Require every selected byte to come back unchanged."""
    files = {str(p.relative_to(root)): p for p in members(root)}
    assert len(files) == 56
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
    archive(*map(Path, sys.argv[1:]))
