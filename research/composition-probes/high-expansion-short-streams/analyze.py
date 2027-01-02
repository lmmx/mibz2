#!/usr/bin/env python3
"""Summarize paired A/B and competitor benchmark JSONL files.

Computes exact hash parity, paired geometric mean ratios (arm_a / arm_b) with
95% Student-t confidence intervals over log-ratios, median wall ms, CPU ratio,
and median peak RSS (KiB).
"""

import json
import math
import sys
from collections import defaultdict
from pathlib import Path

# Two-sided 95% Student-t critical values by df (1..30)
T95 = {
    1: 12.7062, 2: 4.3027, 3: 3.1824, 4: 2.7764, 5: 2.5706,
    6: 2.4469, 7: 2.3646, 8: 2.3060, 9: 2.2622, 10: 2.2281,
    11: 2.2010, 12: 2.1788, 13: 2.1604, 14: 2.1448, 15: 2.1314,
    16: 2.1199, 17: 2.1098, 18: 2.1009, 19: 2.0930, 20: 2.0860,
    21: 2.0796, 22: 2.0739, 23: 2.0687, 24: 2.0639, 25: 2.0595,
    26: 2.0555, 27: 2.0518, 28: 2.0484, 29: 2.0452, 30: 2.0423,
}


def load_jsonl(path: Path):
    rows = []
    with path.open() as f:
        for line in f:
            line = line.strip()
            if line:
                rows.append(json.loads(line))
    return rows


def median(xs):
    s = sorted(xs)
    n = len(s)
    if n == 0:
        return float("nan")
    m = n // 2
    return s[m] if n % 2 else 0.5 * (s[m - 1] + s[m])


def geomean_ci(ratios):
    logs = [math.log(r) for r in ratios]
    n = len(logs)
    mu = sum(logs) / n
    if n < 2:
        g = math.exp(mu)
        return g, g, g
    var = sum((x - mu) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    t = T95.get(n - 1, 1.96)
    return math.exp(mu), math.exp(mu - t * se), math.exp(mu + t * se)


def metric_val(r, prefer_api=False):
    if prefer_api and r.get("api_s") is not None:
        return r["api_s"]
    return r["wall"]


def check_hashes(rows, label):
    by_corpus = defaultdict(set)
    for r in rows:
        if r.get("termination") != "success":
            raise SystemExit(f"FAIL {label}: non-success row: {r}")
        by_corpus[r["corpus"]].add((r["out"], r["hash"]))
    for c, vals in sorted(by_corpus.items()):
        if len(vals) != 1:
            raise SystemExit(f"FAIL {label}: hash mismatch on {c}: {vals}")
    print(f"[hash-ok] {label}: {len(by_corpus)} corpora, {len(rows)} rows, 100% parity")


def pair_table(rows_list, arm_cand, arm_base, title, prefer_api=False):
    # Each element in rows_list is (tag, rows) so pooling keeps round pairing disjoint.
    pairs = defaultdict(list)  # (corpus, threads) -> list of (cand_w, base_w, cand_cpu, base_cpu, cand_rss, base_rss)
    for tag, rows in rows_list:
        bucket = defaultdict(dict)
        for r in rows:
            arm = r["arm"]
            if arm not in (arm_cand, arm_base):
                continue
            key = (r["corpus"], r["threads"], r["round"])
            bucket[key][arm] = r
        for (c, t, rnd), d in bucket.items():
            if arm_cand in d and arm_base in d:
                rc, rb = d[arm_cand], d[arm_base]
                pairs[(c, t)].append((
                    metric_val(rc, prefer_api),
                    metric_val(rb, prefer_api),
                    rc["cpu"],
                    rb["cpu"],
                    rc["rss_kb"],
                    rb["rss_kb"],
                ))

    print(f"\n### {title}")
    print(f"| Corpus | T | n | Base ms | Cand ms | Wall C/B | 95% CI | CPU C/B | Base RSS | Cand RSS | RSS Δ |")
    print(f"|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for (c, t) in sorted(pairs.keys()):
        ps = pairs[(c, t)]
        w_ratios = [x[0] / x[1] for x in ps]
        c_ratios = [x[2] / x[3] for x in ps if x[3] > 0]
        g, lo, hi = geomean_ci(w_ratios)
        cg = math.exp(sum(math.log(x) for x in c_ratios) / len(c_ratios)) if c_ratios else float("nan")
        b_ms = median([x[1] * 1000 for x in ps])
        c_ms = median([x[0] * 1000 for x in ps])
        b_rss = median([x[5] for x in ps])
        c_rss = median([x[4] for x in ps])
        rss_pct = (c_rss - b_rss) / b_rss * 100.0 if b_rss > 0 else 0.0
        print(
            f"| {c} | {t} | {len(ps)} | {b_ms:.2f} | {c_ms:.2f} | "
            f"**{g:.3f}×** | [{lo:.3f}, {hi:.3f}] | {cg:.3f}× | "
            f"{b_rss/1024:.1f}M | {c_rss/1024:.1f}M | {rss_pct:+.1f}% |"
        )


def main():
    base = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("research/composition-probes/high-expansion-short-streams")
    def opt(name):
        p = base / name
        return load_jsonl(p) if p.exists() else None

    for name in [
        "ab-stream-D.jsonl", "ab-stream-J.jsonl",
        "ab-whole-D.jsonl", "ab-whole-J.jsonl",
        "ab-lent-D.jsonl",
        "cand-vs-alts-stream.jsonl", "cand-vs-alts-whole.jsonl",
    ]:
        rows = opt(name)
        if rows is not None:
            check_hashes(rows, name)

    sd, sj = opt("ab-stream-D.jsonl"), opt("ab-stream-J.jsonl")
    if sd:
        pair_table([("D", sd)], "mibz2", "mibz2@/tmp/ab-stock-D", "Stream Paired A/B — Layout D (wall)")
    if sj:
        pair_table([("J", sj)], "mibz2@/tmp/ab-cand-J", "mibz2@/tmp/ab-stock-J", "Stream Paired A/B — Layout JCC32 (wall)")
    if sd and sj:
        # Normalize arm names for pooled table
        norm_d = [dict(r, arm="cand" if r["arm"] == "mibz2" else "stock") for r in sd]
        norm_j = [dict(r, arm="cand" if r["arm"] == "mibz2@/tmp/ab-cand-J" else "stock") for r in sj]
        pair_table([("D", norm_d), ("J", norm_j)], "cand", "stock", "Stream Paired A/B — Pooled D+J (wall)")

    wd, wj = opt("ab-whole-D.jsonl"), opt("ab-whole-J.jsonl")
    if wd:
        pair_table([("D", wd)], "mibz2-whole", "mibz2-whole@/tmp/ab-stock-D", "Whole Paired A/B — Layout D (api_s)", prefer_api=True)
        pair_table([("D", wd)], "mibz2-oneshot", "mibz2-oneshot@/tmp/ab-stock-D", "Oneshot Paired A/B — Layout D (api_s)", prefer_api=True)
    if wj:
        pair_table([("J", wj)], "mibz2-whole@/tmp/ab-cand-J", "mibz2-whole@/tmp/ab-stock-J", "Whole Paired A/B — Layout JCC32 (api_s)", prefer_api=True)
        pair_table([("J", wj)], "mibz2-oneshot@/tmp/ab-cand-J", "mibz2-oneshot@/tmp/ab-stock-J", "Oneshot Paired A/B — Layout JCC32 (api_s)", prefer_api=True)
    if wd and wj:
        norm_wd = [dict(r, arm="cand-w" if r["arm"] == "mibz2-whole" else ("stock-w" if r["arm"] == "mibz2-whole@/tmp/ab-stock-D" else r["arm"])) for r in wd]
        norm_wj = [dict(r, arm="cand-w" if r["arm"] == "mibz2-whole@/tmp/ab-cand-J" else ("stock-w" if r["arm"] == "mibz2-whole@/tmp/ab-stock-J" else r["arm"])) for r in wj]
        pair_table([("D", norm_wd), ("J", norm_wj)], "cand-w", "stock-w", "Whole Paired A/B — Pooled D+J (api_s)", prefer_api=True)

    ld = opt("ab-lent-D.jsonl")
    if ld:
        pair_table([("D", ld)], "mibz2-mem-lent", "mibz2-mem-lent@/tmp/ab-stock-D", "BufRead Lent Control — Layout D (wall)")

    cs = opt("cand-vs-alts-stream.jsonl")
    if cs:
        pair_table([("D", cs)], "mibz2", "pbz2", "Cand Stream vs pbz2 (wall)")
        pair_table([("D", cs)], "mibz2", "bz2ngrs@/tmp/ab-alts-stock", "Cand Stream vs bz2ngrs (wall)")

    cw = opt("cand-vs-alts-whole.jsonl")
    if cw:
        pair_table([("D", cw)], "mibz2-whole", "pbz2-whole", "Cand Whole vs pbz2-whole (api_s)", prefer_api=True)
        pair_table([("D", cw)], "mibz2-whole", "bz2ngrs-whole@/tmp/ab-alts-stock", "Cand Whole vs bz2ngrs-whole (api_s)", prefer_api=True)


if __name__ == "__main__":
    main()
