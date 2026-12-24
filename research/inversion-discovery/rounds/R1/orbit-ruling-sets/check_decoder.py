"""End-to-end exactness check of the skip decoder (reference, sequential).

The decoder sees: links (psiR = target R-rank, word code -> W from the dictionary), the ruler mask S, the
primary's R-rank, and the twin bit (link-local). Skipped rows (right members of anchored strands) are
NEVER read: their word is the left neighbour's word and their successor is the left neighbour's
target + 1. Output = segments concatenated in ruler-cycle order (offset pass), compared with T.
(W is fetched as T[t : t + ell] at the row's time: the dictionary content Open's seal provides.)
"""
import sys, json
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/orbit-ruling-sets")
import ors
import blocks as B


def skip_set(P, S):
    psiR, twin = P["psiR"], P["twin"]
    K = np.zeros(P["m"], bool)
    for a in np.flatnonzero(P["start"]):
        cur, anchored = a, False
        while True:
            x = cur + 1
            anchored = anchored or bool(S[x])
            if anchored:
                K[x] = True
            nxt = psiR[cur]
            if not twin[nxt]:
                break
            cur = nxt
    return K


def decode(P, S, K, b):
    psiR, ell, tt, jof = P["psiR"], P["ell"], P["tt"], P["jof"]
    T = b.T
    W = lambda r: T[tt[jof[r]]: tt[jof[r]] + ell[r]]
    succ, segs, walked, skipped = {}, {}, 0, 0
    for x in np.flatnonzero(S):
        cur, pieces = x, []
        while True:
            if K[cur]:
                pieces.append(W(cur - 1)); skipped += 1      # left neighbour's word, row cur never read
                nxt = psiR[cur - 1] + 1                       # left neighbour's target + 1
            else:
                pieces.append(W(cur)); walked += 1
                nxt = psiR[cur]
            if S[nxt]:
                succ[x] = nxt
                break
            cur = nxt
        segs[x] = np.concatenate(pieces)
    p0 = P["rank_of"][b.p]
    out, cur, k = [], p0, 0
    while True:
        out.append(segs[cur]); cur = succ[cur]; k += 1
        if cur == p0 or k > len(segs):
            break
    out = np.concatenate(out)
    return dict(closed=bool(cur == p0 and k == len(segs)), exact=bool(len(out) == b.n and np.array_equal(out, T)),
                walked=walked, skipped=skipped)


if __name__ == "__main__":
    for i in [int(x) for x in sys.argv[1:]]:
        b = B.load(i)
        P = ors.prep(b)
        fams = ors.families(P)
        # chase-free selected strand starts (ell >= 17 at the start)
        a0 = np.flatnonzero(P["start"])
        Ssel = np.zeros(P["m"], bool); Ssel[a0[P["ell"][a0] >= 17] + 1] = True; Ssel[P["rank_of"][b.p]] = True
        fams["sel_ell17"] = Ssel
        for name in ("F_top1", "strand_starts", "sel_ell17", "stride_8", "L_top1"):
            S = fams[name]
            K = skip_set(P, S)
            lam, first, sv, *_ = ors.strand_scan(P, S)
            r = decode(P, S, K, b)
            r.update(id=i, fam=name, U=int(sv.sum()), K=int(K.sum()), m=P["m"],
                     walked_ok=bool(r["walked"] == P["m"] - int(sv.sum())), rulers=int(S.sum()))
            print(json.dumps(r), flush=True)
