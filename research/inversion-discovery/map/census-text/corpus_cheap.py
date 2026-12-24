#!/usr/bin/env python3
"""Whole-corpus (233 Open blocks) cheap text-side census. ANALYSIS ORACLES: sa, lcp, T.

Per block: run-width profile (rows/runs by L-run width), Open retained m, RLE1 patterns (bzip2 decode
semantics) cross-checked against cost-map block-costs.tsv rle1_runs and out_bytes - n, LCP histogram and
sum, irreducible LCPs (lcp at L-run-head rows k >= 1: PLCP[i] irreducible iff isa[i] is a run head),
Phi-phrase lengths (text cut at sa[run heads], cyclic; count = r by construction) and the tail variant.
Output: results/corpus_cheap.tsv (per block) and a totals table on stdout.
usage: python3 corpus_cheap.py [ids...]
"""
import csv
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
sys.path.insert(0, str(HERE))
import blocks as B  # noqa: E402
import ct  # noqa: E402

WB = [1, 2, 3, 5, 9, 17, 65, 256, 10**9]  # width bins [1],[2],[3,4],[5,8],[9,16],[17,64],[65,255],[256+]
WN = ["w1", "w2", "w3_4", "w5_8", "w9_16", "w17_64", "w65_255", "w256p"]
LB = [0, 1, 4, 8, 16, 32, 64, 128, 256, 1024, 10**12]
LN = ["l0", "l1_3", "l4_7", "l8_15", "l16_31", "l32_63", "l64_127", "l128_255", "l256_1023", "l1024p"]


def block_row(b, costs):
    n = b.n
    st, ln, by = b.runs()
    r = len(st)
    row = dict(id=b.id, n=n, r=r)
    # run-width profile
    wi = np.searchsorted(WB, ln, side="right") - 1
    rows = np.bincount(wi, weights=ln, minlength=len(WN))[: len(WN)]
    runs = np.bincount(wi, minlength=len(WN))[: len(WN)]
    for k, nm in enumerate(WN):
        row["rows_" + nm] = int(rows[k])
        row["runs_" + nm] = int(runs[k])
    keep = b.open_retained()
    row["m"] = int(keep.sum())
    row["thin_rows"] = int(ln[ln <= 16].sum())
    row["primary_in_thick"] = int(row["m"] - row["thin_rows"])
    # RLE1
    s, c = ct.rle1_patterns(b.T)
    row["rle1"] = len(s)
    row["rle1_extra"] = int(c.sum())
    cr = costs.get(b.id)
    row["rle1_ok"] = int(cr is not None and int(cr["rle1_runs"]) == len(s) and int(cr["rle1_extra_bytes"]) == int(c.sum())
                         and int(cr["out_bytes"]) - n == int(c.sum()) - len(s))
    # LCP
    lcp = b.lcp.astype(np.int64)
    li = np.searchsorted(LB, lcp, side="right") - 1
    h = np.bincount(li, minlength=len(LN))[: len(LN)]
    for k, nm in enumerate(LN):
        row[nm] = int(h[k])
    row["lcp_sum"] = int(lcp.sum())
    row["lcp_max"] = int(lcp.max())
    row["lcp_p50"] = int(np.percentile(lcp, 50))
    row["lcp_p90"] = int(np.percentile(lcp, 90))
    row["lcp_p99"] = int(np.percentile(lcp, 99))
    heads = st[1:]  # run heads k >= 1 (row 0 has no predecessor, lcp 0)
    irr = lcp[heads]
    row["irr_count"] = len(heads)
    row["irr_sum"] = int(irr.sum())
    row["irr_max"] = int(irr.max())
    row["irr_p50"] = int(np.percentile(irr, 50))
    row["irr_p90"] = int(np.percentile(irr, 90))
    row["irr_zero"] = int((irr == 0).sum())
    ii = np.searchsorted(LB, irr, side="right") - 1
    hc = np.bincount(ii, minlength=len(LN))[: len(LN)]
    hs = np.bincount(ii, weights=irr, minlength=len(LN))[: len(LN)]
    for k, nm in enumerate(LN):
        row["irr_" + nm] = int(hc[k])
        row["irrsum_" + nm] = int(hs[k])
    wh = ln[1:]  # width of the run whose head carries the irreducible value
    row["irr_thin_count"] = int((wh <= 16).sum())
    row["irr_thin_sum"] = int(irr[wh <= 16].sum())
    # sanity: reducible law lcp[LF(k)] = lcp[k] + 1 for non-head k (capped at n)
    if b.id in (1, 41, 387):
        lf = b.lf()
        nh = np.ones(n, bool)
        nh[st] = False
        k = np.flatnonzero(nh)
        row["law_ok"] = int((lcp[lf[k]] == np.minimum(lcp[k] + 1, n)).all())
    else:
        row["law_ok"] = -1
    # Phi phrases: cut text at sa[heads] (Phi = predecessor) and at sa[tails] (Phi^-1)
    for nm, rws in (("phi", st), ("phit", st + ln - 1)):
        P = np.sort(b.sa[rws].astype(np.int64))
        lens = np.diff(np.append(P, P[0] + n))
        row[nm + "_count"] = len(P)
        row[nm + "_p50"] = float(np.percentile(lens, 50))
        row[nm + "_p90"] = float(np.percentile(lens, 90))
        row[nm + "_p99"] = float(np.percentile(lens, 99))
        row[nm + "_max"] = int(lens.max())
        row[nm + "_count_eq1"] = int((lens == 1).sum())
        row[nm + "_count_2_7"] = int(((lens >= 2) & (lens < 8)).sum())
        row[nm + "_bytes_2_7"] = int(lens[(lens >= 2) & (lens < 8)].sum())
        for th in (8, 16, 64, 256):
            row[f"{nm}_bytes_ge{th}"] = int(lens[lens >= th].sum())
            row[f"{nm}_count_ge{th}"] = int((lens >= th).sum())
        row[nm + "_sumsq"] = int((lens * lens).sum())
    return row


def main():
    costs = {}
    with open(HERE.parents[2] / "cost-map/results/block-costs.tsv") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            costs[int(r["block"])] = r
    ids = [int(x) for x in sys.argv[1:]] or B.ids()
    out = []
    for i in ids:
        out.append(block_row(B.load(i), costs))
    res = HERE / "results"
    res.mkdir(exist_ok=True)
    name = "corpus_cheap.tsv" if not sys.argv[1:] else "corpus_cheap_subset.tsv"
    keys = list(out[0].keys())
    with open(res / name, "w") as f:
        f.write("\t".join(keys) + "\n")
        for r in out:
            f.write("\t".join(str(r[k]) for k in keys) + "\n")
    tot = {k: sum(r[k] for r in out) for k in keys if isinstance(out[0][k], int) and k != "id"}
    print("blocks", len(out))
    for k in keys:
        if k in tot:
            print(f"{k}\t{tot[k]}")


if __name__ == "__main__":
    main()
