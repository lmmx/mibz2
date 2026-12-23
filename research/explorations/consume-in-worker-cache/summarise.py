#!/usr/bin/env python3
"""summarise.py TIMING.tsv [FLOOR]: per (build, corpus, W, consumer) the median wall of every
arm, the cb ratio against the baseline (the faster of dp+seq and dp+par by median wall), its
paired per-round ratio median with a 95% bootstrap interval, and the frozen verdict
(PREDICTION.md): pass < 1 - FLOOR, regression > 1 + FLOOR, else null. Also cb0/dp (the
destination alone), lent/baseline, minor faults and sys time per arm."""
import csv
import random
import statistics
import sys
from collections import defaultdict

FLOOR = float(sys.argv[2]) if len(sys.argv) > 2 else 0.085
rows = list(csv.DictReader(open(sys.argv[1]), delimiter="\t"))
cells = defaultdict(lambda: defaultdict(dict))  # key -> arm -> round -> row
for r in rows:
    key = (r["build"], r["corpus"], int(r["w"]), r["consumer"])
    cells[key][r["arm"]][int(r["round"])] = r


def med(arm, f="wall_ms"):
    return statistics.median(float(x[f]) for x in arm.values())


def paired(a, b):
    rs = sorted(set(a) & set(b))
    rat = [float(a[r]["wall_ms"]) / float(b[r]["wall_ms"]) for r in rs]
    rng = random.Random(20261218)
    boots = sorted(
        statistics.median(rng.choice(rat) for _ in rat) for _ in range(2000)
    )
    return statistics.median(rat), boots[50], boots[1949]


print(
    "build\tcorpus\tw\tconsumer\tbaseline\tbase_ms\tcb_ms\tcb/base\tpaired\tci95\tverdict"
    "\tcb0/dp\tlent/base\tdp_ms\tcb0_ms\tseq_ms\tpar_ms\tlent_ms\tminflt(dp+par,cb)\tsys_ms(dp+par,cb)"
)
for key in sorted(cells):
    arms = cells[key]
    if not all(a in arms for a in ("dp+seq", "dp+par", "cb")):
        continue
    base = min(("dp+seq", "dp+par"), key=lambda a: med(arms[a]))
    b, c = med(arms[base]), med(arms["cb"])
    pm, lo, hi = paired(arms["cb"], arms[base])
    ratio = c / b
    verdict = "pass" if ratio < 1 - FLOOR else ("REGRESSION" if ratio > 1 + FLOOR else "null")
    print(
        "\t".join(
            map(
                str,
                [
                    *key,
                    base,
                    f"{b:.1f}",
                    f"{c:.1f}",
                    f"{ratio:.3f}",
                    f"{pm:.3f}",
                    f"[{lo:.3f},{hi:.3f}]",
                    verdict,
                    f"{med(arms['cb0']) / med(arms['dp']):.3f}" if "cb0" in arms and "dp" in arms else "",
                    f"{med(arms['lent']) / b:.3f}" if "lent" in arms else "",
                    f"{med(arms['dp']):.1f}" if "dp" in arms else "",
                    f"{med(arms['cb0']):.1f}" if "cb0" in arms else "",
                    f"{med(arms['dp+seq']):.1f}",
                    f"{med(arms['dp+par']):.1f}",
                    f"{med(arms['lent']):.1f}" if "lent" in arms else "",
                    f"{med(arms['dp+par'], 'minflt'):.0f},{med(arms['cb'], 'minflt'):.0f}",
                    f"{med(arms['dp+par'], 'sys_ms'):.0f},{med(arms['cb'], 'sys_ms'):.0f}",
                ],
            )
        )
    )
