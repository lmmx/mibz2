#!/usr/bin/env python3
"""Markdown tables from results/lz_census.json (12 blocks). usage: python3 summarize.py [json]"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
FIT = [47, 120, 194, 85, 5, 41]
R = json.loads((pathlib.Path(sys.argv[1]) if sys.argv[1:] else HERE / "results/lz_census.json").read_text())
N = sum(r["n"] for r in R)
Z = sum(r["lz77"]["count"] for r in R)
V = sum(r["lex"]["count"] for r in R)
RR = sum(r["r"] for r in R)
M = sum(r["m"] for r in R)


def w(path, weight):
    """weighted mean of a scalar or list field over blocks"""
    vals, ws = [], []
    for r in R:
        x = r
        for p in path:
            x = x[p]
        vals.append(np.array(x, float))
        ws.append(weight(r))
    ws = np.array(ws, float)
    return sum(v * wi for v, wi in zip(vals, ws)) / ws.sum()


def pct(x):
    return f"{100 * x:.1f}"


print("### B1. Per block (ids from B.split(): fit = first six, held-out = last six)\n")
print("| id | split | m/n | n/r | z (LZ77) | n/z | v (lex) | n/v | v/z | v/r | LZ p50 | LZ p90 | LZ lw-mean | Phi p90 |")
print("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
for r in R:
    lz, lx = r["lz77"], r["lex"]
    print(f"| {r['id']} | {'fit' if r['id'] in FIT else 'held'} | {r['m'] / r['n']:.4f} | {r['n'] / r['r']:.2f} | "
          f"{lz['count']:,} | {lz['mean']:.2f} | {lx['count']:,} | {lx['mean']:.2f} | {lx['v_over_z']:.3f} | "
          f"{lx['v_over_r']:.3f} | {lz['p50']:.0f} | {lz['p90']:.0f} | {lz['lw_mean']:.0f} | {r['phi']['p90']:.0f} |")
print(f"| **all 12** | | {M / N:.4f} | {N / RR:.2f} | {Z:,} | {N / Z:.2f} | {V:,} | {N / V:.2f} | {V / Z:.3f} | "
      f"{V / RR:.3f} | | | {w(['lz77', 'lw_mean'], lambda r: r['n']):.0f} | |")
print(f"\nn = {N:,}; r = {RR:,}; m = {M:,}; literals {sum(r['lz77']['literals'] for r in R):,}; "
      f"length-1 copies {sum(r['lz77']['len1_copies'] for r in R):,}; Open visits per LZ77 phrase m/z = {M / Z:.2f}\n")

lam = ["2", "8", "16", "32", "64", "128", "256", "1024"]
print("### B2. Phrase-length profile (12 blocks): % of phrases with length >= L / % of bytes in them\n")
print("| parse | count | " + " | ".join(f">= {x}" for x in lam) + " |")
print("|---|---:|" + "---:|" * len(lam))
for key, cnt in (("lz77", Z), ("lex", V), ("phi", RR)):
    cs = [w([key, f"count_ge{x}"], lambda r: r[key]["count"]) for x in lam]
    bs = [w([key, f"bytes_ge{x}"], lambda r: r["n"]) for x in lam]
    print(f"| {key} | {cnt:,} | " + " | ".join(f"{pct(c)} / {pct(b)}" for c, b in zip(cs, bs)) + " |")

print("\n### B3. LZ77 source distances (copy phrases; nearest-in-rank earlier source of maximal length)\n")
e = R[0]["lz77"]["rankdist_edges"]
lab = ["1", "2", "3-4", "5-16", "17-256", "257-4096", ">4096"]
c = w(["lz77", "rankdist_count"], lambda r: r["lz77"]["count"])
b = w(["lz77", "rankdist_bytes"], lambda r: r["n"])
er = w(["lz77", "endrow_rankdist_count"], lambda r: r["lz77"]["count"])
nr = w(["lz77", "nextrow_rankdist_count"], lambda r: r["lz77"]["count"])
print("| rank distance | " + " | ".join(lab) + " |")
print("|---|" + "---:|" * len(lab))
print("| start rows isa[src] vs isa[t]: % phrases | " + " | ".join(pct(x) for x in c[: len(lab)]) + " |")
print("| start rows: % copied bytes | " + " | ".join(pct(x) for x in b[: len(lab)]) + " |")
print("| last-byte rows isa[src+l-1] vs isa[t+l-1] (lcp exactly 1) | " + " | ".join(pct(x) for x in er[: len(lab)]) + " |")
print("| next rows isa[src+l] vs isa[t+l] (first bytes differ) | " + " | ".join(pct(x) for x in nr[: len(lab)]) + " |")
lab2 = ["1-16", "17-64", "65-1K", "1K-16K", "16K-128K", ">128K"]
c = w(["lz77", "textdist_count"], lambda r: r["lz77"]["count"])
b = w(["lz77", "textdist_bytes"], lambda r: r["n"])
print("\n| text distance t - src | " + " | ".join(lab2) + " |")
print("|---|" + "---:|" * len(lab2))
print("| % phrases | " + " | ".join(pct(x) for x in c[: len(lab2)]) + " |")
print("| % copied bytes | " + " | ".join(pct(x) for x in b[: len(lab2)]) + " |")
print(f"\nself-overlapping copies (src + l > t): {100 * w(['lz77', 'self_overlap'], lambda r: r['lz77']['count']):.3f}% of copies")

print("\n### B4. Where cuts land: row classes of the row after the cut isa[b] and of the last byte isa[b-1] (% of cuts)\n")
keys = ["retained", "run_head", "run_tail", "run_bound", "thin_head", "thin_bound", "thick_head", "thick_bound",
        "thick_interior", "width1", "primary"]
base = {k: sum(r["base"][k] * r["n"] for r in R) / N for k in keys}
print("| class | base (all rows) | LZ77 next row | LZ77 last row | lex next row | lex last row |")
print("|---|---:|---:|---:|---:|---:|")
for k in keys:
    v = [w([p, s, k], lambda r, p=p: r[p]["count"]) for p, s in
         (("lz77", "end_next_row"), ("lz77", "end_last_row"), ("lex", "end_next_row"), ("lex", "end_last_row"))]
    print(f"| {k} | {100 * base[k]:.2f} | " + " | ".join(f"{100 * x:.2f}" for x in v) + " |")
pz = w(["phi", "lz77_bounds_that_are_phi"], lambda r: r["lz77"]["count"])
pl = w(["phi", "lex_bounds_that_are_phi"], lambda r: r["lex"]["count"])
sh = w(["lex", "shared_with_lz77"], lambda r: r["lex"]["count"])
print(f"\nLZ77 cuts that are Phi cuts (isa[b] a run head): {pct(pz)}%; lex cuts that are Phi cuts: {pct(pl)}%; "
      f"lex cuts that are also LZ77 cuts: {pct(sh)}%")
fh = w(["lz77", "catchup", "fwd_hist"], lambda r: r["lz77"]["count"])
bh = w(["lz77", "catchup", "bwd_hist"], lambda r: r["lz77"]["count"])
fm = w(["lz77", "catchup", "fwd_mean"], lambda r: r["lz77"]["count"])
bm = w(["lz77", "catchup", "bwd_mean"], lambda r: r["lz77"]["count"])
lab3 = ["0", "1-3", "4-7", "8-15", "16-63", ">=64"]
print("\n| text distance from LZ77 cut b to a retained time | " + " | ".join(lab3) + " | mean |")
print("|---|" + "---:|" * (len(lab3) + 1))
print("| forward (next retained time >= b) | " + " | ".join(pct(x) for x in fh[: len(lab3)]) + f" | {fm:.1f} |")
print("| backward (last retained time <= b) | " + " | ".join(pct(x) for x in bh[: len(lab3)]) + f" | {bm:.1f} |")
pw = w(["lz77", "phrases_without_visit"], lambda r: r["lz77"]["count"])
bw = w(["lz77", "bytes_in_phrases_without_visit"], lambda r: r["n"])
print(f"\nLZ77 phrases containing no retained time: {pct(pw)}% of phrases, {pct(bw)}% of bytes")

print("\n### B5. RLE1 seams (12 blocks)\n")
P = sum(r["rle1_patterns"] for r in R)
print(f"RLE1 patterns: {P}; cuts splitting a pattern (s < b <= s+4): LZ77 {sum(r['lz77']['rle1_splits'] for r in R)} "
      f"of {Z - len(R):,} cuts, lex {sum(r['lex']['rle1_splits'] for r in R)} of {V - len(R):,}, "
      f"Phi {sum(r['phi']['rle1_splits'] for r in R)} of {RR - len(R):,}")

print("\n### B6. Coverage of T (% of bytes, 12 blocks)\n")
print("| covered by | " + " | ".join(f">= {x}" for x in lam) + " |")
print("|---|" + "---:|" * len(lam))
for k, nm in (("cov_repeat_anywhere", "a repeat occurring elsewhere (max lcp with rank neighbours), length"),
              ("cov_repeat_previous", "an earlier occurrence (LPF), length"),
              ("cov_lz77_phrases", "a greedy LZ77 phrase of length")):
    v = [sum(r[k][x] * r["n"] for r in R) / N for x in lam]
    print(f"| {nm} | " + " | ".join(pct(x) for x in v) + " |")
qn = ["q1", "q2", "q3_4", "q5_8", "q9_16", "q17_32", "q33_64"]
cov = {q: sum(r["periodic"]["cov_all"][q] * r["n"] for r in R) / N for q in qn}
runs = {q: sum(r["periodic"]["runs"][q] for r in R) for q in qn}
rl = {q: sum(r["periodic"]["run_len_sum"][q] for r in R) for q in qn}
tot = sum(r["periodic"]["cov_all_total"] * r["n"] for r in R) / N
print("\n| periodic stretches (smallest period q, length >= 2q) | " + " | ".join(qn) + " | total |")
print("|---|" + "---:|" * (len(qn) + 1))
print("| runs | " + " | ".join(f"{runs[q]:,}" for q in qn) + f" | {sum(runs.values()):,} |")
print("| mean run length | " + " | ".join(f"{rl[q] / runs[q]:.1f}" if runs[q] else "-" for q in qn) + " | |")
print("| coverage % (smallest covering q) | " + " | ".join(f"{100 * cov[q]:.2f}" for q in qn) + f" | {100 * tot:.2f} |")
for x in ("8", "16", "32", "64", "256"):
    a = sum(r["periodic"][f"cov_len_ge{x}"] * r["n"] for r in R) / N
    print(f"\nperiodic coverage by stretches of length >= {x}: {100 * a:.3f}%", end="")
print()
print("\nseconds per block:", [r["secs"] for r in R])
