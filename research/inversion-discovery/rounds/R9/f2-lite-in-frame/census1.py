"""R9 f2-lite-in-frame, census 1 (task item 1): LZ77 phrases >= 64 B inside Open's frame.

Per block (oracle use labelled: sa / T / the LZ77 parse are ANALYSIS ORACLES, counting only):
  - long phrases (ln >= LAM): count, bytes, visits wholly inside (= OPL hybrid skip), long visits inside,
    copy groups (consecutive copied phrases), cross-check vs rounds/R1/oracle-price-list/out/all233.jsonl;
  - end row isa[e] (e = phrase end): L-run head / tail / retained (P3: a run-head resume is a per-run constant);
  - Open's lane split (96 D-rank anchors, 12 lanes if bits in {17,18} else 8, list scheduling of segments in
    index order, one step per lane per tick): is the source region [q, q+len) fully executed / in finished
    segments / in the same segment when the target lane reaches the visit containing s?
  - length and visits-removed distributions.
Usage: python3 census1.py ID ... > census1.jsonl
"""
import heapq
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..', '..'))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import blocks as B  # noqa: E402

LAM = 64
NANCH = 96


def tour_D(b):
    mask = b.open_retained()
    rows = np.flatnonzero(mask)                      # D order (row order)
    t = b.sa[rows].astype(np.int64)
    order = np.argsort(t, kind='stable')             # tour order -> D rank
    m = len(rows)
    nxD = np.empty(m, np.int64)
    nxD[order[:-1]] = order[1:]
    nxD[order[-1]] = order[0]
    tD = t
    wlD = (t[nxD] - t) % b.n
    wlD[wlD == 0] = b.n
    return mask, rows, tD, order, nxD, wlD


def open_schedule(b, m, order, tD):
    """Open's chase split: anchors at D-ranks (root + i*m//96) % m; lanes take segments in index order.
    Returns per tour index: segment id, exec tick; per segment: start/finish tick."""
    root = int(np.searchsorted(np.flatnonzero(b.open_retained()), b.p))  # D-rank of the mark
    bits = int(np.ceil(np.log2(max(m, 2))))
    lanes = 12 if bits in (17, 18) else 8
    anchors = [(root + i * m // NANCH) % m for i in range(NANCH)]
    pos = np.empty(m, np.int64)
    pos[order] = np.arange(m)                         # D rank -> tour index
    apos = np.array([pos[a] for a in anchors])
    # segment i covers tour indices [apos[i], next anchor pos) cyclically
    srt = np.argsort(apos)
    seg_of = np.empty(m, np.int64)
    off = np.empty(m, np.int64)
    seglen = np.zeros(NANCH, np.int64)
    for k in range(NANCH):
        i = srt[k]
        a = apos[i]
        e = apos[srt[(k + 1) % NANCH]]
        idx = np.arange(a, e) if e > a else np.concatenate((np.arange(a, m), np.arange(0, e)))
        if NANCH == 1:
            idx = np.arange(m)
        seg_of[idx] = i
        off[idx] = np.arange(len(idx))
        seglen[i] = len(idx)
    heap = [(0, l) for l in range(lanes)]
    start = np.zeros(NANCH, np.int64)
    for i in range(NANCH):
        t0, l = heapq.heappop(heap)
        start[i] = t0
        heapq.heappush(heap, (t0 + seglen[i], l))
    finish = start + seglen
    tick = start[seg_of] + off
    return dict(seg_of=seg_of, tick=tick, start=start, finish=finish, lanes=lanes, bits=bits, root=root)


def main():
    ids = [int(x) for x in sys.argv[1:]]
    for i in ids:
        b = B.load(i)
        n = b.n
        isa = b.isa()
        mask, rows, tD, order, nxD, wlD = tour_D(b)
        m = len(rows)
        t_ret = tD[order]                                  # times of visits in tour order
        wl = wlD[order]
        vend = t_ret + wl
        longv = wl > 16
        z = np.load(os.path.join(ROOT, 'rounds', 'R1', 'checks', 'oracle-price-list', 'out', f'lz77_b{i:03d}.npz'))
        st, ln, sr = z['st'], z['ln'], z['sr']
        cp = ln > 0
        # ---- OPL hybrid cross-check at LAM (groups of consecutive copied phrases)
        idx = np.flatnonzero(cp & (ln >= LAM))
        newg = np.ones(len(idx), bool)
        newg[1:] = idx[1:] != idx[:-1] + 1
        gid = np.cumsum(newg) - 1
        gs = st[idx[newg]]
        ge = np.zeros(gid[-1] + 1, np.int64)
        np.maximum.at(ge, gid, st[idx] + ln[idx])
        g = np.searchsorted(gs, t_ret, side='right') - 1
        inside = g >= 0
        gg = np.where(inside, g, 0)
        skipg = inside & (t_ret >= gs[gg]) & (vend <= ge[gg])
        # ---- per phrase
        S, Ln, Q = st[idx], ln[idx], sr[idx]
        E = S + Ln
        # visits wholly inside each phrase
        lo = np.searchsorted(t_ret, S, side='left')
        hi = np.searchsorted(vend, E, side='right')        # vend is increasing in tour order
        vin = np.maximum(hi - lo, 0)
        # long visits inside: prefix sums
        cl = np.concatenate(([0], np.cumsum(longv)))
        lin = np.where(hi > lo, cl[np.maximum(hi, lo)] - cl[lo], 0)
        # end rows
        st_r, ln_r, _ = b.runs()
        head = np.zeros(n, bool); head[st_r] = True
        tail = np.zeros(n, bool); tail[st_r + ln_r - 1] = True
        Ee = np.minimum(E, n - 1)
        er = isa[Ee]
        valid_end = (E < n) & (Q + Ln < n)
        lf = b.lf()
        er_src = isa[np.minimum(Q + Ln, n - 1)]
        dlt = lf[er] - lf[er_src]                       # c-rank distance of the two continuation rows (same L byte)
        adj1 = (np.abs(dlt) == 1) & valid_end
        # resume visit = the visit containing e (last visit with t_ret <= e)
        rv = np.searchsorted(t_ret, E, side='right') - 1
        resume_at_visit_start = t_ret[np.maximum(rv, 0)] == E
        # ---- Open lane split readiness
        sch = open_schedule(b, m, order, tD)
        tick, seg_of = sch['tick'], sch['seg_of']
        dv = np.searchsorted(t_ret, S, side='right') - 1     # target decision visit (contains s)
        qa = np.searchsorted(t_ret, Q, side='right') - 1     # first source visit (contains q)
        qb = np.searchsorted(t_ret, Q + Ln, side='left') - 1  # last source visit overlapping [q, q+len)
        # max exec tick and max segment finish over source visits
        maxtick = np.empty(len(S), np.int64)
        maxfin = np.empty(len(S), np.int64)
        sameseg = np.empty(len(S), bool)
        fin = sch['finish'][seg_of]
        for k in range(len(S)):
            a, c = qa[k], qb[k]
            maxtick[k] = tick[a:c + 1].max()
            maxfin[k] = fin[a:c + 1].max()
            sameseg[k] = bool((seg_of[a:c + 1] == seg_of[dv[k]]).all())
        tt = tick[dv]
        ready_exec = maxtick < tt
        ready_fin = maxfin <= tt
        same_earlier = sameseg & ready_exec
        dist = S - Q
        hist_len = np.histogram(Ln, bins=[64, 128, 256, 512, 1024, 4096, 1 << 30])[0]
        hist_vin = np.histogram(vin, bins=[0, 1, 2, 4, 8, 16, 32, 64, 128, 1 << 30])[0]
        out = dict(id=i, n=n, m=m, r=int(len(st_r)), lanes=sch['lanes'], bits=sch['bits'],
                   z_ge64=int(len(idx)), bytes_ge64=int(Ln.sum()), groups=int(newg.sum()),
                   skip_short=int((skipg & ~longv).sum()), skip_long=int((skipg & longv).sum()),
                   vin_sum=int(vin.sum()), vin_long_sum=int(lin.sum()),
                   end_head=int((head[er] & valid_end).sum()), end_tail=int((tail[er] & valid_end).sum()),
                   end_head_or_tail=int(((head[er] | tail[er]) & valid_end).sum()),
                   end_retained=int((mask[er] & valid_end).sum()), end_valid=int(valid_end.sum()),
                   end_crank_adj=int(adj1.sum()), end_crank_adj_headtail=int((adj1 & (head[er] | tail[er])).sum()),
                   end_crank_le4=int(((np.abs(dlt) <= 4) & valid_end).sum()),
                   resume_at_visit_start=int(resume_at_visit_start.sum()),
                   ready_exec=int(ready_exec.sum()), ready_fin=int(ready_fin.sum()),
                   same_seg_earlier=int(same_earlier.sum()),
                   ready_exec_visits=int(vin[ready_exec].sum()), ready_fin_visits=int(vin[ready_fin].sum()),
                   dist_le_32k=int((dist <= 32768).sum()), dist_le_256k=int((dist <= 262144).sum()),
                   dist_med=int(np.median(dist)), seg_len_med=int(np.median(sch['finish'] - sch['start'])),
                   hist_len=hist_len.tolist(), hist_vin=hist_vin.tolist(),
                   len_mean=float(Ln.mean()), vin_mean=float(vin.mean()))
        print(json.dumps(out), flush=True)


if __name__ == '__main__':
    main()
