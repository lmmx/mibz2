"""Each release's paired step on the i9, from bench/release-scaling's archived runs.

    python3 -I docs/journal/2026-12-17-performance-model-proposal/releases.py bench/release-scaling

Writes one TSV row per release and thread count: the median wall and CPU time, and the paired
geometric-mean ratio to the previous release timed in the same run, with its 95% t interval on
log ratios. `step` is the wall ratio's reading: faster or slower when the interval excludes 1,
else none. The intervals are per cell, with no correction for the number of cells.
"""

import json
import math
import statistics
import sys
from collections import defaultdict
from pathlib import Path

CORPUS = "wikidata"
THREADS = (1, 4, 8, 10, 20)
# two-sided 95% points of Student's t, by degrees of freedom
T95 = {2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262}


def ratio(new, old):
    """The paired geometric-mean ratio over the rounds both arms ran, and its 95% interval."""
    logs = [math.log(new[r] / old[r]) for r in sorted(new.keys() & old.keys())]
    mean = statistics.mean(logs)
    half = T95[len(logs) - 1] * statistics.stdev(logs) / math.sqrt(len(logs))
    return math.exp(mean), math.exp(mean - half), math.exp(mean + half)


def main(root):
    """Print the table for every run directory under `root`."""
    releases = []
    for run in Path(root).iterdir():
        arms = json.loads((run / "meta.json").read_text())["arms"]
        version = arms["mibz2"]
        previous, name = next((a, v) for a, v in arms.items() if a.startswith("mibz2@"))
        wall, cpu = defaultdict(dict), defaultdict(dict)
        for line in (run / "runs.jsonl").read_text().splitlines():
            row = json.loads(line)
            if row["corpus"] == CORPUS and row.get("termination", "success") == "success":
                key = row["threads"], row["arm"]
                wall[key][row["round"]] = row["wall"]
                cpu[key][row["round"]] = row["cpu"]
        releases.append((version, name, previous, wall, cpu))
    releases.sort(key=lambda r: [int(x) for x in r[0].split(".")])
    print(
        "release\tprevious\tthreads\twall_ms\tcpu_ms\twall_ratio\tlo\thi\tcpu_ratio\tlo\thi\tstep"
    )
    for version, name, previous, wall, cpu in releases:
        for t in THREADS:
            new, old = (t, "mibz2"), (t, previous)
            if not wall[new] or not wall[old]:
                continue
            w, c = ratio(wall[new], wall[old]), ratio(cpu[new], cpu[old])
            step = "faster" if w[2] < 1 else "slower" if w[1] > 1 else "none"
            medians = [1e3 * statistics.median(x[new].values()) for x in (wall, cpu)]
            cells = [f"{m:.1f}" for m in medians] + [f"{x:.4f}" for x in (*w, *c)]
            print("\t".join([version, name, str(t), *cells, step]))


if __name__ == "__main__":
    main(sys.argv[1])
