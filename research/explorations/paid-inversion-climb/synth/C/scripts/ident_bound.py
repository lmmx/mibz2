#!/usr/bin/env python3
"""ident_bound.py (cell identifiers, INV1): exhaustive caps for the identifier-cell STOP.

1. Local pair rules. A deletion rule that decides at row v from what the row-order passes (front, Pass 1, wiring)
   see at v, without reading a neighbour's key, must keep the L-bytes and F-bytes of deletable rows disjoint
   (otherwise two text-adjacent visits can both be deleted): D is inside A x B with A and B disjoint, which is a
   directed cut of the bigram graph of eligible visits (v absorbed by u = LF(v) needs wlen[i-1] = 1 and
   wlen[i] = 1). For every block and pooled we report the greedy cut (ident_pairs.fit_split) and the exact upper
   bound 1/2 * sum_x max(out_x, in_x) (every cut edge has its tail in A and its head in B), per block (rule chosen
   per block, the most favourable case) and pooled.
2. Repeats. Identifier streak strings that occur more than once in a block: visits removable if every copy after
   the first were free (sum (count - 1) * length), the upper limit of any copy/twin mechanism for identifiers.
3. Classes, with '"' treated as a delimiter: GUID (8-4-4-4-12 hex, either case), SHA-1 (40 lowercase hex), other.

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

GUID = re.compile(rb"[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}")
SHA1 = re.compile(rb"[0-9a-f]{40}")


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
    core = s.strip(b'"')
    if GUID.search(core):
        return "guid"
    if SHA1.search(core):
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
        elig = int(sum(int((P["prev_lit"] & P["self_lit"]).sum()) for P in R))
        print(f"{tag}: m {m}; eligible visits (u literal and v literal) {elig} ({elig/m:.4f} m)")
        print(f"  local pair rule, per-block choice: greedy {greedy_blk} ({greedy_blk/m:.4f} m), "
              f"exact UB {ub_blk} ({ub_blk/m:.4f} m); identifier-only UB {ub_blk_id} ({ub_blk_id/idv:.4f} of identifier visits)")
        print(f"  local pair rule, one rule for all blocks: exact UB {ub_pool} ({ub_pool/m:.4f} m)")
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
        print("  classes ('\"' as delimiter), share of identifier visits: " +
              ", ".join(f"{k} {cls_vis[k]/idv:.4f} ({cls[k]} streaks)" for k in ("guid", "sha1", "other")))
        out[tag] = dict(m=m, ident=idv, eligible=elig, greedy_blk=greedy_blk, ub_blk=ub_blk, ub_blk_id=ub_blk_id,
                        ub_pool=ub_pool, repeat_removable=rem, repeat_streaks=rep_streaks, streaks=nstreak,
                        classes={k: [cls[k], cls_vis[k]] for k in cls})
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(out) + "\n")


if __name__ == "__main__":
    main()
