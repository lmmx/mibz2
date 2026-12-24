"""Run the frozen stock A/A streaming experiment or replay the complete paired log."""

import csv
import math
from pathlib import Path
import statistics as stats
import sys

PLACEMENTS = ("0", "w6", "w10")
ARMS = ("base", "aa", "strip")
PANEL = {
    "train": (6, ("text", "wiki", "pattern"), 2.570582),
    "held": (10, ("journal-subdirs", "vwiki", "vclean", "phase", "random", "wikidata"), 2.262157),
}


def ratio(x, y, t):
    """Two-sided 95% log-t interval for the paired geometric ratio."""
    d = [math.log(a / b) for a, b in zip(x, y, strict=True)]
    z = stats.mean(d)
    h = stats.stdev(d) * t / math.sqrt(len(d))
    return tuple(math.exp(v) for v in (z, z - h, z + h))


def report(name, path):
    """Audit each pairing before scoring any comparison. Use unrounded ratios."""
    n, inputs, t = PANEL[name]
    with path.open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    assert len(rows) == len(inputs) * len(PLACEMENTS) * n * 3
    failures = []
    noise = []
    print(len(rows), "calls", sum(int(r["bytes"]) for r in rows), "bytes")
    print("input request arm wall [95%] CPU [95%] median pairs base/arm in ms, ms, faults, KiB")
    for request in PLACEMENTS:
        for label in inputs:
            group = [r for r in rows if (r["input"], r["request"]) == (label, request)]
            assert len(group) == 3 * n
            assert {r["threads"] for r in group} == {request.lstrip("w")}
            assert len({r["bytes"] for r in rows if r["input"] == label}) == 1
            for i in range(n):
                turn = [r for r in group if int(r["round"]) == i]
                assert [int(r["position"]) for r in turn] == [0, 1, 2]
                order = [r["arm"] for r in turn]
                assert sorted(order) == sorted(ARMS)
                if i % 2:
                    assert order == prior[::-1]
                prior = order

            def data(arm, k):
                a = [r for r in group if r["arm"] == arm]
                assert [int(r["round"]) for r in a] == list(range(n))
                return [int(r[k]) for r in a]

            for arm in ARMS[1:]:
                fields = []
                for k in ("wall_ns", "ticks"):
                    m, lo, hi = ratio(data(arm, k), data("base", k), t)
                    fields.append(f"{m:.4f} [{lo:.4f},{hi:.4f}]")
                    if arm == "aa":
                        if hi < 1 or lo > 1:
                            noise.append((label, request, k))
                        continue
                    limit = 0.95 if label == inputs[0] else 1.05
                    if (request == "w10" and m > limit) or lo > 1.05:
                        failures.append((label, request, k))
                for k, scale in [("wall_ns", 1e-6), ("ticks", 10), ("faults", 1), ("rss_kib", 1)]:
                    fields.append(
                        "/".join(f"{stats.median(data(a, k)) * scale:.2f}" for a in ("base", arm))
                    )
                print(label, request, arm, *fields)
    print("A/A excluding one", noise)
    print("misses", failures)
    print("point and regression screen", not failures)


if __name__ == "__main__":
    action, name = sys.argv[1:3]
    path = Path(sys.argv[3]).resolve()
    if action == "run":
        from oracle import driver

        n, labels, _ = PANEL[name]
        sys.argv = [
            "panel.py",
            sys.argv[4],
            str(path),
            str(n),
            ",".join(labels),
            ",".join(PLACEMENTS),
            "strip",
        ]
        exec(compile(driver.harness("panel.py"), "panel.py", "exec"), {"__name__": "__main__"})
    else:
        assert action == "report"
    report(name, path)
