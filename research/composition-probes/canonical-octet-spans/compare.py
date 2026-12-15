"""Bit, patch and symbol check followed by paired process costs."""

import argparse
import csv
import hashlib
import math
import random
import resource
import statistics
import subprocess as sp
import tempfile
import time
from pathlib import Path

NAMES = ("random", "records", "text", "wiki")


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def cpu():
    v = resource.getrusage(resource.RUSAGE_CHILDREN)
    return v.ru_utime + v.ru_stime


def samples(tools, base, part, path, verify_only=False):
    assert __debug__ and part in ("train", "hold")
    checks = {}
    bins = {k: sha(v) for k, v in tools.items()}
    assert len(tools) == len(set(bins.values())) and "stock" in bins
    for k, v in bins.items():
        print(k, v, flush=True)
    runs = 8 if part == "train" else 16
    reps = 10 if part == "train" else 1
    with tempfile.TemporaryDirectory(dir=path.parent) as td:
        for name in NAMES:
            f = base / name
            bound, blocks, _ = map(
                int, sp.check_output([tools["stock"], f, "32", "4", "1"]).split()
            )
            assert blocks == 4
            v = Path(td) / name
            if part == "train":
                # Enough lookahead for the stock fast refill. Same prefix for all builds.
                with f.open("rb") as g:
                    v.write_bytes(g.read((bound + 7) // 8 + 16))
                start, limit = "32", "4"
            else:
                v.symlink_to(f.resolve())
                start, limit = str(bound), "1000000"
            expected = None
            for k, binary in tools.items():
                cmd = ["taskset", "-c", "2", binary, v, start, limit]
                with (Path(td) / "state").open("wb") as out:
                    sp.run([*cmd, "0"], check=True, stdout=out, timeout=20)
                got = sha(Path(td) / "state")
                brief = sp.check_output([*cmd, "1"], timeout=20)
                assert int(brief.split()[1]) > 0
                if expected is None:
                    expected = (got, brief)
                assert expected == (got, brief), (name, k, got, brief, expected)
                checks[name, k] = (cmd, brief)
            print(
                "verified",
                name,
                sha(v),
                expected[0],
                expected[1].decode().strip(),
                flush=True,
            )
        if verify_only:
            return
        rng = random.Random(528415 + int(part == "hold"))
        orders = {n: [] for n in NAMES}
        for _ in range(runs // 2):
            for n in NAMES:
                row = rng.sample(list(tools), len(tools))
                orders[n].extend([row, row[::-1]])
        with path.open("x") as output:
            w = csv.writer(output, delimiter="\t", lineterminator="\n")
            w.writerow(["name", "round", "role", "cpu", "wall"])
            for i in range(runs):
                for name in rng.sample(NAMES, len(NAMES)):
                    for role in orders[name][i]:
                        cmd, brief = checks[name, role]
                        c = cpu()
                        t = time.perf_counter()
                        line = sp.check_output([*cmd, str(reps)], timeout=20)
                        wall = time.perf_counter() - t
                        used = cpu() - c
                        assert line == brief and used > 0
                        w.writerow([name, i, role, f"{used:.9f}", f"{wall:.9f}"])
                        output.flush()
        assert bins == {k: sha(v) for k, v in tools.items()}


def score(path):
    with path.open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    roles = sorted({r["role"] for r in rows})
    n = len(rows) // (4 * len(roles))
    assert n in (8, 16) and len(rows) == n * 4 * len(roles)
    grid = {(r["name"], r["role"], int(r["round"])): r for r in rows}
    assert len(grid) == len(rows)
    for name in NAMES:
        for m in ("cpu", "wall"):
            for role in roles:
                if role == "stock":
                    continue
                x, y = (
                    [float(grid[name, a, i][m]) for i in range(n)]
                    for a in (role, "stock")
                )
                z = [math.log(p / q) for p, q in zip(x, y, strict=True)]
                h = (
                    {8: 2.3646243, 16: 2.1314495}[n]
                    * statistics.stdev(z)
                    / math.sqrt(n)
                )
                c = statistics.mean(z)
                print(
                    name,
                    role,
                    m,
                    *(
                        f"{u:.6f}"
                        for u in [
                            statistics.median(x),
                            statistics.median(y),
                            *[math.exp(k) for k in (c, c - h, c + h)],
                        ]
                    ),
                )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("--part", choices=["train", "hold"])
    p.add_argument("--base", type=Path)
    p.add_argument("--inputs", type=Path)
    p.add_argument("--roles", nargs="+", default=["stock", "mask"])
    p.add_argument("--verify-only", action="store_true")
    a = p.parse_args()
    if a.part:
        samples(
            {k: a.base / k / "probe" for k in a.roles},
            a.inputs,
            a.part,
            a.output,
            a.verify_only,
        )
    if not a.verify_only:
        score(a.output)
