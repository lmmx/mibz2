"""Frozen scorer for bench-cycle-tape-default-i9 (README.md, "Decision rule"): paired wall ratios.

Input: the verified samples of a cooperative bundle (every batch-NNNN.json's `samples`, after
bench/cooperative.py --verify-bundle / coop_measure.verify_grid accepted the grid), or a JSON
list of samples. Output: one row per (file, threads, arm) against mibz2, the A/A validity of
each cell, peak-RSS ratios, a class per cell and a verdict per candidate.

    python3 score.py BUNDLE_DIR_OR_SAMPLES.json [--tsv OUT.tsv]

No adoption verdict: the classes are this investigation's diagnostic reading only.
"""

import json
import math
import statistics
import sys
from pathlib import Path

BASE = "mibz2"
AA = "cells-default-open"
CANDIDATES = ["cells-default-chunk8-split16", "cells-default-cycletape-packed16"]
PRIMARY = "wikidata"
AA_DRIFT = 0.03  # |GM - 1| bound for a valid A/A cell
WIN_HI = 0.99  # WIN: 95% upper bound below this
HARM_LO = 1.01  # HARM: 95% lower bound above this
RSS_LIMIT = 1.05  # peak-RSS median ratio bound at RSS_THREADS
RSS_THREADS = (8, 9, 10)  # 8+ workers: the default's ceiling
# Student's t, 99.5% quantile, df 1-30 (the A/A's Bonferroni-style 99% interval)
T995 = [63.657, 9.925, 5.841, 4.604, 4.032, 3.707, 3.499, 3.355, 3.250, 3.169, 3.106, 3.055,
        3.012, 2.977, 2.947, 2.921, 2.898, 2.878, 2.861, 2.845, 2.831, 2.819, 2.807, 2.797,
        2.787, 2.779, 2.771, 2.763, 2.756, 2.750]  # fmt: skip
T975 = [12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179,
        2.160, 2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086, 2.080, 2.074, 2.069, 2.064,
        2.060, 2.056, 2.052, 2.048, 2.045, 2.042]  # fmt: skip


def geo_ci(ratios, table=None):
    """Geometric mean of `ratios` and its two-sided t-interval (95%, or `table`'s level)."""
    logs = [math.log(r) for r in ratios]
    n = len(logs)
    m = statistics.fmean(logs)
    if n < 2:
        return math.exp(m), float("nan"), float("nan")
    table = table or T975
    half = table[min(n - 1, len(table)) - 1] * statistics.stdev(logs) / math.sqrt(n)
    return math.exp(m), math.exp(m - half), math.exp(m + half)


def stem(f):
    return Path(f).name.split(".")[0]


def load(path):
    p = Path(path)
    if p.is_dir():
        samples = []
        for b in sorted(p.glob("batch-*.json")):
            samples += json.loads(b.read_text())["samples"]
        return samples
    data = json.loads(p.read_text())
    return data["samples"] if isinstance(data, dict) else data


def cells(samples):
    """{(file, threads): {arm: {round: sample}}}; refuses duplicates and mixed hashes."""
    out = {}
    hashes = {}
    for s in samples:
        key = (stem(s["file"]), s["threads"])
        by_round = out.setdefault(key, {}).setdefault(s["arm"], {})
        if s["round"] in by_round:
            raise ValueError(f"duplicate sample {key} {s['arm']} round {s['round']}")
        by_round[s["round"]] = s
        hashes.setdefault(key[0], set()).add(s["hash"])
    for f, hs in hashes.items():
        if len(hs) != 1:
            raise ValueError(f"{f}: {len(hs)} distinct output hashes (full-output parity fails)")
    return out


def compare(cell, arm, field="wall", table=None):
    base = cell[BASE]
    rounds = sorted(set(base) & set(cell[arm]))
    if rounds != sorted(base) or rounds != sorted(cell[arm]):
        raise ValueError("unpaired rounds")
    ratios = [cell[arm][r][field] / base[r][field] for r in rounds]
    gm, lo, hi = geo_ci(ratios, table)
    return {
        "gm": gm,
        "lo": lo,
        "hi": hi,
        "n": len(ratios),
        "below1": sum(r < 1 for r in ratios),
        "med_base_ms": 1000 * statistics.median(base[r]["wall"] for r in rounds),
        "med_ms": 1000 * statistics.median(cell[arm][r]["wall"] for r in rounds),
        "rss": statistics.median(cell[arm][r]["rss_kb"] for r in rounds)
        / statistics.median(base[r]["rss_kb"] for r in rounds),
        "med_rss_kb": statistics.median(cell[arm][r]["rss_kb"] for r in rounds),
        "cpu": statistics.median(cell[arm][r]["cpu"] for r in rounds)
        / statistics.median(base[r]["cpu"] for r in rounds),
    }


def classify(c):
    if c["hi"] < WIN_HI:
        return "WIN"
    if c["lo"] > HARM_LO:
        return "HARM"
    return "NEUTRAL"


def score(samples):
    table = cells(samples)
    rows = []
    valid = {}
    for (f, t), cell in sorted(table.items()):
        aa = compare(cell, AA, table=T995)
        ok = aa["lo"] <= 1.0 <= aa["hi"] and abs(aa["gm"] - 1) <= AA_DRIFT
        valid[(f, t)] = ok
        rows.append({"file": f, "threads": t, "arm": AA, **aa, "class": "AA-OK" if ok else "AA-FAIL"})
        for arm in CANDIDATES:
            c = compare(cell, arm)
            rows.append({"file": f, "threads": t, "arm": arm, **c,
                         "class": classify(c) if ok else "INVALID"})
    verdicts = {}
    for arm in CANDIDATES:
        prim = {r["threads"]: r for r in rows if r["arm"] == arm and r["file"] == PRIMARY}
        bad = [t for t in sorted(prim) if prim[t]["class"] == "INVALID"]
        if bad:
            verdicts[arm] = f"VOID (invalid A/A on the primary at {bad}T)"
            continue
        rss_over = [t for t in RSS_THREADS if t in prim and prim[t]["rss"] > RSS_LIMIT]
        wins = [t for t in sorted(prim) if prim[t]["class"] == "WIN"]
        lost = [t for t in sorted(prim) if prim[t]["class"] != "WIN"]
        if not wins:
            v = "STOP"
        elif not lost:
            v = "TRANSFERS"
        elif wins == sorted(prim)[: len(wins)]:
            v = f"L3-CROSSOVER (WIN through {wins[-1]}T, not at {lost[0]}T)"
        else:
            v = "MIXED"
        if v == "TRANSFERS" and rss_over:
            v = "TRANSFERS-VETOED"
        notes = []
        if rss_over:
            notes.append(f"peak RSS > {RSS_LIMIT} at {rss_over}")
        verdicts[arm] = v + (f" [{'; '.join(notes)}]" if notes else "")
    return rows, verdicts


def operating_point(machine):
    """Whether batch 0 ran where the default builds its measured-i9 cells (`trimmed_here`):
    the whole 10-core, 20-CPU machine with no CPU quota. Otherwise 4-7 compare the default
    with itself and 10 runs 10 workers, and every verdict is VOID."""
    env = (machine or {}).get("env") or {}
    return (
        env.get("cores") == 10
        and len(env.get("cpus_allowed") or []) == 20
        and (env.get("cpu_quota") or {}).get("state") == "unlimited"
    )


def main(argv):
    samples = load(argv[1])
    rows, verdicts = score(samples)
    p = Path(argv[1])
    if p.is_dir():
        machine = json.loads((p / "batch-0000.json").read_text()).get("machine")
        if not operating_point(machine):
            verdicts = {a: "VOID (not the measured i9 operating point)" for a in verdicts}
    cols = ["file", "threads", "arm", "n", "gm", "lo", "hi", "below1", "med_base_ms", "med_ms",
            "cpu", "rss", "med_rss_kb", "class"]
    lines = ["\t".join(cols)]
    for r in rows:
        lines.append("\t".join(f"{r[c]:.4f}" if isinstance(r[c], float) else str(r[c]) for c in cols))
    text = "\n".join(lines) + "\n"
    if "--tsv" in argv:
        Path(argv[argv.index("--tsv") + 1]).write_text(text)
    print(text, end="")
    for arm, v in verdicts.items():
        print(f"verdict\t{arm}\t{v}")


if __name__ == "__main__":
    main(sys.argv)
