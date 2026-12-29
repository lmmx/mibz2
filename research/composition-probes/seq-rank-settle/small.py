"""Frozen compatibility check. One fresh, pinned reader per observation."""

import csv
from itertools import permutations
import os
from pathlib import Path
from statistics import median
import subprocess
import sys

from score import interval
from upstream import files

NAMES = ("b2", "wikidata", "text")
LENGTHS = {"b2": 209700196, "wikidata": 209700196, "text": 55563809}
ARMS = {"B": "base", "P": "lazy", "U": "upstream"}
ORDERS = list(permutations(ARMS))
FIELDS = "input layout group position arm ns bytes peak_kib user_s sys_s faults steal_ticks".split()


def stream():
    """Every order and its reverse. Alternate layout priority independently of input."""
    for name in NAMES:
        for i in range(24):
            for layout in ("jcc", "default") if i % 2 else ("default", "jcc"):
                order = ORDERS[i % 6]
                for j, arm in enumerate(order + order[::-1]):
                    yield name, layout, i, j, arm


def steal():
    """Total CPU 4 steal ticks for diagnostics, not a wall-time adjustment."""
    return int(
        next(
            r for r in Path("/proc/stat").read_text().splitlines() if r.startswith("cpu4 ")
        ).split()[8]
    )


def run(root, path):
    """Execute the entire fixed grid once, never resuming a partial table."""
    files(root / "input")
    os.sched_setaffinity(0, {4})
    with path.open("x") as fp:
        writer = csv.writer(fp, delimiter="\t", lineterminator="\n")
        writer.writerow(FIELDS)
        for name, layout, i, j, arm in stream():
            if j == 0:
                print(name, layout, i, flush=True)
            exe = root / f"{ARMS[arm]}-{layout}/release/examples/seqprobe"
            num = "0" if arm == "B" else "3"
            before = steal()
            with subprocess.Popen(
                [exe, root / "input" / (name + ".bz2"), "read", "0", num], stdout=subprocess.PIPE
            ) as p:
                info = p.stdout.read().decode().strip().split("\t")
                _, status, u = os.wait4(p.pid, 0)
                p.returncode = os.waitstatus_to_exitcode(status)
                if (
                    p.returncode
                    or len(info) != 6
                    or info[1:4] != ["read", "0", num]
                    or int(info[5]) != LENGTHS[name]
                ):
                    raise RuntimeError((p.returncode, info))
            writer.writerow(
                [
                    name,
                    layout,
                    i,
                    j,
                    arm,
                    *info[4:],
                    u.ru_maxrss,
                    u.ru_utime,
                    u.ru_stime,
                    u.ru_minflt,
                    steal() - before,
                ]
            )
            fp.flush()


def score(path):
    """Ratios and absolute costs use the same unit of pairing, a complete six-call group."""
    groups = {}
    with path.open() as f:
        for row, key in zip(csv.DictReader(f, delimiter="\t"), stream(), strict=True):
            name, layout, i, j, arm = key
            assert tuple(row[k] for k in FIELDS[:5]) == tuple(map(str, key))
            assert int(row["bytes"]) == LENGTHS[name]
            for k in ("ns", "peak_kib", "faults"):
                assert int(row[k]) > 0
            groups.setdefault((name, layout, i), []).append(row)
    print(
        "input layout ratio pairs control_ms trial_ms median lo hi saved_ms peak_ratio fault_ratio user_ratio sys_ratio".replace(
            " ", "\t"
        )
    )
    for name in NAMES:
        for layout in ("default", "jcc"):
            for trial, ctrl in ("PB", "UB", "UP"):

                def values(field, which):
                    return [
                        sum(float(r[field]) for r in groups[name, layout, i] if r["arm"] == which)
                        for i in range(24)
                    ]

                def pairs(field):
                    return list(zip(values(field, trial), values(field, ctrl), strict=True))

                def ratios(field):
                    return [y / x for y, x in pairs(field) if x > 0]

                t = pairs("ns")
                d = [median(values("ns", a)) / 2e6 for a in (ctrl, trial)]
                d.extend(interval(ratios("ns")))
                d.append(median((x - y) / 2e6 for y, x in t))
                d.extend(median(ratios(k)) for k in ("peak_kib", "faults", "user_s", "sys_s"))
                print(name, layout, trial + "/" + ctrl, len(t), *(f"{v:.5f}" for v in d), sep="\t")


if __name__ == "__main__":
    if not __debug__:
        raise ValueError("run with assertions enabled")
    if len(sys.argv) == 2:
        score(Path(sys.argv[1]))
    elif len(sys.argv) == 3:
        run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]))
    else:
        sys.exit("small.py [BUILD_DIRECTORY] SMALL_TSV")
