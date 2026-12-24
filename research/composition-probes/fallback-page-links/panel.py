"""Fresh processes, equal placement, complete read and equality. See PLAN.md."""

import csv
import math
from pathlib import Path
import random
import statistics as st
import subprocess as sp
import sys

scratch, path, n, inputs, threads, variants = sys.argv[1:]
scratch = Path(scratch).resolve()
order = random.Random(39234004)
n = int(n)
critical = {5: 2.77645, 6: 2.57058, 8: 2.36463, 10: 2.26216, 12: 2.20099, 16: 2.13145, 20: 2.09303}[
    n
]


def ratio(a, b):
    """Estimate the paired geometric ratio and its two-sided 95% interval."""
    log = [math.log(x / y) for x, y in zip(a, b, strict=True)]
    m = st.mean(log)
    d = critical * st.stdev(log) / math.sqrt(len(log))
    return "%.4f [%.4f,%.4f]" % tuple(math.exp(x) for x in (m, m - d, m + d))


def run(writer, name, w):
    """Read complete outputs and write a balanced set of fresh-process observations."""
    ref = scratch / "data" / (name + ".out")
    arms = ["base", "aa", *variants.split(",")]
    rows = {a: [] for a in arms}
    for i in range(n):
        if i % 2 == 0:
            order.shuffle(arms)
        else:
            arms.reverse()
        for j, a in enumerate(arms):
            exe = scratch / ("base" if a == "aa" else a)
            result = sp.run(
                [exe, ref.with_suffix(".bz2"), w, str(ref.stat().st_size), ref],
                check=True,
                capture_output=True,
                text=True,
            )
            values = list(map(int, result.stdout.split()))
            assert len(values) == 6 and values[2] == ref.stat().st_size
            rows[a].append(values)
            writer.writerow([name, w, i, j, a, *values])
            f.flush()
    assert len({row[1] for rr in rows.values() for row in rr}) == 1
    for arm in rows:
        if arm == "base":
            continue
        print(
            name,
            w,
            arm,
            "wall",
            ratio([r[0] for r in rows[arm]], [r[0] for r in rows["base"]]),
            "median ticks",
            st.median(r[3] for r in rows[arm]),
            st.median(r[3] for r in rows["base"]),
            flush=True,
        )


with open(path, "x") as f:
    wr = csv.writer(f, delimiter="\t", lineterminator="\n")
    wr.writerow(
        "input request round position arm wall_ns threads bytes ticks faults rss_kib".split()
    )
    for workers in threads.split(","):
        for label in inputs.split(","):
            run(wr, label, workers)
