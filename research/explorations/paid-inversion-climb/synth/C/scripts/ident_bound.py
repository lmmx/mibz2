#!/usr/bin/env python3
"""ident_bound.py (cell identifiers, INV1): exhaustive caps for the identifier-cell STOP.

1. Local pair rules. A deletion rule that decides at row v from what the row-order passes (front, Pass 1, wiring)
   see at v, without reading a neighbour's key, must keep the L-bytes and F-bytes of deletable rows disjoint
   (otherwise two text-adjacent visits can both be deleted): D is inside A x B with A and B disjoint, which is a
   directed cut of the bigram graph of eligible visits (v absorbed by u = LF(v) needs wlen[i-1] = 1 and
   wlen[i] = 1). For every block and pooled we report the greedy cut (ident_pairs.fit_split) and the exact upper
   bound 1/2 * sum_x max(out_x, in_x) (every cut edge has its tail in A and its head in B), per block (rule chosen
   per block, the most favourable case) and pooled.
   Tighter, exact: for nonnegative weights the best B given A is the complement of A, so the max cut is
   max over A of sum_{a in A, b not in A} w_ab. We enumerate all 2^K subsets of the K = 22 bytes with the most
   incident weight and add the whole weight of every edge touching another byte (an upper bound on what those
   edges can add): UB_exact = max_top + residual.
2. Repeats. Identifier streak strings that occur more than once in a block: visits removable if every copy after
   the first were free (sum (count - 1) * length), the upper limit of any copy/twin mechanism for identifiers.
4. A 2-gram De Bruijn rule (debruijn2Elim, research/lean-bwt/LeanBwt/TwoStepSelection.lean:689, exact for disjoint
   A2, B2 by :696): x deleted iff L x < F x > F2 x in byte order (A2 = {(a,b): a < b}, B2 = {(a,b): a > b}), plus
   the same side conditions; F2 of visit i is text[off[i] + 2]. A concrete lower bound for 2-gram rules.
3. Classes of the streak strings: GUID (holds an uppercase hex 4-4-4 fragment), SHA-1 (30+ lowercase hex once quotes are\n   stripped), other.

Usage: python3 ident_bound.py [--json out.json]
"""
import json
import re
import sys
from collections import Counter
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from ident_pairs import fit_split, prep, rule_counts  # noqa: E402
from load import blocks  # noqa: E402  (ident_pairs put captures/ on sys.path)

# streaks are cut by the non-literal visits at both ends, so classes test fragments: a GUID streak looks like
# b'99$0EF8A40C-5CE8-4302-BACA-3B0B69926C6', a SHA-1 streak like b'"cbff8d4b3b7b35f905ef3147a7a6cb88845a774'
GUID = re.compile(rb"[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4}")
SHA1 = re.compile(rb"[0-9a-f]{30,}")


def bigram_weights(P, ident_only=False):
    ok = P["prev_lit"] & P["self_lit"]
    if ident_only:
        ok = ok & P["ident"]
    W = np.zeros((256, 256), np.int64)
    np.add.at(W, (P["Lb"][ok], P["Fb"][ok]), 1)
    np.fill_diagonal(W, 0)  # a = b can never be cut (A and B disjoint)
    return W


def cut_ub(W):
    out = W.sum(axis=1)
    inn = W.sum(axis=0)
    return int(np.maximum(out, inn).sum()) // 2


def exact_cut_ub(W, K=22):
    """max over A of the directed cut A -> complement on the top-K bytes, exhaustively, plus the residual weight."""
    tot = W.sum(axis=0) + W.sum(axis=1)
    top = np.argsort(-tot, kind="stable")[:K]
    Wt = W[np.ix_(top, top)].astype(np.float64)
    resid = int(W.sum() - W[np.ix_(top, top)].sum())
    outw = Wt.sum(axis=1)
    bits = np.arange(K, dtype=np.int64)
    best = 0.0
    chunk = 1 << 18
    for s in range(0, 1 << K, chunk):
        idx = np.arange(s, min(1 << K, s + chunk), dtype=np.int64)
        X = ((idx[:, None] >> bits) & 1).astype(np.float64)
        cut = X @ outw - np.einsum("ij,ij->i", X @ Wt, X)
        best = max(best, float(cut.max()))
    return int(round(best)), resid


def streak_strings(P):
    text, off = P["text"], P["off"]
    res = []
    for a, e in zip(P["st"].tolist(), P["en"].tolist()):
        o0 = int(off[a])
        s = e - a
        res.append(text[o0:o0 + s].tobytes() if o0 + s <= len(text) else
                   np.concatenate([text[o0:], text[:o0 + s - len(text)]]).tobytes())
    return res


def classify(s):
    if GUID.search(s):
        return "guid"
    if SHA1.fullmatch(s.strip(b'"')):
        return "sha1"
    return "other"


def main():
    Ps = [prep(b) for b in blocks()]
    out = {}
    for tag in ("x1", "dev"):
        R = [P for P in Ps if P["b"][0] == tag]
        m = sum(P["m"] for P in R)
        idv = sum(int(P["ident"].sum()) for P in R)
        ub_blk = 0
        ub_blk_id = 0
        greedy_blk = 0
        Wp = np.zeros((256, 256), np.int64)
        for P in R:
            W = bigram_weights(P)
            Wp += W
            ub_blk += cut_ub(W)
            ub_blk_id += cut_ub(bigram_weights(P, True))
            sc, A, B = fit_split([P], "all", iters=6)
            greedy_blk += sc
        ub_pool = cut_ub(Wp)
        ex_top = ex_res = ex_top_id = ex_res_id = 0
        Wp_id = np.zeros((256, 256), np.int64)
        for P in R:
            t, r = exact_cut_ub(bigram_weights(P))
            ex_top += t; ex_res += r
            Wi = bigram_weights(P, True)
            Wp_id += Wi
            t, r = exact_cut_ub(Wi)
            ex_top_id += t; ex_res_id += r
            nid = int(P["ident"].sum())
            print(f"    {P['b'][0]}-b{P['b'][1]}: identifier share of m {nid/P['m']:.4f}; identifier local-rule exact UB "
                  f"{(t+r)/nid:.4f} of its identifier visits")
        pt, pr = exact_cut_ub(Wp_id)
        elig = int(sum(int((P["prev_lit"] & P["self_lit"]).sum()) for P in R))
        print(f"{tag}: m {m}; eligible visits (u literal and v literal) {elig} ({elig/m:.4f} m)")
        print(f"  local pair rule, per-block choice: greedy {greedy_blk} ({greedy_blk/m:.4f} m), "
              f"exact UB {ub_blk} ({ub_blk/m:.4f} m); identifier-only UB {ub_blk_id} ({ub_blk_id/idv:.4f} of identifier visits)")
        print(f"  local pair rule, one rule for all blocks: exact UB {ub_pool} ({ub_pool/m:.4f} m)")
        print(f"  exact top-22 enumeration, per-block rule: all visits max {ex_top} + residual {ex_res} = "
              f"{ex_top+ex_res} ({(ex_top+ex_res)/m:.4f} m); identifier visits max {ex_top_id} + residual {ex_res_id} = "
              f"{ex_top_id+ex_res_id} ({(ex_top_id+ex_res_id)/idv:.4f} of identifier visits; top part alone {ex_top_id/idv:.4f})")
        print(f"  exact top-22 enumeration, one rule for all blocks, identifier visits: {pt} + {pr} = {pt+pr} "
              f"({(pt+pr)/idv:.4f} of identifier visits)")
        d2 = d2i = 0
        for P in R:
            n = len(P["text"])
            F2 = P["text"][(P["off"] + 2) % n]
            Lb, Fb = P["Lb"].astype(np.int16), P["Fb"].astype(np.int16)
            ok = P["prev_lit"] & P["self_lit"] & (Lb < Fb) & (Fb > F2.astype(np.int16))
            d2 += int(ok.sum()); d2i += int((ok & P["ident"]).sum())
        print(f"  2-gram rule L < F > F2: valid deletions {d2} ({d2/m:.4f} m), identifier {d2i} ({d2i/idv:.4f} of identifier visits)")
        # repeats and classes
        rem = 0
        rep_streaks = 0
        nstreak = 0
        cls = Counter()
        cls_vis = Counter()
        for P in R:
            ss = streak_strings(P)
            c = Counter(ss)
            nstreak += len(ss)
            for s, k in c.items():
                if k > 1:
                    rem += (k - 1) * len(s)
                    rep_streaks += k
            for s in ss:
                cl = classify(s)
                cls[cl] += 1
                cls_vis[cl] += len(s)
        print(f"  repeats: {rep_streaks} of {nstreak} streaks are repeated strings; visits removable if every later copy "
              f"were free: {rem} ({rem/idv:.4f} of identifier visits, {rem/m:.4f} m)")
        print("  classes, share of identifier visits: " +
              ", ".join(f"{k} {cls_vis[k]/idv:.4f} ({cls[k]} streaks)" for k in ("guid", "sha1", "other")))
        out[tag] = dict(m=m, ident=idv, eligible=elig, greedy_blk=greedy_blk, ub_blk=ub_blk, ub_blk_id=ub_blk_id,
                        exact_top=ex_top, exact_res=ex_res, exact_top_id=ex_top_id, exact_res_id=ex_res_id,
                        pool_id_top=pt, pool_id_res=pr, d2=d2, d2_ident=d2i,
                        ub_pool=ub_pool, repeat_removable=rem, repeat_streaks=rep_streaks, streaks=nstreak,
                        classes={k: [cls[k], cls_vis[k]] for k in cls})
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(out) + "\n")


if __name__ == "__main__":
    main()
