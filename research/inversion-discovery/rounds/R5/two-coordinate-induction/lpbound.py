"""R5 two-coordinate-induction, B3-LP: the cheapest conceivable stopping set of Phi under the proven rigidity
constraints (exact LP over the corner columns; own dense simplex, numpy only).

A rigid itinerary-following construction of Phi_S consists of pieces P = (w, l): w line-consecutive S-points that
travel together for l Phi-steps (l tiles; tile j = the block after j steps) and land on w line-consecutive S-points.
Proven constraints (two-coordinate-induction.md B3), counts per m from out/zk8 and out/cells2_8 (8 blocks, exact):
  coverage    sum n w l = 2                                      (the S-excursions partition the 2m-cycle)
  (a,0)-cell  sum_{w >= W} n w (l - a + 1)^+ <= ab[a,0](>=W)     (tile j with l - j >= a lies in ONE run of pairs
                                                                  with F >= a; a = 1: in one Phi-piece)
  (1,b)-cell  sum_{w >= W} n w (l - b)^+ <= ab[1,b](>=W)         (tile j >= b lies in one run with F >= 1, Bk >= b)
  chain       sum_{l >= L} n (w - 1) l <= chain[L]               (all l(w-1) internal tile pairs have F + Bk >= l)
  B3'         sum n [l + (2k-1)(w-1)] >= |Z_k|                   (B3' of the report)
Cost per piece = TILE l + PIECE + V w (V per S-visit); body = 26.5676 x cost/m + settle 14.50 (ms x1).
Reduced costs are bilinear in (w, l) on every cell between consecutive breakpoints, so the corner-column LP has
the same optimum as the LP over all integer (w, l) in [1, 2e6]^2 (2e6 > 2 x the largest block m).
usage: python3 lpbound.py
"""
import json

import numpy as np

D = "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction/out/"
MX1 = 26_567_581
SETTLE = 14.50
BUDGET = 99.60
zk = [json.loads(l) for l in open(D + "zk8.jsonl")]
ce = [json.loads(l) for l in open(D + "cells2_8.jsonl")]
M = sum(r["m"] for r in zk)
assert M == sum(r["m"] for r in ce)
Zk = {int(k): sum(r["Z"][k] for r in zk) / M for k in zk[0]["Z"]}
ABs = sorted(set(tuple(map(int, k.split(","))) for k in ce[0]["ab"]) - {(k, k) for k in range(2, 10000)})
WS0 = [int(W) for W in ce[0]["ab"]["1,0"]]
pts = {(a, b, W): sum(r["ab"][f"{a},{b}"][str(W)] for r in ce) / M for (a, b) in ABs for W in WS0}
WS = [1] + WS0
for (a, b) in ABs:
    pts[(a, b, 1)] = 2.0
LG = [int(L) for L in ce[0]["chain"]]
chain = {L: sum(r["chain"][str(L)] for r in ce) / M for L in LG}
BIG = 2_000_000


def simplex(c, A, b, kind, max_it=60000):
    """min c x s.t. rows A x (<=, >=, =) b by kind in {1, -1, 0}, x >= 0, b >= 0. Slack basis for <=, artificials
    for >= and =. Dantzig pricing, Bland fallback. Returns (x, value, y) or None if infeasible."""
    mr, nv = A.shape
    nsl = int((kind != 0).sum())
    art_rows = np.flatnonzero(kind != 1)
    na = len(art_rows)
    ncol = nv + nsl + na
    T = np.zeros((mr + 1, ncol + 1))
    T[:mr, :nv] = A
    T[:mr, -1] = b
    basis = np.zeros(mr, np.int64)
    si = nv
    for i in range(mr):
        if kind[i] != 0:
            T[i, si] = kind[i]
            if kind[i] == 1:
                basis[i] = si
            si += 1
    for t, i in enumerate(art_rows):
        T[i, nv + nsl + t] = 1.0
        basis[i] = nv + nsl + t
    art = np.arange(nv + nsl, ncol)
    it = [0]

    def run(cost, allowed):
        z = np.zeros(ncol + 1)
        z[:ncol] = cost
        z -= cost[basis] @ T[:mr]
        T[-1] = z
        allowed = np.asarray(allowed)
        stall = 0
        last = T[-1, -1]
        while True:
            ra = T[-1, allowed]
            neg = ra < -1e-11
            if not neg.any():
                return True
            if stall < 50:
                j = int(allowed[np.argmin(ra)])
            else:
                j = int(allowed[np.flatnonzero(neg)[0]])
            col = T[:mr, j]
            ok = col > 1e-11
            if not ok.any():
                return False
            ratio = np.full(mr, np.inf)
            ratio[ok] = T[:mr, -1][ok] / col[ok]
            rmin = ratio.min()
            ties = np.flatnonzero(ratio <= rmin + 1e-13)
            i = int(ties[np.argmin(basis[ties])])
            T[i] /= T[i, j]
            f = T[:, j].copy()
            f[i] = 0.0
            np.subtract(T, np.outer(f, T[i]), out=T)
            basis[i] = j
            it[0] += 1
            if it[0] > max_it:
                raise RuntimeError("iteration limit")
            if T[-1, -1] == last:
                stall += 1
            else:
                stall = 0
                last = T[-1, -1]

    c1 = np.zeros(ncol)
    c1[art] = 1.0
    run(c1, np.arange(ncol))
    if T[-1, -1] < -1e-7:
        return None
    c2 = np.zeros(ncol)
    c2[:nv] = c
    c2[art] = 1e4
    run(c2, np.arange(nv + nsl))
    x = np.zeros(ncol)
    x[basis] = T[:mr, -1]
    # duals from the slack/artificial columns: reduced cost of slack (sign kind) = -kind*y
    return x[:nv], float(c @ x[:nv]), it[0]


def build(s_fix=None):
    Wc = sorted(set([1] + WS0 + [W - 1 for W in WS0] + [BIG]) - {0})
    Lb = sorted(set([1] + [a + b - 1 for (a, b) in ABs] + [a + b for (a, b) in ABs] + [2 * k - 1 for k in Zk]
                    + [L - 1 for L in LG] + LG + [BIG]) - {0})
    cols = np.array([(w, l) for w in Wc for l in Lb], float)
    w, l = cols[:, 0], cols[:, 1]
    rows, rhs, kind = [], [], []
    rows.append(w * l); rhs.append(2.0); kind.append(0)
    if s_fix is not None:
        rows.append(w); rhs.append(s_fix); kind.append(0)
    for (a, b) in ABs:
        for W in WS:
            coef = np.where(w >= W, w * np.maximum(l - a - b + 1, 0), 0.0)
            rows.append(coef); rhs.append(pts[(a, b, W)]); kind.append(1)
    for L in LG:
        rows.append(np.where(l >= L, (w - 1) * l, 0.0)); rhs.append(chain[L]); kind.append(1)
    for k in sorted(Zk):
        rows.append(l + (2 * k - 1) * (w - 1)); rhs.append(Zk[k]); kind.append(-1)
    A = np.array(rows)
    rhs = np.array(rhs)
    kind = np.array(kind)
    # exact elimination: a <= row with rhs 0 forces every column with a positive coefficient to 0
    dead = np.zeros(len(w), bool)
    for i in np.flatnonzero((kind == 1) & (rhs <= 0)):
        dead |= A[i] > 0
    keep_r = ~((kind == 1) & (rhs <= 0))
    A, rhs, kind = A[keep_r][:, ~dead], rhs[keep_r], kind[keep_r]
    w, l = w[~dead], l[~dead]
    # drop <= rows that no live column touches
    live = ~((kind == 1) & (np.abs(A).sum(1) == 0))
    A, rhs, kind = A[live], rhs[live], kind[live]
    # perturb in the relaxing direction (bound stays valid), breaks degeneracy
    rng = np.random.default_rng(1)
    rhs = rhs + np.where(kind == 1, 1e-9 * (1 + rng.random(len(rhs))), 0.0)
    rhs = rhs - np.where(kind == -1, 1e-9 * (1 + rng.random(len(rhs))), 0.0)
    return w, l, A, rhs, kind


def solve(TILE, PIECE, V, s_fix=None):
    w, l, A, rhs, kind = build(s_fix)
    cost = TILE * l + PIECE + V * w
    sc = w * l                                           # columns in coverage units
    res = simplex(cost / sc, A / sc, rhs, kind)
    if res is None:
        return None
    xs, val, its = res
    x = xs / sc
    body = val * MX1 / 1e6 + SETTLE
    cov = x * w * l / 2.0
    return dict(body=round(body, 2), S=round(float((x * w).sum()), 4), P=round(float(x.sum()), 4),
                tiles=round(float((x * l).sum()), 4), its=its, ncols=len(w), nrows=A.shape[0],
                mix=[(int(w[j]), int(l[j]), round(float(cov[j]), 4)) for j in np.argsort(-cov)[:8] if cov[j] > 1e-4])


if __name__ == "__main__":
    lines = []
    pr = lambda s: (lines.append(s), print(s, flush=True))
    pr(f"8 blocks, m = {M:,}; constraints: (a,b) cells {ABs}; W {WS0}; chain L {LG}; B3' k {sorted(Zk)}")
    for TILE, PIECE, V, tag in [(2.84, 15.0, 2.451, "REALISED: TILE 2.84 (P9.3), PIECE 15 (P10.2 low end), V = L2 MLP 1.33 + spell base 1.121"),
                                (2.84, 15.0, 1.791, "REALISED tile/piece, V = L1 MLP 0.67 + spell base 1.121"),
                                (2.84, 5.92, 1.19, "TILE 2.84, PIECE seal floor 5.92, V = L1 MLP 0.67 + word_copy_le16 0.52"),
                                (1.33, 5.92, 1.19, "ALLOWANCE: TILE = one L2 MLP hop 1.33, PIECE 5.92, V 1.19 (P9.3/P10.2 reject)")]:
        o = solve(TILE, PIECE, V)
        pr(f"\n{tag}\n  LP min body = {o['body']:.2f} ms x1 (budget {BUDGET}; margin {BUDGET - o['body']:+.2f});"
           f" optimum |S| {o['S']} m, P_S {o['P']} m, tiles {o['tiles']} m  [{o['nrows']} rows x {o['ncols']} cols, {o['its']} pivots]")
        pr("  optimal piece mix (w, l, share of the 2m points covered): " + str(o["mix"]))
        curve = []
        for s in [0.02, 0.05, 0.1, 0.2, 0.3, 0.5, 0.7, 1.0, 1.5]:
            q = solve(TILE, PIECE, V, s_fix=s)
            curve.append(f"{s}:{q['body'] if q else 'infeasible'}")
        pr("  min body at fixed |S|/m: " + "  ".join(curve))
    open(D + "lpbound.txt", "w").write("\n".join(lines) + "\n")
