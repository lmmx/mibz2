#!/usr/bin/env python3
"""Residency of the chase stream of link decoders (Open's class) on the i9 L2/L1 geometry.

Class: links over Open's retained rows R (LIMIT 16 + primary), one entry per row, chased in tour order.
Each chase step reads the entry of the current row (a dependent load in its lane). Every row is read
exactly once (single-cycle tour, Lean tourLength_eq_totalWidth_of_singleCycle), so all reuse is spatial.

Streams (row ranks in time order; the time order is what any exact chase produces; the oracle sa is used
only to obtain it for counting):
  lane1      one chain from the primary row
  open12     Open's schedule: 96 anchors at D-ranks (mark + i*m//96) mod m (out_tail_tour.rs:979), 12 lanes,
             each takes the next unstarted segment in anchor order, round-robin one step per lane
Layouts: entry of row x at byte rank(x)*e, rank = D (row order) or I (rank of x in R by (L[x], x));
  e in {4, 2.25, 2, 1, 0.5} B (4 = Open's links; 2.25 = 18-bit packed successor; <= 1 = compressed forms).
Caches: 64 B lines; set-assoc 4-way LRU (sim_b2.py calibration) at 256 KiB / 32 KiB; fully associative
  Belady OPT (minimum over all replacement policies for that stream) at 256 KiB / 32 KiB.
Pointwise law check: P(miss | first visit of a thin run) vs P(miss | other visit), D4 lane1 LRU 256K.
Tiled chase TC(K, W): K contiguous D-windows, W anchors, per-window FIFOs of parked lanes (exact schedule).
Usage: python3 sim_links.py ID... > sim.jsonl   (<= 8 ids; ~4-8 s per block)
"""
import sys, json, heapq
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B


def lru_flags(lines, size, ways=4, line=64):
    nsets = size // (line * ways)
    sets = [[] for _ in range(nsets)]
    out = bytearray(len(lines))
    for k, ln in enumerate(lines.tolist()):
        s = sets[ln % nsets]
        if ln in s:
            if s[0] != ln:
                s.remove(ln); s.insert(0, ln)
        else:
            out[k] = 1
            s.insert(0, ln)
            if len(s) > ways:
                s.pop()
    return np.frombuffer(bytes(out), np.uint8)


def opt_misses(lines, size, line=64):
    """Belady MIN, fully associative, capacity size/line lines."""
    C = size // line
    N = len(lines)
    o = np.argsort(lines, kind='stable')
    nxt = np.full(N, N + 1, np.int64)
    same = lines[o[1:]] == lines[o[:-1]]
    nxt[o[:-1][same]] = o[1:][same]
    res = {}
    heap = []
    miss = 0
    for i, (ln, nu) in enumerate(zip(lines.tolist(), nxt.tolist())):
        if ln in res:
            res[ln] = nu
            heapq.heappush(heap, (-nu, ln))
            continue
        miss += 1
        if len(res) >= C:
            while True:
                negnu, cand = heapq.heappop(heap)
                if res.get(cand) == -negnu:
                    del res[cand]
                    break
        res[ln] = nu
        heapq.heappush(heap, (-nu, ln))
    return miss


def open12(dseq, m, mark, nanch=96, lanes=12):
    """Open's anchored lane schedule over the tour (dseq = D-ranks in time order)."""
    pos = np.empty(m, np.int64); pos[dseq] = np.arange(m)
    anch = [(mark + i * m // nanch) % m for i in range(nanch)]
    apos = sorted(set(pos[a] for a in anch))
    nextpos = {apos[k]: (apos[k + 1] if k + 1 < len(apos) else m) for k in range(len(apos))}
    segs = [(pos[a], nextpos[pos[a]]) for a in dict.fromkeys(anch)]   # in anchor order
    out = []
    active = []
    si = 0
    while si < len(segs) and len(active) < lanes:
        active.append(list(segs[si])); si += 1
    while active:
        nxt_active = []
        for seg in active:
            out.append(seg[0]); seg[0] += 1
            if seg[0] < seg[1]:
                nxt_active.append(seg)
            elif si < len(segs):
                nxt_active.append(list(segs[si])); si += 1
        active = nxt_active
    t = np.array(out, np.int64)
    assert len(t) == m and len(np.unique(t)) == m
    return dseq[t]


def tiled(dseq, m, mark, K, W, e=4):
    """Exact schedule of the tiled chase TC(K, W). Returns counters."""
    succ = np.empty(m, np.int64); succ[dseq] = np.roll(dseq, -1)
    S = -(-m // K)
    isa = np.zeros(m, bool)
    anch = list(dict.fromkeys((mark + i * m // W) % m for i in range(W)))
    isa[anch] = True
    succ_l = succ.tolist(); isa_l = isa.tolist()
    fifo = [[] for _ in range(K)]
    for a in anch:
        fifo[a // S].append(a)
    remaining = len(anch); sweeps = 0; switches = 0; acts = 0; steps = 0; touched = 0
    while remaining:
        sweeps += 1
        for j in range(K):
            q = fifo[j]
            if not q:
                continue
            fifo[j] = []
            acts += 1
            lines = set()
            for x in q:
                while True:
                    steps += 1
                    lines.add((x * e) // 64)
                    y = succ_l[x]
                    if isa_l[y]:
                        remaining -= 1
                        break
                    wy = y // S
                    if wy == j:
                        x = y
                        continue
                    fifo[wy].append(y); switches += 1
                    break
            touched += len(lines)
    assert steps == m
    return dict(K=K, W=len(anch), slice_kib=S * e / 1024, sweeps=sweeps, switches=switches, acts=acts,
                reload_B_per_step=acts * S * e / m, touched_lines_per_step=touched / m)


def tiled_order(dseq, m, mark, K, W):
    """D-ranks in the processing order of TC(K, W) (same schedule as tiled())."""
    succ = np.empty(m, np.int64); succ[dseq] = np.roll(dseq, -1)
    S = -(-m // K)
    isa = np.zeros(m, bool)
    anch = list(dict.fromkeys((mark + i * m // W) % m for i in range(W)))
    isa[anch] = True
    succ_l = succ.tolist(); isa_l = isa.tolist()
    fifo = [[] for _ in range(K)]
    for a in anch:
        fifo[a // S].append(a)
    remaining = len(anch); out = []
    while remaining:
        for j in range(K):
            q = fifo[j]
            if not q:
                continue
            fifo[j] = []
            for x in q:
                while True:
                    out.append(x)
                    y = succ_l[x]
                    if isa_l[y]:
                        remaining -= 1
                        break
                    if y // S == j:
                        x = y
                        continue
                    fifo[y // S].append(y)
                    break
    return np.array(out, np.int64)


def pk_stream(dseq, lane_pos, m, crun, sb):
    """Packed-successor chase PK: per step 1 dependent load of the sb-bit successor field (chain) plus the
    off-chain code lookup (code-run bitmap word, u16 prefix count per 64 rows, u16 code per code-run) and the
    u16 page store of the emitted code. Arrays laid out contiguously (line numbers)."""
    succ_lines = -(-m * sb // 8 // 64) + 1
    bm0 = succ_lines; bm_lines = -(-m // 512)
    pf0 = bm0 + bm_lines; pf_lines = -(-m // 2048)
    cd0 = pf0 + pf_lines; cd_lines = -(-int(crun.max() + 1) // 32)
    pg0 = cd0 + cd_lines
    chain = (dseq * sb) // 8 // 64
    acc = np.stack([chain, bm0 + dseq // 512, pf0 + dseq // 2048, cd0 + crun[dseq] // 32, pg0 + lane_pos // 32], 1)
    return acc.reshape(-1), (cd0 + cd_lines) * 64


def main(ids):
    for i in ids:
        b = B.load(i)
        n = b.n
        keep = b.open_retained()
        m = int(keep.sum())
        st, ln, by = b.runs()
        r = len(st)
        thin_run = np.repeat(ln <= 16, ln)
        run_of = np.repeat(np.arange(r), ln)
        rows, t, lens = b.tour(keep)
        assert rows[0] == b.p and t[0] == 0 and len(rows) == m
        # exactness spot check of the first return Psi_R from L only (no oracle): walk psi from 3000 rows
        psi = b.psi()
        rng = np.random.default_rng(i)
        nxt_t = np.roll(rows, -1)
        for k in rng.choice(m, 3000, replace=False).tolist():
            x = psi[rows[k]]
            while not keep[x]:
                x = psi[x]
            assert x == nxt_t[k]
        drank = np.cumsum(keep) - 1
        Rrows = np.flatnonzero(keep)
        Io = np.lexsort((Rrows, b.L[Rrows]))
        irank_of_D = np.empty(m, np.int64); irank_of_D[Io] = np.arange(m)
        dseq = drank[rows]
        iseq = irank_of_D[dseq]
        mark = int(drank[b.p])
        out = dict(block=i, n=n, r=r, m=m, thin_runs=int((ln <= 16).sum()),
                   open4_kib=m * 4 / 1024, mark=mark)
        # first visits of thin runs (pointwise law check)
        ro = run_of[rows]
        first = np.zeros(m, bool)
        _, fi = np.unique(ro, return_index=True)
        first[fi] = True
        first &= thin_run[rows]
        streams = {'lane1': (dseq, iseq)}
        o12 = open12(dseq, m, mark)
        streams['open12'] = (o12, irank_of_D[o12])
        for sname, (ds, is_) in streams.items():
            for lay, seq in (('D', ds), ('I', is_)):
                for e in (4, 3.5, 2.25, 2, 1, 0.5):
                    if sname == 'open12' and e not in (4, 2.25, 2, 1, 0.5):
                        continue
                    lines = (seq * e // 64).astype(np.int64) if e != int(e) else (seq * int(e)) // 64 if e >= 1 else seq // int(64 / e)
                    for size in (256 * 1024, 32 * 1024):
                        f = lru_flags(lines, size)
                        out[f'{sname}_{lay}{e}_lru{size//1024}k'] = float(f.mean())
                        if sname == 'lane1' and lay == 'D' and e == 4 and size == 256 * 1024:
                            out['pw_first_miss'] = float(f[first].mean())
                            out['pw_other_miss'] = float(f[~first].mean())
                            out['first_visits'] = int(first.sum())
                            out['first_visits_missed_share'] = float(f[first].sum() / max(1, first.sum()))
                    if (sname == 'lane1' and (lay == 'D' or e <= 1)) or (sname == 'open12' and lay == 'D'):
                        for size in (256 * 1024, 32 * 1024):
                            out[f'{sname}_{lay}{e}_opt{size//1024}k'] = opt_misses(lines, size) / m
        # word classes (return-word lengths in tour order) and code-runs (maximal D-intervals of equal word)
        out['lit_rows'] = int((lens == 1).sum()); out['short_rows'] = int(((lens > 1) & (lens <= 16)).sum())
        out['long_rows'] = int((lens > 16).sum())
        T = b.T
        wD = [None] * m
        for k, (d, tt, ll) in enumerate(zip(dseq.tolist(), t.tolist(), lens.tolist())):
            wD[d] = T[tt:tt + ll].tobytes()
        crb = np.zeros(m, np.int64)
        crb[1:] = [wD[k] != wD[k - 1] for k in range(1, m)]
        crun = np.cumsum(crb)
        out['code_runs'] = int(crun[-1] + 1)
        sb = int(np.ceil(np.log2(m)))
        out['succ_bits'] = sb
        # PK, one lane and open12 (lane_pos = per-lane sequential page position)
        for sname, ds in (('lane1', dseq), ('open12', o12)):
            if sname == 'lane1':
                lp = np.arange(m)
            else:
                # page position: rows of each segment are written to that segment's own page run
                pos = np.empty(m, np.int64); pos[dseq] = np.arange(m)
                lp = pos[ds]      # time index is the segment-local sequential position up to a segment offset
            acc, tot = pk_stream(ds, lp, m, crun, sb)
            out[f'{sname}_pk_kib'] = tot / 1024
            for size in (256 * 1024, 32 * 1024):
                f = lru_flags(acc, size).reshape(-1, 5)
                out[f'{sname}_pk_chain_lru{size//1024}k'] = float(f[:, 0].mean())
                out[f'{sname}_pk_all_lru{size//1024}k'] = float(f.sum(1).mean())
        out['tiled'] = [tiled(dseq, m, mark, K, W) for K in (2, 4, 8) for W in (96, 1024, 8192)]
        for K, W in ((2, 1024), (2, 8192), (4, 8192)):
            ts = tiled_order(dseq, m, mark, K, W)
            for size in (256 * 1024,):
                out[f'tiledLRU_K{K}_W{W}_D4_{size//1024}k'] = float(lru_flags((ts * 4) // 64, size).mean())
                out[f'tiledLRU_K{K}_W{W}_D2_{size//1024}k'] = float(lru_flags((ts * 2) // 64, size).mean())
        print(json.dumps(out), flush=True)


if __name__ == '__main__':
    main([int(x) for x in sys.argv[1:]][:8])
