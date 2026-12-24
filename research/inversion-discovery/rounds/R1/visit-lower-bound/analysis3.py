"""R1 visit-lower-bound, part 3.
(i) gap-filling bound for ANY retained set R containing a target set S (no locality assumed):
    with components k(R) and P_adj(R) >= k(R) (pieces that never cross a gap of R),
    c_v |R| + c_P k(R) >= c_v |S| + c_P + sum over S-gaps g (rows between consecutive S rows) of min(c_v g, c_P)
    -> report |S|, k(S), sum_g, and the bound for several (c_v, c_P) pairs (ns), per block.
(ii) numerical check of the piece upper bound P_rl_adj(R) <= 3 k(R) + N_cut(R),
     N_cut(R) = #{domain cuts c of psi : psi(c-1) not in R or psi(c) not in R}.
usage: python3 analysis3.py ID [ID ...]"""
import json, sys, time
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound")
import lz, tourstats as TS  # noqa: E402

PAIRS = {"floor_seal": (0.9326 + 0.2151, 5.9209),                 # chase + wiring floors; seal floor
         "floor_seal_arena": (0.9326 + 0.2151, 5.9209 + 7.7853),   # + elim_construct floor per strip
         "price_direct": (42.644 / 26.567581 + 13.312 / 26.567581, 11.5415 + 8.65 + 11.5421)}


def gapbound(n, S_rows, p):
    s = np.unique(np.append(S_rows, p))
    g = np.diff(s) - 1                      # rows strictly between consecutive S rows
    out = dict(S=len(s), kS=1 + int((g > 0).sum()), gaps_pos=int((g > 0).sum()), gap_rows=int(g.sum()))
    for name, (cv, cp) in PAIRS.items():
        out[name] = round((cv * len(s) + cp + np.minimum(cv * g, cp).sum()) / 1e6, 4)  # ms per block
    return out


def ncut(b, mask):
    psi = b.psi()
    c = np.flatnonzero(psi[1:] != psi[:-1] + 1) + 1    # domain cuts (F rows where a new piece starts)
    return int((~(mask[psi[c - 1]] & mask[psi[c]])).sum()), len(c)


def main(ids):
    for i in ids:
        t0 = time.time()
        b = B.load(i)
        n, p = b.n, b.p
        st, ln, by = b.runs()
        out, _ = lz.parse(b)
        isa = b.isa()
        sA = isa[out["A"][0]]
        sB = isa[out["B"][0] + out["B"][1] - 1]
        rec = dict(id=i, n=n, m=int(b.open_retained().sum()), gapA=gapbound(n, sA, p), gapB=gapbound(n, sB, p))
        if i in (1, 52, 165, 274):
            H = TS.Hasher(b.T)
            chk = {}
            fams = {"open16": b.open_retained()}
            mk = np.zeros(n, bool); mk[st] = True; mk[p] = True; fams["runstarts"] = mk
            mk = np.zeros(n, bool); mk[sA] = True; mk[p] = True; fams["lzA"] = mk
            for f, mk in fams.items():
                s = TS.stats(b, mk, H)
                nc, cuts = ncut(b, mk)
                chk[f] = dict(P_rl_adj=s["P_rl_adj"], k=s["k"], N_cut=nc, cuts=cuts, bound=3 * s["k"] + nc,
                              holds=s["P_rl_adj"] <= 3 * s["k"] + nc)
            rec["piece_bound_check"] = chk
        rec["secs"] = round(time.time() - t0, 1)
        print(json.dumps(rec), flush=True)


if __name__ == "__main__":
    main([int(x) for x in sys.argv[1:]])
