"""Tables for README.md from blocks.csv, controls.csv and the traces (xz or plain).

Usage: python3 -I summarise.py DIR      (DIR holds blocks.csv, controls.csv, trace.csv[.xz])
Needs numpy for the least-squares fits.
"""

import collections
import csv
import io
import lzma
import math
import os
import statistics as S
import sys

import numpy as np


def read(path):
    if os.path.exists(path):
        return list(csv.DictReader(open(path)))
    return list(csv.DictReader(io.TextIOWrapper(lzma.open(path + ".xz"), "utf-8")))


def mmm(v):
    return f"{min(v):g} / {S.median(v):g} / {max(v):g}"


def ols(rows, y, feats):
    X = np.array([[1.0] + [f(r) for f in feats] for r in rows])
    Y = np.array([float(y(r)) for r in rows])
    beta = np.linalg.lstsq(X, Y, rcond=None)[0]
    pred = X @ beta
    ss = ((Y - Y.mean()) ** 2).sum()
    r2 = 1 - ((Y - pred) ** 2).sum() / ss
    s2 = ((Y - pred) ** 2).sum() / max(1, len(Y) - X.shape[1])
    se = np.sqrt(np.diag(s2 * np.linalg.pinv(X.T @ X)))
    return beta, se, r2


def fmt(beta, se):
    return ", ".join(f"{b:.3f} ± {s:.3f}" for b, s in zip(beta, se))


def main():
    d = sys.argv[1]
    B = read(os.path.join(d, "blocks.csv"))
    C = read(os.path.join(d, "controls.csv"))
    T = read(os.path.join(d, "trace.csv"))
    V = ["plain", "chains", "chains0", "chainsonly0", "chainfree"]

    print(f"## Wikidata: {len(B)} blocks (min / median / max)\n")
    print("| quantity | value |\n|---|---|")
    for k in ["n", "r", "q", "rho", "kappa", "kappa_plus"]:
        print(f"| {k} | {mmm([int(b[k]) for b in B])} |")
    print("\n| variant | R | fallback steps F | blocks with F > 0 | Σd/r | max ρ_t |\n|---|---|---|---|---|---|")
    for v in V:
        print(f"| {v} | {mmm([int(b['R_' + v]) for b in B])} | {mmm([int(b['F_' + v]) for b in B])} | "
              f"{sum(int(b['F_' + v]) > 0 for b in B)} | {mmm([round(float(b['sumd_r_' + v]), 2) for b in B])} | "
              f"{mmm([int(b['maxrho_' + v]) for b in B])} |")
    print(f"\nchain passes (chainfree): {mmm([int(b['chain_passes_chainfree']) for b in B])}")
    hist = collections.Counter(int(b["R_plain"]) for b in B)
    print("R_plain histogram:", dict(sorted(hist.items())))

    by = collections.defaultdict(list)
    for t in T:
        by[(t["source"], t["block"], t["variant"])].append(t)
    for v in ["plain", "chainfree"]:
        shr, rr = [], []
        for b in B:
            rs = by[(b["source"], b["block"], v)]
            ratios = [(int(t["m"]) - int(t["removed"])) / int(t["m"]) for t in rs
                      if t["fallback"] == "0" and int(t["m"]) >= 1000]
            shr.append(round(math.exp(S.mean(map(math.log, ratios))), 3))
            rr.append(round(max(int(t["rho"]) for t in rs) / int(b["r"]), 3))
        print(f"{v}: rows kept per round while m >= 1000: {mmm(shr)}; max ρ_t / r: {mmm(rr)}")
    first = [by[(b["source"], b["block"], "plain")] for b in B]
    print("plain round 0 removed fraction:", mmm([round(int(r[0]["removed"]) / int(r[0]["m"]), 3) for r in first]),
          "; ρ_1:", mmm([int(r[1]["rho"]) for r in first]), "; ρ_2:", mmm([int(r[2]["rho"]) for r in first]))
    lg = lambda r: math.log2(float(r["n"]))
    rho = lambda r: float(r["rho"])
    lrho = lambda r: math.log2(float(r["rho"]))
    print("\n## Fits (coefficients: intercept, then each feature; ± standard error)\n")
    print("| set | N | R | features | coefficients | R² |\n|---|---|---|---|---|---|")
    natural = [c for c in C if c["source"].startswith(("wiki-prefix", "random"))
               or (c["source"].startswith("wiki-proj") and not c["source"].startswith("wiki-proj2:"))]
    rand = [c for c in C if c["source"].startswith("random")]
    sets = [("Wikidata 233", B, [("ρ", [rho])]),
            ("random i.i.d., q 2..256, n 2^10..2^19", rand,
             [("log₂ n, ρ", [lg, rho]), ("log₂ n", [lg]), ("ρ", [rho]), ("log₂ n, log₂ ρ", [lg, lrho])]),
            ("natural: Wikidata prefixes and relabellings, projections q ≥ 4, random", natural,
             [("log₂ n, ρ", [lg, rho]), ("log₂ n", [lg]), ("ρ", [rho])])]
    for name, rows, fits in sets:
        for v in ["plain", "chainfree"]:
            for fname, feats in fits:
                beta, se, r2 = ols(rows, lambda r: r["R_" + v], feats)
                print(f"| {name} | {len(rows)} | {v} | {fname} | {fmt(beta, se)} | {r2:.3f} |")
    print("\nnatural set: fallback steps F > 0 in", sum(int(c["F_plain"]) > 0 for c in natural), "of",
          len(natural), "(plain); max F", max(int(c["F_plain"]) for c in natural))

    print("\n## Families\n")
    print("| input | n | r | q | ρ | κ | R plain | F plain | R chainfree | chain passes | F chainfree |\n"
          "|---|---|---|---|---|---|---|---|---|---|---|")
    for c in C:
        s = c["source"]
        if s.startswith(("binary-Lk", "depth-Dk")) or (s.startswith("fibonacci") and int(c["n"]) in (987, 10946, 121393, 832040)):
            print(f"| {s} | {c['n']} | {c['r']} | {c['q']} | {c['rho']} | {c['kappa']} | {c['R_plain']} | "
                  f"{c['F_plain']} | {c['R_chainfree']} | {c['chain_passes_chainfree']} | {c['F_chainfree']} |")
    print("\n## Random texts: R plain by q (columns) and n (rows)\n")
    qs = [2, 4, 16, 64, 256]
    print("| n | " + " | ".join(f"q={q}" for q in qs) + " |\n|---|" + "---|" * len(qs))
    for j in range(10, 20):
        row = []
        for q in qs:
            c = next(c for c in C if c["source"].startswith(f"random-q{q}-n{2 ** j}@"))
            row.append(c["R_plain"])
        print(f"| 2^{j} | " + " | ".join(row) + " |")
    print("\n## Wikidata projections to k letters (byte mod k), whole blocks: R plain (F)\n")
    texts = sorted({c["source"].split(":")[1].split("@")[0] for c in C if c["source"].startswith("wiki-proj")})
    print("| block | " + " | ".join(f"k={k}" for k in (2, 4, 8, 16, 32, 64)) + " | original |\n|---|" + "---|" * 7)
    for t in texts:
        row = []
        for k in (2, 4, 8, 16, 32, 64):
            c = next(c for c in C if c["source"].startswith(f"wiki-proj{k}:{t}@"))
            row.append(f"{c['R_plain']} ({c['F_plain']}), ρ {c['rho']}")
        o = next(c for c in C if c["source"].startswith(f"wiki-prefix:{t}@") and c["source"].endswith("#p0")
                 and int(c["n"]) > 800000)
        row.append(f"{o['R_plain']} ({o['F_plain']}), ρ {o['rho']}")
        print(f"| {t} | " + " | ".join(row) + " |")


if __name__ == "__main__":
    main()
