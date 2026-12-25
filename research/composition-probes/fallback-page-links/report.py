"""Offline scoring of complete panels. No discarded observations."""

import csv
import math
import statistics as st
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRITICAL = {5: 2.77645, 6: 2.57058, 8: 2.36463, 10: 2.26216, 12: 2.20099, 16: 2.13145, 20: 2.09303}


def ratio(a, b):
    """Estimate the paired geometric ratio and its two-sided 95% interval."""
    log = [math.log(x / y) for x, y in zip(a, b, strict=True)]
    m = st.mean(log)
    d = CRITICAL[len(log)] * st.stdev(log) / math.sqrt(len(log))
    return tuple(math.exp(x) for x in (m, m - d, m + d))


def panels(data, rounds, inputs, workers, candidate="guarded", hardware=False):
    """Check a full panel and report all paired wall and resource comparisons."""
    rows = list(csv.DictReader(data.open(), delimiter="\t"))
    expected = len(inputs) * len(workers) * rounds * 3
    if len(rows) != expected:
        raise ValueError(f"expected {expected} rows, found {len(rows)}")
    assessments = set()
    print(
        "input request threads arm wall lo hi base_ms arm_ms base_ticks ticks base_faults faults base_kib peak_kib"
    )
    for w in workers:
        for label in inputs:
            arms = ("base", "aa", candidate)
            group = [r for r in rows if r["request"] == w and r["input"] == label]
            if len({r["bytes"] for r in group}) != 1 or len({r["threads"] for r in group}) != 1:
                raise ValueError("output or placement mismatch")
            threads = int(group[0]["threads"])
            if (w.startswith("w") and int(w[1:]) != threads) or (w == "0" and threads != 0):
                raise ValueError("unexpected worker count")
            for j in range(rounds):
                t = [r for r in group if int(r["round"]) == j]
                if sorted(r["arm"] for r in t) != sorted(arms) or sorted(
                    int(r["position"]) for r in t
                ) != [0, 1, 2]:
                    raise ValueError((label, w, j))

            def nums(arm, key):
                return [
                    int(r[key])
                    for r in sorted(group, key=lambda r: int(r["round"]))
                    if r["arm"] == arm
                ]

            for a in arms[1:]:
                point, lo, hi = ratio(nums(a, "wall_ns"), nums("base", "wall_ns"))
                measures = [
                    st.median(nums(arm, key)) / scale
                    for key, scale in (
                        ("wall_ns", 1e6),
                        ("ticks", 1),
                        ("faults", 1),
                        ("rss_kib", 1),
                    )
                    for arm in ("base", a)
                ]
                print(
                    label,
                    w,
                    threads,
                    a,
                    *(f"{v:.4f}" for v in (point, lo, hi)),
                    *(f"{v:.2f}" for v in measures),
                )
                if hardware:
                    if a == "aa":
                        if (point < 0.95 and hi < 1) or (point > 1.05 and lo > 1):
                            assessments.add("NOISY")
                    elif label in ("phase", "pattern"):
                        if w == "w10" and (hi >= 0.90 or measures[3] >= 0.90 * measures[2]):
                            assessments.add("STOP")
                        if w == "10" and point >= 1:
                            assessments.add("STOP")
                    elif point > 1.05 and lo > 1:
                        assessments.add("CONTROL-LOSS")
    if hardware:
        print(
            "Exploratory",
            " ".join(sorted(assessments)) or "PATTERN-ONLY subject to route and code audit",
        )


def stages(results):
    """Recompute the paid screen from individual process totals."""
    print("arm input rows c_ms e_ms base_c_ms base_e_ms paid lo hi reduction budget_ms")
    for arm in ("paired", "six", "cursor", "staged"):
        for label in ("text", "wiki"):
            path = results / f"{arm}-clock-{label}.tsv"
            lines = list(csv.DictReader(path.open(), delimiter=" "))

            def vals(who, k):
                return [
                    int(x[k])
                    for x in sorted(lines, key=lambda r: int(r["round"]))
                    if x["arm"] == who
                ]

            a = arm + "-clock"
            b = "oracle"
            for key in ("n", "records", "round"):
                assert len(vals(a, key)) == 5 and vals(a, key) == vals(b, key)
            assert vals(a, "round") == list(range(5))

            def total(who):
                return [x + y for x, y in zip(vals(who, "fill"), vals(who, "walk"), strict=True)]

            paid = ratio(total(a), total(b))
            reduction = 1 - sum(vals(a, "bytes")) / sum(vals(b, "bytes"))
            budget = st.median(1.25 * x - e for x, e in zip(total(b), vals(a, "walk"), strict=True))
            print(
                arm,
                label,
                vals(a, "n")[0],
                *[
                    round(st.median(vals(who, k)) / 1e6, 2)
                    for who in (a, b)
                    for k in ("fill", "walk")
                ],
                *[round(v, 4) for v in (*paid, reduction)],
                round(budget / 1e6, 2),
            )


if __name__ == "__main__":
    r = HERE / "results"
    if len(sys.argv) > 1:
        panels(
            Path(sys.argv[1]),
            12,
            ["text", "pattern", "phase", "wikidata"],
            ["w6", "w10", "10"],
            hardware=True,
        )
    else:
        stages(r)
        panels(r / "paired-train.tsv", 6, ["text", "wiki"], ["0", "4"], "paired")
        panels(r / "laps-train.tsv", 6, ["pattern"], ["0", "4"])
        panels(r / "held.tsv", 10, ["phase", "source", "held", "random", "wikidata"], ["0", "4"])
        panels(r / "workers.tsv", 6, ["text", "pattern", "wiki"], ["w6", "w10", "10"])
        panels(r / "direct.tsv", 6, ["text", "wiki"], ["w6", "w10"], "staged")
