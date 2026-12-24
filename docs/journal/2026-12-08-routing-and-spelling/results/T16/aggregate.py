"""Aggregate the per-block census JSONL written by atom_type_census.py: python3 aggregate.py OUT_DIR > results/summary.txt."""

import json, glob, statistics as st, math, sys

rows = []
for p in sorted(glob.glob(sys.argv[1] + "/*.jsonl")):
    L = [json.loads(l) for l in open(p)]
    s = L[0]
    neu = [x for x in L if x["path"] == "neutral"]
    ra = [x for x in L if x["path"] == "rauzy"]
    rows.append((s, neu, ra))
print(
    "blocks",
    len(rows),
    "levels neutral",
    sum(len(n) for _, n, _ in rows),
    "rauzy checkpoints",
    sum(len(r) for *_, r in rows),
)
N = sum(s["n"] for s, _, _ in rows)
R = sum(s["r"] for s, _, _ in rows)
l0 = [n[0] for _, n, _ in rows]
print("N", N, "R", R)
for k in ("n0", "n1", "n2"):
    print(k, sum(x[k] for x in l0), round(sum(x[k] for x in l0) / sum(x["atoms"] for x in l0), 4))
for k in ("w0", "w1", "w2"):
    print(k, sum(x[k] for x in l0), round(sum(x[k] for x in l0) / N, 4))
z0 = sum(x["z"] for x in l0)
print("z0", z0, "floor (2(r-1)-z0)/r", round(sum(2 * (x["d"] - 1) - x["z"] for x in l0) / R, 4))
mu0 = [x["mu"] for x in l0]
print("mu0 min/med/max", round(min(mu0), 4), round(st.median(mu0), 4), round(max(mu0), 4))
# neutral
Rs = [s["neutral_R"] for s, _, _ in rows]
print(
    "neutral R min/med/max",
    min(Rs),
    st.median(Rs),
    max(Rs),
    "fb total",
    sum(s["neutral_fb"] for s, _, _ in rows),
)
print(
    "neutral sumd/r med",
    round(st.median(s["neutral_sumd"] / s["r"] for s, _, _ in rows), 2),
    "maxd/r max",
    max(s["neutral_maxd"] / s["r"] for s, _, _ in rows),
)
print("neutral prods/r", round(sum(s["neutral_prods"] for s, _, _ in rows) / R, 4))
kinds = sum(1 for _, n, _ in rows for x in n if x["kind"] == "block")
print("block levels", kinds)
minmu = [min(x["mu"] for x in n if x["kind"] == "pair" and x["m"] > 1) for _, n, _ in rows]
print("neutral min mu min/med/max", min(minmu), st.median(minmu), max(minmu))
medmu = [st.median(x["mu"] for x in n if x["kind"] == "pair") for _, n, _ in rows]
print(
    "neutral median mu over rounds: min/med/max",
    round(min(medmu), 4),
    round(st.median(medmu), 4),
    round(max(medmu), 4),
)


# rounds to halve, to 1/16
def first(n, frac, N):
    """Return the first round index where remaining rows m <= frac * N."""
    for i, x in enumerate(n):
        if x["m"] <= frac * N:
            return i


for frac in (0.5, 0.25, 0.1, 0.01, 0.001):
    v = [first(n, frac, s["n"]) for s, n, _ in rows]
    print(f"neutral rounds to m<= {frac} n: med", st.median(v), "max", max(v))


# mu vs remaining fraction (pooled mass-weighted): bins by log2(n/m)
def bins(path_idx):
    """Collect per-block (mu, d/r, z/(d-1)) tuples indexed by quarter-octave k = floor(4 log2(n/m))."""
    acc = {}
    for s, n, r in rows:
        seq = n if path_idx == 0 else r
        seen = set()
        for x in seq:
            k = math.floor(4 * math.log2(s["n"] / x["m"]) + 1e-9)
            if k in seen:
                continue
            seen.add(k)
            acc.setdefault(k, []).append((x["mu"], x["d"] / s["r"], x["z"] / max(1, x["d"] - 1)))
    return acc


for name, pi in (("neutral", 0), ("rauzy", 1)):
    acc = bins(pi)
    print(name, "k(m~n*2^-k/4) | blocks | median mu | p10 mu | median d/r | median z/(d-1)")
    for k in sorted(acc):
        if k % 4 == 0 or k < 4:
            v = acc[k]
            mu = sorted(a for a, _, _ in v)
            print(
                " ",
                k,
                len(v),
                round(st.median(mu), 4),
                round(mu[len(mu) // 10], 4),
                round(st.median(b for _, b, _ in v), 3),
                round(st.median(c for *_, c in v), 3),
            )
S = sum(s["rauzy_S"] for s, _, _ in rows)
print("rauzy S/r", round(S / R, 4), "max d/r", max(s["rauzy_maxd"] / s["r"] for s, _, _ in rows))
import numpy as np

r = np.array([s["r"] for s, _, _ in rows], float)
Rn = np.array([s["neutral_R"] for s, _, _ in rows], float)
n = np.array([s["n"] for s, _, _ in rows], float)
print(
    "R/r min/med/max",
    round((Rn / r).min(), 4),
    round(np.median(Rn / r), 4),
    round((Rn / r).max(), 4),
    "corr(R,r)",
    round(np.corrcoef(Rn, r)[0, 1], 3),
    "R/log2n med",
    round(np.median(Rn / np.log2(n)), 1),
)
# fraction of neutral pair rounds whose mu < 0.01
allmu = [x["mu"] for _, nn, _ in rows for x in nn if x["kind"] == "pair"]
print(
    "pair rounds",
    len(allmu),
    "mu<0.01",
    round(np.mean(np.array(allmu) < 0.01), 3),
    "mu<0.05",
    round(np.mean(np.array(allmu) < 0.05), 3),
)
# rauzy min mu per block
rm = [min(x["mu"] for x in rr if x["m"] > 1) for *_, rr in rows]
print(
    "rauzy min mu (checkpoints) min/med/max",
    round(min(rm), 4),
    round(np.median(rm), 4),
    round(max(rm), 4),
)
s0 = [s["s_neutral"] + s["s_rauzy"] for s, _, _ in rows]
print("seconds total", round(sum(s0)))
