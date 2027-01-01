"""Collect in isolated processes. No target timing without a committed forecast."""
import gzip
import json
import platform
from pathlib import Path
import random
import subprocess as sp
import sys
from datetime import datetime, timezone

from fixtures import TRAIN, TEST, STOCK, DATA, feed, sha
from build import TAG

EXPERIMENT = Path("work/experiment/target/release/examples/probe")
ARMS = ("control", "scan", "worker", "consumer", "narrow", "joint", "straggler")
CONTRASTS = [("control", a) for a in ARMS[1:]] + [("joint", "scan")]
CELLS = {"train": [(f, w) for f in TRAIN for w in (2, 4)],
         "test": [(f, w) for f in TEST for w in (1, 3, 5)]}


def git(*args):
    return sp.check_output(["git", *args], text=True).strip()


def check_freeze():
    f = Path("forecast.json")
    assert git("ls-files", "--error-unmatch", f.name)
    assert not git("status", "--porcelain", "--", ".")
    frozen = json.loads(f.read_text())
    assert set(frozen) == {f"{name}-{w}" for name, w in CELLS["test"]}
    assert all(set(arms) == set(ARMS) for arms in frozen.values())
    return sha(f.read_bytes())


def get_call(name, w, arm, trace, n):
    binary = STOCK if arm == "stock" else EXPERIMENT
    slots = w if arm == "narrow" else w * 4
    args = [binary, *feed(name), str(w), str(slots), arm, "trace" if trace else "off"]
    lines = sp.check_output(args, text=True, timeout=30).splitlines()
    wall = lines.pop(0).split()
    assert wall[0] == "wall" and int(wall[-1]) == n
    row = dict(zip(("built", "last", "eof", "wall", "out", "reads"), map(int, wall[1:]), strict=True))
    assert row["built"] <= row["last"] <= row["eof"] <= row["wall"]
    if arm != "stock":
        paid = lines.pop(0).split()
        assert paid[0] == "dose"
        row["dose"] = list(map(int, paid[1:]))
        for a, b in zip(row["dose"], dose_ns(arm, n), strict=True):
            assert a >= b and (b or not a)
    assert bool(lines) == trace
    if trace:
        row["events"] = lines
    return row


def dose_ns(arm, n):
    return (650000 * n if arm in ("scan", "joint") else 0,
            1000000 * n if arm in ("worker", "joint") else
            8000000 * ((n + 15) // 16) if arm == "straggler" else 0,
            1350000 * n if arm == "consumer" else 0)


def main(split):
    forecast = check_freeze() if split == "test" else None
    shapes = json.loads((DATA / "shapes.json").read_text())
    for name in (TRAIN if split == "train" else TEST):
        for path, key in zip(feed(name), ("compressed", "decoded")):
            assert sha(path.read_bytes()) == shapes[name][key]
    cpu = next(x for x in Path("/proc/cpuinfo").read_text().splitlines() if "model name" in x)
    assert "i9-" not in cpu
    meta = dict(commit=git("rev-parse", "HEAD"), release=TAG, forecast=forecast,
                start=datetime.now(timezone.utc).isoformat(), cpu=cpu, system=platform.platform(),
                cpu_max=Path("/sys/fs/cgroup/cpu.max").read_text().strip(),
                rust=sp.check_output(["rustc", "-V"], text=True).strip(),
                binaries={p.parts[1]: sha(p.read_bytes()) for p in (STOCK, EXPERIMENT)})
    rng = random.Random(4232)
    todo = []
    cells = CELLS[split].copy()
    for r in range(7):
        rng.shuffle(cells)
        for name, w in cells:
            arms = [*ARMS, "stock"]
            rng.shuffle(arms)
            todo.extend((name, w, arm, r, False) for arm in arms)
    for r in range(12 if split == "train" else 1):
        for name, w in cells:
            for arm in (ARMS if r == 0 else ["control"]):
                todo.append((name, w, arm, r, True))
    path = DATA / (split + ".jsonl.gz")
    with gzip.open(path, "xt", compresslevel=6) as dst:
        print(json.dumps(meta), file=dst)
        for i, (name, w, arm, r, trace) in enumerate(todo):
            if i % 25 == 0:
                print(i, len(todo), name, w, arm, flush=True)
            row = get_call(name, w, arm, trace, len(shapes[name]["blocks"]))
            print(json.dumps(dict(name=name, w=w, arm=arm, r=r, **row)), file=dst, flush=True)


if __name__ == "__main__":
    main(sys.argv[1])
