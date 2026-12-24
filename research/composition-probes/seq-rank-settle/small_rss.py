"""Isolate executable RSS above the parent floor. Never collect the probe's time."""

import csv
import hashlib
import os
from pathlib import Path
import resource
from statistics import median
import subprocess
import sys

from small import ARMS, NAMES
from upstream import B2, HERE

FIELDS = "input layout group arm parent_kib peak_kib".split()


def design():
    """Cycle all three positions using the same cases as the compatibility check."""
    for name in NAMES:
        for layout in ("default", "jcc"):
            for i, order in enumerate(("BPU", "PUB", "UBP")):
                for arm in order:
                    yield name, layout, i, arm


def digest(path):
    """Use a bounded read buffer, including on the large inputs."""
    h = hashlib.sha256()
    with path.open("rb") as f:
        for piece in iter(lambda: f.read(65536), b""):
            h.update(piece)
    return h.hexdigest()


def collect(root, output):
    """Check inputs and record executable identity, keeping the parent small."""
    os.sched_setaffinity(0, {4})
    pins = dict(
        line.split()[::-1] for line in (HERE / "results/inputs.sha256").read_text().splitlines()
    )
    pins["b2.bz2"] = B2
    for name in NAMES:
        p = root / "input" / (name + ".bz2")
        assert digest(p) == pins[p.name]
    for layout in ("default", "jcc"):
        for v in ARMS.values():
            path = root / f"{v}-{layout}/release/examples/seqprobe"
            print(layout, v, digest(path))
    with output.open("x") as f:
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        writer.writerow(FIELDS)
        for name, layout, i, arm in design():
            exe = root / f"{ARMS[arm]}-{layout}/release/examples/seqprobe"
            data = root / "input" / (name + ".bz2")
            parent = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
            with subprocess.Popen(
                [exe, data, "read", "0", "0" if arm == "B" else "3"], stdout=subprocess.DEVNULL
            ) as p:
                _, status, usage = os.wait4(p.pid, 0)
                p.returncode = os.waitstatus_to_exitcode(status)
                if p.returncode or usage.ru_maxrss <= parent:
                    raise RuntimeError((p.returncode, parent, usage.ru_maxrss))
            writer.writerow([name, layout, i, arm, parent, usage.ru_maxrss])
            f.flush()


def report(path):
    """Print medians of KiB and median paired ratios against B."""
    seen = {}
    with path.open() as f:
        for r, key in zip(csv.DictReader(f, delimiter="\t"), design(), strict=True):
            assert tuple(r[k] for k in FIELDS[:4]) == tuple(map(str, key))
            assert int(r["peak_kib"]) > int(r["parent_kib"])
            seen[key] = int(r["peak_kib"])
    for name in NAMES:
        for layout in ("default", "jcc"):
            by_arm = {a: [seen[name, layout, i, a] for i in range(3)] for a in ARMS}
            ratios = [
                median(y / x for y, x in zip(by_arm[a], by_arm["B"], strict=True)) for a in "PU"
            ]
            print(name, layout, *(median(by_arm[a]) for a in ARMS), *(f"{q:.5f}" for q in ratios))


if __name__ == "__main__":
    if not __debug__:
        sys.exit("requires assertions")
    if len(sys.argv) == 2:
        report(Path(sys.argv[1]))
    elif len(sys.argv) == 3:
        collect(Path(sys.argv[1]).resolve(), Path(sys.argv[2]))
    else:
        sys.exit("small_rss.py [WORK] PEAK_TSV")
