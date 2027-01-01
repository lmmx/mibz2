"""Validate every row of the single prespecified diagnostic and report paired log-t intervals."""

import csv
import gzip
import sys
from collections import Counter, defaultdict
from math import exp, isclose, log, sqrt
from pathlib import Path
from statistics import mean, median, stdev

from price import FREQ, REQUIRED, C, save
from record import WIKI, D, read, sha

ORDERS = ("FRMA", "RAFM", "AMRF", "MFAR")
PAIRS = ("RF", "AR", "MA", "MF")
T15 = 2.131449545559323


def interval(x):
    """Compute the prespecified geometric mean and two-sided log-t interval."""
    assert len(x) == 16
    v = [log(a) for a in x]
    center = mean(v)
    width = stdev(v) * T15 / sqrt(len(v))
    return exp(center), exp(center - width), exp(center + width)


def study(out):
    """Validate every paired record and evaluate the frozen VM screen."""
    stream = read(D / "processes.tsv")
    assert [(x["case"], x["layout"]) for x in stream] == [
        (name, l) for name, order in zip(WIKI[1:], ("DJ", "JD")) for l in order
    ]
    p = next(
        r for r in read(D / "prices.tsv") if r["form"] == "cap19" and r["price"] == "favourable"
    )
    margin = float(p["save_ms"]) - REQUIRED
    ms = float(p["m"]) * C / FREQ
    limit = margin / ms
    assert isclose(limit, 0.0345690815868072)
    print(
        f"Favourable allowance {margin:.6f} core ms from {ms:.6f} ms of chase. Limits full, half, quarter",
        *[round(1 + limit / q, 6) for q in (1, 0.5, 0.25)],
    )
    by_round = []
    summary = []
    strata = []
    sensitivity = []
    stamps = {}
    for proc in stream:
        name, l = proc["case"], proc["layout"]
        assert proc["sha256"] in (D / "lookup-build.txt").read_text()
        assert proc["sha256"] in (D / "symbols/lookup-build.txt").read_text()
        assert proc["status"] == "0" and proc["major"] == "0"
        assert sha(D / f"loop-{l}.asm") in (D / "lookup-build.txt").read_text()
        key = name + "-" + l
        q = [
            (int(x["place"]), int(x["m"]))
            for x in read(D / (name + "-questions.tsv"))
            if x["eligible"] == "1"
        ]
        visits = sum(m // 8 * 8 for _, m in q)
        d = (D / (key + ".log")).read_text().splitlines()
        assert d == [f"{name} {l} {i} {len(q)}" for i in range(17)]
        cells = defaultdict(Counter)
        calls = Counter()
        totals = []
        peaks = Counter()
        with gzip.open(D / (key + ".tsv.gz"), "rt") as f:
            rows = csv.DictReader(f, delimiter="\t")
            for i in range(17):
                times = Counter()
                for j in range(len(q)):
                    k = j if i % 2 == 1 else len(q) - 1 - j
                    place, m = q[k]
                    for pos, arm in enumerate(ORDERS[(k + i) % 4]):
                        r = next(rows)
                        assert (r["corpus"], r["layout"], r["arm"]) == (name, l, arm)
                        assert [
                            int(r[a])
                            for a in ("round", "block_index", "place", "position", "visits")
                        ] == [i, k, place, pos, m // 8 * 8]
                        stamp = int(r["stamp"])
                        assert stamps.setdefault((name, k, arm), stamp) == stamp and stamp > 0
                        ns = int(r["ns"])
                        assert ns > 0
                        times[arm] += ns
                        if i:
                            cells["start_" + ORDERS[i % 4][0]][arm] += ns
                            cells["increasing" if i % 2 else "decreasing"][arm] += ns
                            cells[f"position{pos}"][arm] += ns
                            peaks[arm] = max(peaks[arm], ns)
                            calls[k, arm, pos] += 1
                by_round.append(
                    dict(
                        corpus=name,
                        layout=l,
                        round=i,
                        visits=visits,
                        **{arm: times[arm] for arm in "FRAM"},
                        **{a + b: times[a] / times[b] for a, b in PAIRS},
                    )
                )
                if i:
                    totals.append(times)
            assert (
                next(rows, None) is None
                and len(calls) == 16 * len(q)
                and set(calls.values()) == {4}
            )
        print(name, l, len(q), "blocks", visits, "visits in each timed sweep")
        for label, row in sorted(cells.items()):
            strata.append(
                dict(
                    corpus=name,
                    layout=l,
                    level=label,
                    **{arm: row[arm] for arm in "FRAM"},
                    **{a + b: row[a] / row[b] for a, b in PAIRS},
                )
            )
        for a, b in PAIRS:
            rs = [t[a] / t[b] for t in totals]
            center, lo, hi = interval(rs)

            def point(arm):
                return median(t[arm] for t in totals) / visits

            summary.append(
                dict(
                    corpus=name,
                    layout=l,
                    pair=a + b,
                    geomean=center,
                    low=lo,
                    high=hi,
                    median=median(rs),
                    rmin=min(rs),
                    rmax=max(rs),
                    a_ns_per_step=point(a),
                    b_ns_per_step=point(b),
                    peak_a_ns=peaks[a],
                    peak_b_ns=peaks[b],
                    higher=sum(x > 1 for x in rs),
                )
            )
            print(
                f"  {a}/{b} {center:.5f} [{lo:.5f}, {hi:.5f}] median ns/visit {point(a):.4f} / {point(b):.4f}"
            )
            if a + b == "MF" and name == "wikidata":
                print(
                    f"  Break-even q = {limit / (center - 1):.5f}"
                    if center > 1
                    else "  No positive central penalty"
                )
                for basis, metric in zip(("low", "center", "high"), (lo, center, hi)):
                    for share in (1, 0.5, 0.25):
                        penalty = ms * (metric - 1) * share
                        sensitivity.append(
                            dict(
                                layout=l,
                                basis=basis,
                                ratio=metric,
                                share=share,
                                relative_limit=1 + limit / share,
                                delta_ms=penalty,
                                saved_ms=float(p["save_ms"]) - penalty,
                                slack_ms=margin - penalty,
                                break_even_share=limit / (metric - 1)
                                if metric > 1
                                else "unbounded",
                                max_cyc_H=float(p["cy_per_H"]) - penalty * FREQ / int(p["H"]),
                            )
                        )
    primary = [r for r in summary if r["corpus"] == "wikidata" and r["pair"] == "MF"]
    assert len(primary) == 2
    if min(r["low"] for r in primary) > 1.13828:
        print("Fails in both layouts even at quarter share")
    elif max(r["high"] for r in primary) <= 1.03457:
        print("Lookup survives only the address screen")
    else:
        print("Address comparison unresolved by frozen rule")
    save(out / "rounds.tsv", by_round)
    save(out / "ratios.tsv", summary)
    save(out / "orders.tsv", strata)
    save(out / "shares.tsv", sensitivity)


if __name__ == "__main__":
    study(Path(sys.argv[1]))
