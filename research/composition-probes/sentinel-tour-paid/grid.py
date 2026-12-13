"""Full, balanced, fresh-process confirmation grid on the available local machine."""

import csv
import hashlib
import os
import platform
import random
import subprocess
import sys
from pathlib import Path
from time import time

p = Path(__file__).resolve().parent
root = p.parents[2]
base = root / "target" / "sentinel-tour"
header = "mode route ms ticks hwm bytes blocks fold workers lazy window calls tours visits capacity".split()
source = Path(sys.argv[1]).resolve()
ref = Path(sys.argv[2]).resolve()
folder = Path(sys.argv[3])
modes = list(sys.argv[4]) if len(sys.argv) > 4 else list("SCT")
routes = sys.argv[5:] or ["seq", "w3", "d8"]
assert (
    hashlib.sha256(source.read_bytes()).hexdigest()
    == "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
)
assert (
    hashlib.sha256(ref.read_bytes()).hexdigest()
    == "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"
)
folder.mkdir(exist_ok=True, parents=True)


def cmd(*args):
    return subprocess.check_output(args, text=True, timeout=180).strip()


def child(mode, route, verify=False):
    program = base / ("stock" if mode == "S" else "paired")
    line = cmd(program, mode, route, source, *([ref] if verify else []))
    row = dict(zip(header, line.split("\t"), strict=True))
    assert row["mode"] == mode and row["route"] == route
    assert (row["bytes"], row["blocks"], row["fold"]) == (
        "838800784",
        "1724",
        "2207528678264994632",
    )
    if mode == "C":
        assert row["tours"] == "0"
    if mode in ("C", "T", "L") and route in ("seq", "w3"):
        assert int(row["calls"]) > 0
    if mode in ("T", "L") and int(row["calls"]) > 0:
        assert int(row["visits"]) > 0
    return row


def same(x):
    return tuple(x[k] for k in "workers lazy window".split())


with (folder / "host.txt").open("x") as f:
    for v in [
        cmd("git", "-C", root, "rev-parse", "HEAD"),
        cmd("rustc", "-vV"),
        platform.uname(),
        os.sched_getaffinity(0),
        next(
            s
            for s in Path("/proc/cpuinfo").read_text().splitlines()
            if s.startswith("model name")
        ),
        os.sysconf("SC_CLK_TCK"),
    ]:
        print(v, file=f)
    for file in ["cpu.max", "memory.max"]:
        v = Path("/sys/fs/cgroup") / file
        if v.exists():
            print(file, v.read_text().strip(), file=f)
    for a in ("stock", "paired"):
        print(a, hashlib.sha256((base / a).read_bytes()).hexdigest(), file=f)
with (folder / "check.tsv").open("x") as f:
    out = csv.DictWriter(f, fieldnames=header, delimiter="\t", lineterminator="\n")
    out.writeheader()
    checks = {}
    for route in routes:
        for mode in modes:
            row = child(mode, route, True)
            out.writerow(row)
            f.flush()
            checks[mode, route] = row
        assert len({same(checks[m, route]) for m in modes}) == 1
        print("checked", route, checks[modes[-1], route], flush=True)
rng = random.Random(2026121210)
with (folder / "observations.tsv").open("x") as f:
    out = csv.DictWriter(
        f,
        fieldnames=["round", "order", "utc_epoch", *header],
        delimiter="\t",
        lineterminator="\n",
    )
    out.writeheader()
    for b in range(3):
        orders = {}
        for route in routes:
            v = modes[:]
            rng.shuffle(v)
            orders[route] = v
        for i in range(len(modes)):
            r = len(modes) * b + i + 1
            schedule = routes[:]
            rng.shuffle(schedule)
            for route in schedule:
                v = orders[route]
                for j, mode in enumerate(v[i:] + v[:i]):
                    stamp = int(time())
                    row = child(mode, route)
                    c = checks[mode, route]
                    assert same(row) == same(c)
                    for field in ("visits", "tours", "calls"):
                        assert row[field] == c[field]
                    out.writerow({"round": r, "order": j, "utc_epoch": stamp, **row})
                    f.flush()
            print("round", r, flush=True)
