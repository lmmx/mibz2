"""Prospective scalar price with observed counts. No VM to workstation timing conversion."""

import csv
import json
import sys
from pathlib import Path

from record import WIKI, D, read

CAL = json.loads((D / "whole.json").read_text())
FREQ = CAL["ghz"] * 1e6  # cycles per core ms
BASE = CAL["wall_ms"]
W = 10
OUT = 838800784
TARGET = OUT / 1e7
FRACTION = 0.8359
RAW = (BASE - TARGET) * W
REQUIRED = RAW / FRACTION
ALL = 106270324  # C4 928 rank blocks + 4 other programs
LONG_MS = 8.685 * 5.3 / FREQ


def user(stage):
    """Read a calibrated user-mode stage cost in core milliseconds."""
    d = CAL["stages"][stage]
    return d["cpu_ms"] - d["kernel_ms"]


C = user("chase_or_walk") * FREQ / ALL
PRICES = {"favourable": (C, 12, 8, 2, 1 / 16, 4), "planning": (C + 1, 24, 16, 4, 1 / 8, 8)}
CASES = ("separate", "moved", "cap20", "cap19")


def save(path, rows):
    """Write a portable table with fixed rounding for calculated fields."""
    with path.open("w") as f:
        write = csv.DictWriter(f, fieldnames=list(rows[0]), delimiter="\t", lineterminator="\n")
        write.writeheader()
        for row in rows:
            write.writerow({k: round(v, 10) if isinstance(v, float) else v for k, v in row.items()})


def geometry(name):
    """Load the verified D-layout quantities indexed by block position."""
    return {
        int(r["place"]): {
            k: int(v) for k, v in r.items() if k not in ("case", "layout", "family_sha256")
        }
        for r in read(D / "geometry.tsv")
        if r["case"] == name and r["layout"] == "D"
    }


def eligible(x, case):
    """Apply the representation caps before assigning any savings."""
    if case == "cap20":
        return x["pairs"] <= 3839
    if case == "cap19":
        return x["pairs"] <= 7935 and x["max_occ"] <= 1 << 19
    assert case in ("separate", "moved")
    return True


def counts(x, case):
    """List operation counts in the order used by the price matrix."""
    return (
        x["m"] + x["crossings"] * (case == "separate"),
        x["strips"],
        x["groups"],
        x["crossings"],
        x["m"],
        x["steps"],
    )


def cost(x, case, values):
    """Split new service into pre-claim, chase and finish phases in core ms."""
    v, u, g, k, m, h = [charge * n for charge, n in zip(values, counts(x, case), strict=True)]
    return (u + g + k + h) / FREQ, v / FREQ, m / FREQ


def sums(g):
    """Add the count columns across a group of blocks."""
    return {k: sum(x[k] for x in g.values()) for k in next(iter(g.values()))}


def metrics(rows):
    """Compute aggregate work, maxima, table footprints and cap declines."""
    ans = []
    for name, g in rows.items():
        total = sums(g)
        maximum = lambda k: max(x[k] for x in g.values())
        for k in "primary place sigma max_byte".split():
            del total[k]
        for k in "max_occ max_width max_depth".split():
            total[k] = maximum(k)
        assert total["steps"] >= total["groups"] and total["area"] == total["n"] - total["m"]
        assert total["crossings"] == total["reached"]
        r = dict(corpus=name, blocks=len(g), **total)
        for k in "m strips groups steps crossings pairs word_bytes pair_bytes words lines4 pages4 union4 upages4".split():
            r["peak_" + k] = maximum(k)
        for bits in (20, 19):
            misses = [x for x in g.values() if not eligible(x, "cap" + str(bits))]
            r[f"miss{bits}"] = len(misses)
            r[f"miss{bits}_m"] = sum(x["m"] for x in misses)
        r["dense_lines"] = sum((x["m"] + 15) // 16 for x in g.values())
        r["dense_pages"] = sum((x["m"] + 1023) // 1024 for x in g.values())
        r["sparse_ratio"] = r["lines4"] / r["dense_lines"]
        r["union_ratio"] = r["union4"] / r["dense_lines"]
        r["page_ratio"] = r["pages4"] / r["dense_pages"]
        r["K_m"] = r["crossings"] / r["m"]
        r["H_m"] = r["steps"] / r["m"]
        r["m_per_prefix_run"] = r["m"] / r["runs"]
        ans.append(r)
    return ans


def scalar(g):
    """Reprice the original hypotheses with exact measured counts."""
    # The fixed long reserve uses edited C4 counts, not the pre-edit geometry.
    # Read the count from the frozen C4 receipt reproduced in replay.py.
    post_longs = int((D / "post-long.txt").read_text())
    long = post_longs * LONG_MS
    replace = user("induction") + user("wiring") + user("chase_or_walk")
    fold = user("spelling") - long
    full = sums(g)
    assert full["m"] == 105473568 and full["crossings"] == 19523844 and len(g) == 928
    print(
        f"Required {RAW:.6f} core ms raw / {REQUIRED:.6f} adjusted. Chase {C:.6f} cyc/visit. LONG reserve {long:.6f} ms."
    )
    results = []
    for case in CASES:
        paid = {i: x for i, x in g.items() if eligible(x, case)}
        t = sums(paid)
        v, u, a, k, m, h = counts(t, case)
        pool = (replace * m + fold * (m - k)) / ALL
        allowance = (pool - REQUIRED) * FREQ
        for label, p in PRICES.items():
            pre, walk, emit = cost(t, case, p)
            spend = pre + walk + emit
            win = pool - spend
            spare = (win - REQUIRED) * FREQ
            ratio = (p[0] + spare / v) / C
            results.append(
                dict(
                    form=case,
                    price=label,
                    blocks=len(paid),
                    m=m,
                    K=k,
                    U=u,
                    G=a,
                    H=h,
                    V=v,
                    pool_ms=pool,
                    budget_mcy=allowance / 1e6,
                    pre_ms=pre,
                    walk_ms=walk,
                    emit_ms=emit,
                    total_ms=spend,
                    save_ms=win,
                    target_slack_ms=win - REQUIRED,
                    slack_mcy=spare / 1e6,
                    cy_per_step=allowance / v,
                    extra_per_thin=spare / m,
                    max_H=h + spare / p[-1],
                    cy_per_H=p[-1] + spare / h,
                    cy_per_K=p[3] + spare / k,
                    cy_per_walk=p[0] + spare / v,
                    relative_walk_limit=ratio,
                    raw_wall=BASE - win / W,
                    adjusted_wall=BASE - win / W * FRACTION,
                    raw_GBs=OUT / 1e6 / (BASE - win / W),
                    adjusted_GBs=OUT / 1e6 / (BASE - win / W * FRACTION),
                )
            )
            print(
                f"{case} {label} blocks {len(paid)} pool {pool:.4f} replaced for {spend:.4f}, save {win:.4f}, spare {spare / 1e6:.4f} Mcy, limit H {p[-1] + spare / h:.4f}, walk {p[0] + spare / v:.4f} cyc"
            )
    return results


if __name__ == "__main__":
    dst = Path(sys.argv[1])
    rows = {name: geometry(name) for name in WIKI}
    table = metrics(rows)
    save(dst / "counts.tsv", table)
    for r in table:
        print(
            *(
                f"{k}={r[k]}"
                for k in "corpus m crossings strips groups steps pairs peak_pairs max_occ miss20 miss19 sparse_ratio page_ratio".split()
            )
        )
    save(dst / "prices.tsv", scalar(rows[WIKI[0]]))
