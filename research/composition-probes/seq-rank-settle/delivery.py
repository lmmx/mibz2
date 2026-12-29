"""Untimed streamed byte checks for U on the prior guards and distinct input."""

from contextlib import ExitStack
import hashlib
from pathlib import Path
import subprocess
import sys

from small_rss import digest
from upstream import HERE


def compare(root, inputs):
    """Read at most one MiB per child at once. Require exact bytes, EOF and successful exits."""
    pins = dict(
        line.split()[::-1] for line in (HERE / "results/inputs.sha256").read_text().splitlines()
    )
    for case in ("runs", "onebyte", "pattern", "records", "random", "distinct"):
        path = inputs / (case + ".bz2")
        if digest(path) != pins[path.name]:
            raise ValueError(path)
        h = hashlib.sha256()
        size = 0
        with ExitStack() as ctx:
            procs = [
                ctx.enter_context(subprocess.Popen(["bzip2", "-dc", path], stdout=subprocess.PIPE))
            ]
            for layout in ("default", "jcc"):
                exe = root / f"upstream-{layout}/release/examples/seqcat"
                source = ctx.enter_context(path.open("rb"))
                procs.append(
                    ctx.enter_context(subprocess.Popen([exe], stdin=source, stdout=subprocess.PIPE))
                )
            while True:
                piece = procs[0].stdout.read(1 << 20)
                if any(p.stdout.read(1 << 20) != piece for p in procs[1:]):
                    raise ValueError((case, size))
                if not piece:
                    break
                h.update(piece)
                size += len(piece)
            if not size or any(p.wait() for p in procs):
                raise ValueError(case)
        print(case, size, h.hexdigest(), "exact U both layouts", flush=True)


if __name__ == "__main__":
    compare(Path(sys.argv[1]), Path(sys.argv[2]))
