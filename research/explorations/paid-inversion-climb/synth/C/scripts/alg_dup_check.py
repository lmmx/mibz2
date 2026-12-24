#!/usr/bin/env python3
"""alg_dup_check.py (climb instance a, cell algebra): independent recount of the premises of climb w's
cell STOP alg-five-families-stop (synth/C/w-feed-w-algebra.md), which the redirect INV1/algebra.md names
as the cover for this cell. It shares no code with w's alg_census.py / alg_price.py.

Build-free: Python 3 + numpy on the 16 shared captures (captures/MANIFEST.json, decoder pin 10ffe9de12b6).
Writes out/alg_dup_check.json (small) and prints a summary. About 30 s.

Per block, from the last column L alone where possible:
  psi    recomputed from L by an explicit per-byte counting LF (LF[i] = C[c] + rank of i among c's), psi[LF] = id;
         compared with the captured psi (derive.py uses a stable argsort).
  cycle  the captured walk is a psi orbit (walk[k+1] = psi[walk[k]], walk[n-1] = p, psi[p] = walk[0]) and a
         permutation of the n rows: psi is ONE n-cycle (exhaustive; w's A1/A2 premise, PROVED per block).
  pieces Psi_S on the thin rows in row (S-rank) order, with successors and return words rebuilt from the walk
         and thin only (not from the captured S, off, wlen): unlabelled breaks where succ(i+1) != succ(i)+1,
         labelled breaks also where the two return words differ as byte strings (w's A4 piece count).
  nonlit tour visits whose return word is longer than one byte (w's A3a count).
Then the A3a and A4 ceilings are recomputed from these counts and from the components w's alg_price.json
records, at the T.atlas() prices, to check the arithmetic of the cell's best ceiling.
"""
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
SYNTH = HERE.parents[1]
sys.path[:0] = [str(SYNTH), str(SYNTH.parent / "captures")]
import tools as T  # noqa: E402
from load import blocks, load  # noqa: E402


def lf_counting(L):
    n = len(L)
    cnt = np.bincount(L, minlength=256)
    C = np.concatenate([[0], np.cumsum(cnt)[:-1]])
    LF = np.empty(n, np.int64)
    for c in np.flatnonzero(cnt):
        where = np.flatnonzero(L == c)
        LF[where] = C[c] + np.arange(len(where))
    return LF


def block_check(b):
    B = load(b)
    n, p = B.n, B.p
    L = np.asarray(B.L)
    LF = lf_counting(L)
    psi = np.empty(n, np.int64)
    psi[LF] = np.arange(n)
    psi_match = bool(np.array_equal(psi, np.asarray(B.psi, np.int64)))
    walk = np.asarray(B.walk, np.int64)
    orbit = bool(np.array_equal(walk[1:], psi[walk[:-1]]) and walk[-1] == p and psi[p] == walk[0])
    perm = bool((np.bincount(walk, minlength=n) == 1).all())
    one_cycle = orbit and perm

    thin = np.asarray(B.thin)
    text = np.asarray(L[walk])                 # text[k] = L[walk[k]] (pre-RLE1)
    Sw = np.flatnonzero(thin[walk])            # output offsets of thin emissions, tour order
    rows_t = walk[Sw]                          # thin rows in tour order
    m = len(Sw)
    wl = np.diff(np.concatenate([Sw, [Sw[0] + n]]))
    rank = np.full(n, -1, np.int64)
    rank[np.flatnonzero(thin)] = np.arange(m)  # S-rank = order of thin rows by row index
    r_t = rank[rows_t]
    succ = np.empty(m, np.int64)
    succ[r_t] = np.roll(r_t, -1)
    off_r = np.empty(m, np.int64)
    off_r[r_t] = Sw
    wl_r = np.empty(m, np.int64)
    wl_r[r_t] = wl

    tr = succ[1:] == succ[:-1] + 1
    cand = np.flatnonzero(tr & (wl_r[1:] == wl_r[:-1]))
    tb = np.concatenate([text, text[:64]]).tobytes()   # words wrap past n at most once
    same = np.zeros(m - 1, bool)
    longest = int(wl.max())
    if longest > 64:
        tb = np.concatenate([text, text[:longest]]).tobytes()
    for i in cand.tolist():
        a, c, w = int(off_r[i]), int(off_r[i + 1]), int(wl_r[i])
        same[i] = tb[a:a + w] == tb[c:c + w]
    lab = tr & same
    st = np.concatenate([[0], np.flatnonzero(~lab) + 1])
    ln = np.diff(np.concatenate([st, [m]]))
    return {
        "tag": b[0], "idx": b[1], "n": int(n), "m": int(m),
        "psi_match": psi_match, "one_cycle": one_cycle,
        "pieces_unlab": int(1 + (~tr).sum()), "pieces_lab": int(len(st)),
        "pieces_lab_singletons": int((ln == 1).sum()),
        "nonliteral_visits": int((wl > 1).sum()),
    }


def main():
    out = [block_check(b) for b in blocks()]
    for r in out:
        print(json.dumps(r), flush=True)
    pooled = {}
    for tag in ("x1", "dev"):
        rs = [r for r in out if r["tag"] == tag]
        P = {k: sum(r[k] for r in rs) for k in ("n", "m", "pieces_unlab", "pieces_lab",
                                                  "pieces_lab_singletons", "nonliteral_visits")}
        P["psi_match_all"] = all(r["psi_match"] for r in rs)
        P["one_cycle_all"] = all(r["one_cycle"] for r in rs)
        pooled[tag] = P

    # w's committed outputs, compared field by field
    W = json.loads((HERE / "out" / "alg_census.json").read_text())["pooled"]
    cmp = {tag: {k: (pooled[tag][k], W[tag].get(k)) for k in ("m", "pieces_unlab", "pieces_lab",
                                                               "pieces_lab_singletons", "nonliteral_visits",
                                                               "one_cycle_all")}
           for tag in ("x1", "dev")}
    agree = all(a == b for d in cmp.values() for a, b in d.values())

    # A3a ceiling from my counts (x1 scaling by m, as in the cell file): bands x wire_band + nonlit x wire_row
    # deleted, one extra L1 lookup per non-literal hop added
    A = T.atlas()
    ns = {k: A[k]["ns_10t"] for k in ("wire_band", "wire_row", "rand_hop_mlp_open_l1")}
    k1 = T.N["m"] / pooled["x1"]["m"]
    nl = pooled["x1"]["nonliteral_visits"] * k1
    a3a_replaced = (T.N["bands"] * ns["wire_band"] + nl * ns["wire_row"]) * 1e-6
    a3a_lookup = nl * ns["rand_hop_mlp_open_l1"] * 1e-6
    a3a_ceiling = a3a_replaced - a3a_lookup

    # A4 ceiling from w's recorded charged-body components (arithmetic check only)
    Wp = json.loads((HERE / "out" / "alg_price.json").read_text())
    cb = Wp["x1"]["F4_sadic"]["charged_body"]
    a4 = cb["gross_ms"] - cb["probe_ms"] - cb["identify_ms"] - cb["select_ms"]
    a4_identify_mine = T.N["m"] * 0.10 * 1e-6          # identification floor 0.10 ns a row over all m
    # removed-visit price at which the bands-free A4 ceiling reaches the bar, holding its costs fixed
    rows = cb["rows_removed"]
    gross_at = lambda v: cb["gross_ms"] + rows * (v - 2.6) * 1e-6   # noqa: E731
    v_cross = 2.6 + (T.BAR_MS - a4) / (rows * 1e-6)

    res = {"blocks": out, "pooled": pooled, "compare_with_w": cmp, "all_counts_agree": agree,
           "scale_x1": k1,
           "A3a": {"nonliteral_x1_scaled": nl, "replaced_ms": a3a_replaced, "extra_lookup_ms": a3a_lookup,
                   "ceiling_ms": a3a_ceiling},
           "A4": {"ceiling_from_components_ms": a4, "identify_floor_ms_mine": a4_identify_mine,
                  "w_ceiling_ms": Wp["x1"]["F4_sadic"]["ceiling"],
                  "removed_visit_price_to_cross_bar_ns": v_cross,
                  "gross_at_3ns_ms": gross_at(3.0)},
           "bar_ms": T.BAR_MS,
           "cell_max_ceiling_ms": max(a3a_ceiling, a4, 4.6, 0.0)}
    (HERE / "out" / "alg_dup_check.json").write_text(json.dumps(res, indent=1) + "\n")
    print(json.dumps({k: res[k] for k in ("pooled", "all_counts_agree", "A3a", "A4", "cell_max_ceiling_ms")},
                     indent=1))


if __name__ == "__main__":
    main()
