"""Lane scheduling for P8 vs prefix reuse, lane work = strip steps only (literal bands finish in the scalar refill
path, P9.3). Units: P8 native = R-components (lane.rs next_comp); reuse = row segments (S equal-R-row cuts, cut inside
components => one boundary fix-up each). Greedy list scheduling onto K lanes; efficiency = work / (K * makespan)."""
import sys, json, heapq
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/checks/post-p8-residual')
import blocks as B
import p8ref as P
def eff(units, K):
    h = [0.0] * K
    for u in units:
        t = heapq.heappop(h); heapq.heappush(h, t + u)
    return float(sum(units) / (K * max(h))) if max(h) > 0 else 1.0
for a in sys.argv[1:]:
    b = B.load(int(a)); col = P.Col(b.L, b.p, 16)
    b0, c0 = P.simulate(col, per_band=True)
    xs0 = np.array([q[0] for q in c0['per_band']]); st0 = np.array([q[1] - 1 for q in c0['per_band']])
    cs = np.array([c[0] for c in col.comps])
    cid = np.searchsorted(cs, xs0, side='right') - 1
    cw = np.bincount(cid, weights=st0, minlength=len(cs))
    res = dict(block=int(a), comps=len(cs), max_comp_share=float(cw.max() / cw.sum()),
               p8_comp_eff_K8=eff(cw.tolist(), 8), p8_comp_eff_K16=eff(cw.tolist(), 16))
    _, c1 = P.simulate(col, reuse=True)
    for S in (16, 64, 256, 1024):
        Rr = np.flatnonzero(col.R); cut = [int(Rr[(k * len(Rr)) // S]) for k in range(1, S)]
        _, cS = P.simulate(col, reuse=True, seg_starts=cut, per_band=True)
        xs = np.array([q[0] for q in cS['per_band']]); own = np.array([q[1] - 1 - q[2] for q in cS['per_band']])
        per = np.bincount(np.searchsorted(np.array(cut), xs, side='right'), weights=own, minlength=S)
        # P8 with the same chunking (fix-up at cuts), for a like-for-like comparison
        per8 = np.bincount(np.searchsorted(np.array(cut), xs0, side='right'), weights=st0, minlength=S)
        res[f'S{S}'] = dict(lost_reuse_frac=(c1['reused'] - cS['reused']) / c1['reused'],
                            reuse_eff_K8=round(eff(per.tolist(), 8), 3), reuse_eff_K16=round(eff(per.tolist(), 16), 3),
                            p8chunk_eff_K8=round(eff(per8.tolist(), 8), 3),
                            static_eff=round(float(per.sum() / (S * per.max())), 3) if S <= 16 else None)
    print(json.dumps(res), flush=True)
