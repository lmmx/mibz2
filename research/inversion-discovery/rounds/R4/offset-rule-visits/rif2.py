"""R4 offset-rule-visits, part 3: RIF construction work as an interval walk (tree of strand intervals).

Static RIF (rif.py): F = rows of units (maximal D-runs of fusable pairs) of width >= Wmin, Y = succ(F) - {mark}.
Heads = kept rows whose successor is removed.  depth(y) = 1 + depth(pred y) for y in Y (heads depth 0).
The constructor must give every head its final successor next*(x) and composite word.  Done per row it is
|Y| dependent steps (= the visits it removes).  Done per interval: an interval at depth k is a maximal D-run of
removed rows y-1, y with depth equal, preds D-adjacent, and (k >= 2) the preds glued in one interval at k-1.
EVENTS = number of intervals over all depths (each = one interval step: load the image links, split, append).
Also: composite dictionary bytes (one flat word per code group), bytes spelled from composites, Open's own
dictionary estimate (distinct return words of R by content: inline slots 16 B, long words their bytes).

usage: python3 rif2.py ID [ID ...]
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/offset-rule-visits")
import common as C  # noqa: E402
from rif import runs_of_true, reuse_gap  # noqa: E402

B = C.B
WMINS = (2, 3, 4, 6, 8, 12, 16)


def analyse(i):
    t0 = time.time()
    b = B.load(i)
    Tr = C.Tour(b)
    m, succ, ell, dp = Tr.m, Tr.succ, Tr.ell, Tr.dp
    pred = np.empty(m, np.int64)
    pred[succ] = np.arange(m)
    lc = Tr.lcp_adj()
    eqw = (ell[:-1] == ell[1:]) & (lc >= ell[:-1])
    tw = (succ[1:] == succ[:-1] + 1) & eqw
    f2 = tw & (succ[:-1] < m - 1) & eqw[np.minimum(succ[:-1], m - 2)]
    us, ul = runs_of_true(f2)
    uw = ul + 1
    H = C.Hasher(b.T)
    # Open's own dictionary estimate: distinct words of R by content
    hk = H.seg(Tr.t, ell)
    uk, ui = np.unique(np.stack([hk, ell], 1), axis=0, return_index=True)
    dl = ell[ui]
    open_dict = dict(distinct=len(uk), inline_slots=int(((dl >= 2) & (dl <= 16)).sum()),
                     long_words=int((dl > 16).sum()), long_bytes=int(dl[dl > 16].sum()))
    open_dict["bytes_est"] = 16 * open_dict["inline_slots"] + open_dict["long_bytes"]
    gap_all = reuse_gap(Tr.trk // 16)
    rec = dict(id=i, n=b.n, m=m, open_dict=open_dict, near4096_all=round(float((gap_all <= 4096).mean()), 4))
    res = {}
    for wmin in WMINS:
        sel = uw >= wmin
        st, ln = us[sel], uw[sel]
        Fm = np.zeros(m, bool)
        Fm[np.repeat(st, ln) + (np.arange(ln.sum()) - np.repeat(np.cumsum(ln) - ln, ln))] = True
        Ym = np.zeros(m, bool)
        Ym[succ[Fm]] = True
        Ym[dp] = False
        heads = np.flatnonzero(~Ym & Ym[succ])
        depth = np.full(m, -1, np.int64)
        depth[heads] = 0
        glued = np.zeros(m, bool)
        # head intervals: D-adjacent heads whose images are D-adjacent (twin pair) form one interval
        isH = np.zeros(m, bool)
        isH[heads] = True
        fr = heads
        k = 0
        events = 0
        ev_w = []
        while len(fr):
            k += 1
            nx = succ[fr]
            nx = nx[Ym[nx]]
            depth[nx] = k
            y = np.sort(nx)
            ym1 = y - 1
            okp = ym1 >= 0
            g = np.zeros(len(y), bool)
            yy = y[okp]
            q = yy - 1
            cond = Ym[q] & (depth[q] == k) & (pred[q] == pred[yy] - 1)
            if k >= 2:
                cond &= glued[pred[yy]]
            g[okp] = cond
            glued[y] = g
            starts = int((~g).sum())
            events += starts
            # interval widths at this depth
            s_idx = np.flatnonzero(~g)
            ev_w.append(np.diff(np.append(s_idx, len(y))))
            fr = y
        ev_w = np.concatenate(ev_w) if ev_w else np.zeros(0, np.int64)
        # new words of kept rows
        keep_t = ~Ym[Tr.trk]
        kt = np.flatnonzero(keep_t)
        tk = Tr.t[Tr.trk[kt]]
        ell_s = np.diff(np.append(tk, b.n))
        merged = np.diff(np.append(kt, m))
        a_k = Tr.trk[kt]
        fused = merged > 1
        ellD = np.zeros(m, np.int64)
        ellD[a_k] = ell_s
        fusD = np.zeros(m, bool)
        fusD[a_k[fused]] = True
        same = fusD[:-1] & fusD[1:] & (ellD[:-1] == ellD[1:]) & (lc >= ellD[:-1])
        first = fusD.copy()
        first[1:] &= ~same
        gl = ellD[first]
        # distinct composite words by content (dedup would need hashing: priced separately)
        hf = H.seg(Tr.t[a_k[fused]], ell_s[fused])
        dcw = np.unique(np.stack([hf, ell_s[fused]], 1), axis=0, return_index=True)[1]
        dlen = ell_s[fused][dcw]
        base_long = int((ell > 16).sum())
        after_long = int((ell_s > 16).sum())
        r = dict(removed=int(Ym.sum()), removed_per_m=round(float(Ym.sum()) / m, 4), heads=len(heads),
                 max_depth=k - 1 if k else 0, events=events, removed_per_event=round(float(Ym.sum()) / max(events, 1), 3),
                 event_width=C.qstats(ev_w), groups=int(first.sum()), group_rows=round(float(fusD.sum() / max(first.sum(), 1)), 3),
                 dict_bytes_flat=int(gl[gl > 16].sum() + 16 * (gl <= 16).sum()),
                 dict_bytes_dedup=int(dlen[dlen > 16].sum() + 16 * (dlen <= 16).sum()), distinct_composites=len(dcw),
                 covered_bytes=int(ell_s[fused].sum()), d_long=after_long - base_long, long_after=after_long,
                 lit_after=int((ell_s == 1).sum()), removed_near4096=round(float((gap_all[np.flatnonzero(~keep_t)] <= 4096).mean()), 4))
        res[str(wmin)] = r
    rec["base_long"] = int((ell > 16).sum())
    rec["fusion"] = res
    rec["secs"] = round(time.time() - t0, 1)
    return rec


if __name__ == "__main__":
    for i in map(int, sys.argv[1:]):
        print(json.dumps(analyse(i)), flush=True)
