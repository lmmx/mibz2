"""R5 two-coordinate-induction, B3-LP2: space-tracked LP (D-space / I-space) for the cheapest conceivable stopping
set of Phi under the proven rigidity constraints. Strengthens lpbound.py (which ignores where tiles lie).

Piece types (sig, w, l): starts in space sig in {D, I}; tile j lies in sig if j even, else in the other space
(Phi maps D -> I -> D); it lands in space sig_l. Constraints (counts per m, out/zk8 + out/cells2_8, exact):
  coverage_t  sum n w #{j in [0, l-1]: sig_j = t} = 1              for t = D, I (each space has m points)
  balance     sum_{sig = D} n w = sum_{sig_l = D} n w              (S n D-space = landings in D-space)
  cell_t      sum_{w >= W} n w #{j in [b, l-a]: sig_j = t} <= ab_t[a,b](>=W)
  chain_t     sum_{l >= L} n (w-1) #{j in [0, l-1]: sig_j = t} <= chain_t[L]
  B3'         sum n [l + (2k-1)(w-1)] >= |Z_k|
Cost per piece = TILE l + PIECE + V w. For fixed (sig, parity of l) every coefficient is bilinear in (w, (l-rho)/2)
between breakpoints, so the corner columns (each breakpoint c taken as c-1, c, c+1) give the exact LP optimum
over all integer (w, l) in [1, 2e6]^2.
usage: python3 lpbound2.py
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction")
from lpbound import simplex, Zk, MX1, SETTLE, BUDGET, BIG, D  # noqa: E402

ce = [json.loads(l) for l in open(D + "cells2_8.jsonl")]
M = sum(r["m"] for r in ce)
ABs = [(a, 0) for a in [1, 2, 4, 8, 16, 32, 64, 128, 256, 1024, 4096]] + \
      [(1, b) for b in [1, 2, 4, 8, 16, 32, 64, 128, 256, 1024, 4096]]
WS0 = [int(W) for W in ce[0]["abD"]["1,0"]]
WS = [1] + WS0
LG = [int(L) for L in ce[0]["chainD"]]
ab = {}
for t, key in (("D", "abD"), ("I", "abI")):
    for (a, b) in ABs:
        for W in WS0:
            ab[(t, a, b, W)] = sum(r[key][f"{a},{b}"][str(W)] for r in ce) / M
        ab[(t, a, b, 1)] = 1.0
chain = {(t, L): sum(r["chain" + t][str(L)] for r in ce) / M for t in "DI" for L in LG}


def cnt(sig, l, t, lo, hi):
    """#{j in [lo, hi]: sig_j = t}; sig_j = sig iff j even. Vectorised over l, lo, hi."""
    hi = np.asarray(hi, float)
    lo = np.broadcast_to(np.asarray(lo, float), hi.shape)
    ok = hi >= lo
    ev = np.floor(hi / 2) - np.ceil(lo / 2) + 1            # even j in [lo, hi]
    od = (hi - lo + 1) - ev
    same = (sig == t)
    return np.where(ok, np.where(same, ev, od), 0.0)


def build(s_fix=None):
    Wc = sorted(set([1] + WS0 + [W - 1 for W in WS0] + [BIG]) - {0})
    base = set([1] + [a + b - 1 for (a, b) in ABs] + [a + b for (a, b) in ABs] + [2 * k - 1 for k in Zk]
               + [L - 1 for L in LG] + LG + [BIG - 1])
    Lb = sorted({c + d for c in base for d in (-1, 0, 1)} - {0, -1} | {1, 2, BIG})
    cols = [(sg, w, l) for sg in "DI" for w in Wc for l in Lb]
    sig = np.array([c[0] for c in cols])
    w = np.array([c[1] for c in cols], float)
    l = np.array([c[2] for c in cols], float)
    land = np.where(l % 2 == 0, sig, np.where(sig == "D", "I", "D"))
    rows, rhs, kind = [], [], []
    for t in "DI":
        rows.append(w * cnt_v(sig, l, t, 0, l - 1)); rhs.append(1.0); kind.append(0)
    rows.append(w * ((sig == "D").astype(float) - (land == "D").astype(float))); rhs.append(0.0); kind.append(0)
    if s_fix is not None:
        rows.append(w); rhs.append(s_fix); kind.append(0)
    for t in "DI":
        for (a, b) in ABs:
            c_ab = cnt_v(sig, l, t, b, l - a)
            for W in WS:
                rows.append(np.where(w >= W, w * c_ab, 0.0)); rhs.append(ab[(t, a, b, W)]); kind.append(1)
        c_all = cnt_v(sig, l, t, 0, l - 1)
        for L in LG:
            rows.append(np.where(l >= L, (w - 1) * c_all, 0.0)); rhs.append(chain[(t, L)]); kind.append(1)
    for k in sorted(Zk):
        rows.append(l + (2 * k - 1) * (w - 1)); rhs.append(Zk[k]); kind.append(-1)
    A, rhs, kind = np.array(rows), np.array(rhs), np.array(kind)
    dead = np.zeros(len(w), bool)
    for i in np.flatnonzero((kind == 1) & (rhs <= 0)):
        dead |= A[i] > 0
    keep = ~((kind == 1) & (rhs <= 0))
    A, rhs, kind = A[keep][:, ~dead], rhs[keep], kind[keep]
    sig, w, l = sig[~dead], w[~dead], l[~dead]
    live = ~((kind == 1) & (np.abs(A).sum(1) == 0))
    A, rhs, kind = A[live], rhs[live], kind[live]
    rng = np.random.default_rng(1)
    rhs = rhs + np.where(kind == 1, 1e-9 * (1 + rng.random(len(rhs))), 0.0)
    rhs = rhs - np.where(kind == -1, 1e-9 * (1 + rng.random(len(rhs))), 0.0)
    return sig, w, l, A, rhs, kind


def cnt_v(sig, l, t, lo, hi):
    out = np.zeros(len(l))
    for sg in "DI":
        mk = sig == sg
        lo_ = lo[mk] if np.ndim(lo) else lo
        out[mk] = cnt(sg, l[mk], t, lo_, hi[mk])
    return out


def solve(TILE, PIECE, V, s_fix=None):
    sig, w, l, A, rhs, kind = build(s_fix)
    cost = TILE * l + PIECE + V * w
    sc = w * l
    res = simplex(cost / sc, A / sc, rhs, kind)
    if res is None:
        return None
    xs, val, its = res
    x = xs / sc
    cov = x * w * l / 2.0
    return dict(body=round(val * MX1 / 1e6 + SETTLE, 2), S=round(float((x * w).sum()), 4), P=round(float(x.sum()), 4),
                tiles=round(float((x * l).sum()), 4), its=its, shape=A.shape,
                mix=[(str(sig[j]), int(w[j]), int(l[j]), round(float(cov[j]), 4)) for j in np.argsort(-cov)[:10] if cov[j] > 1e-4])


if __name__ == "__main__":
    lines = []
    pr = lambda s: (lines.append(s), print(s, flush=True))
    pr(f"8 blocks, m = {M:,}; space-tracked LP; cells {ABs}; W {WS0}; chain L {LG}; B3' k {sorted(Zk)}")
    for TILE, PIECE, V, tag in [(2.84, 15.0, 2.451, "REALISED: TILE 2.84 (P9.3), PIECE 15 (P10.2 low end), V = L2 MLP 1.33 + spell base 1.121"),
                                (2.84, 15.0, 1.791, "REALISED tile/piece, V = L1 MLP 0.67 + spell base 1.121"),
                                (2.84, 5.92, 1.19, "TILE 2.84, PIECE seal floor 5.92, V = L1 MLP 0.67 + word_copy_le16 0.52"),
                                (1.33, 5.92, 1.19, "ALLOWANCE: TILE = one L2 MLP hop 1.33, PIECE 5.92, V 1.19 (P9.3/P10.2 reject)")]:
        o = solve(TILE, PIECE, V)
        pr(f"\n{tag}\n  LP min body = {o['body']:.2f} ms x1 (budget {BUDGET}; margin {BUDGET - o['body']:+.2f});"
           f" optimum |S| {o['S']} m, P_S {o['P']} m, tiles {o['tiles']} m  [{o['shape'][0]} rows x {o['shape'][1]} cols, {o['its']} pivots]")
        pr("  optimal piece mix (start space, w, l, share of the 2m points covered): " + str(o["mix"]))
        curve = []
        for s in [0.02, 0.05, 0.1, 0.2, 0.3, 0.5, 0.7, 1.0, 1.5]:
            q = solve(TILE, PIECE, V, s_fix=s)
            curve.append(f"{s}:{q['body'] if q else 'infeasible'}")
        pr("  min body at fixed |S|/m: " + "  ".join(curve))
    open(D + "lpbound2.txt", "w").write("\n".join(lines) + "\n")
