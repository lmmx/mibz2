"""Independent check of R7 segment-stitch-delivery counts (build-free; ANALYSIS ORACLES sa, lcp, T, isa).

Written from the candidate's text, not its scripts.  Per block, one JSON line:
  * z (ct.lpf + ct.greedy parse oracle) cross-checked against census-text's per-block z
  * Lemma S on every record; successor-row locality; ascending runs of record times in row order
  * index-arithmetic anchors (record indices in START-ROW order, rooted at the record at row p),
    K = 96 / 256: an END-TO-END functional simulation of D-stitch: 8 interleaved lanes chase succ
    indices, write (seg, reltime) into the visited record, stop at flagged records; followers stitched by
    prefix sums; the acceptance test; then a sequential consumer rebuilds T from (record j, offset o)
    sources and must equal the captured T byte for byte
  * lane efficiency (list scheduling of segments in anchor order, 8 / 12 lanes), measured as
    rounds-of-the-interleaved-loop: (records / lanes) / (number of loop rounds) -- the actual makespan of
    the simulated chase, not a model
  * copies whose source can be in the own segment: (a) ct SRC (one source), (b) ANY source of the full
    phrase length inside the own segment (segment-local LPF >= global phrase length)
  * exact segment-local greedy LZ77 z_seg (sources inside own segment, phrases cut at anchors), K = 96

usage: python3 chk_counts.py BLOCK... > out.jsonl
"""
from __future__ import annotations

import glob
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402

CT_Z = {}
for f in sorted(glob.glob("/home/user/mibz2/research/inversion-discovery/map/census-text/results/lz_corpus.[0-3].tsv")):
    rows = open(f).read().splitlines()
    h = rows[0].split("\t")
    for r_ in rows[1:]:
        c = r_.split("\t")
        CT_Z[int(c[h.index("id")])] = (int(c[h.index("z")]), int(c[h.index("literals")]))


def seg_local_lpf(T, sa64, isa, lvl, lo, hi):
    """segment-local LPF over T[lo:hi): sources restricted to [lo, t), capped at hi"""
    rows = np.sort(isa[lo:hi])
    sub_sa = (sa64[rows] - lo).astype(np.uint32)
    sub_lcp = np.zeros(len(rows), np.uint32)
    if len(rows) > 1:
        sub_lcp[1:] = ct.rmq(lvl, rows[:-1] + 1, rows[1:]).astype(np.uint32)
    LPF, _, _ = ct.lpf(sub_sa, sub_lcp)
    return LPF


def dstitch_sim(n, T, st, ln, x, SRC, lit, K, lanes):
    """functional D-stitch: record table in start-row order; returns acceptance + rebuilt text check"""
    z = len(st)
    o = np.argsort(x, kind="stable")          # record index -> text record
    idx = np.empty(z, np.int64)
    idx[o] = np.arange(z)                      # text record -> record index (row order)
    # successor index of each record (row order): the record whose start row is the resume row
    succ = np.empty(z, np.int64)
    succ[idx[:-1]] = idx[1:]
    succ[idx[-1]] = idx[0]                     # last record -> root (time 0 / row p)
    rlen = ln[o]
    # (record j, offset o) sources, in row-order record indices
    src_rec = np.full(z, -1, np.int64)
    src_off = np.zeros(z, np.int64)
    cp = ~lit
    s = SRC[st[cp]]
    jj = np.searchsorted(st, s, side="right") - 1
    src_rec[idx[np.flatnonzero(cp)]] = idx[jj]
    src_off[idx[np.flatnonzero(cp)]] = s - st[jj]
    r0 = int(idx[0])
    anchors = (r0 + (np.arange(K, dtype=np.int64) * z) // K) % z
    flag = np.zeros(z, bool)
    flag[anchors] = True
    seg = np.full(z, -1, np.int64)
    rel = np.zeros(z, np.int64)
    follower = np.full(K, -1, np.int64)
    seg_bytes = np.zeros(K, np.int64)
    seg_recs = np.zeros(K, np.int64)
    aid = {int(a): k for k, a in enumerate(anchors.tolist())}
    succ_l, rlen_l, flag_l = succ.tolist(), rlen.tolist(), flag.tolist()
    seg_l, rel_l = seg.tolist(), rel.tolist()
    # interleaved lanes: each loop round advances every active lane by one hop
    nxt_seg = 0
    lane = []  # [segment id, current record, reltime]
    for _ in range(min(lanes, K)):
        a = int(anchors[nxt_seg])
        lane.append([nxt_seg, a, 0])
        nxt_seg += 1
    rounds = 0
    steps = 0
    revisit = False
    while lane:
        rounds += 1
        keep = []
        for L_ in lane:
            sg, rcd, rt = L_
            if seg_l[rcd] != -1:           # visited field: revisit -> reject
                revisit = True
                continue
            seg_l[rcd] = sg
            rel_l[rcd] = rt
            rt += rlen_l[rcd]
            seg_bytes[sg] += rlen_l[rcd]
            seg_recs[sg] += 1
            steps += 1
            nx = succ_l[rcd]
            if flag_l[nx]:
                follower[sg] = aid[nx]
                if nxt_seg < K:
                    keep.append([nxt_seg, int(anchors[nxt_seg]), 0])
                    nxt_seg += 1
            else:
                keep.append([sg, nx, rt])
            if steps > z:
                revisit = True
                break
        lane = keep
        if revisit:
            break
    # stitch: follow followers K steps from the root (segment 0 = anchor r0)
    order = [0]
    ok_cycle = True
    for _ in range(K - 1):
        f = int(follower[order[-1]])
        if f < 0 or f == 0:
            ok_cycle = False
            break
        order.append(f)
    if ok_cycle and (len(set(order)) != K or follower[order[-1]] != 0):
        ok_cycle = False
    accept = (not revisit) and ok_cycle and steps == z and int(seg_bytes.sum()) == n
    eff = (z / min(lanes, K)) / rounds
    rebuilt_ok = None
    if accept:
        base = np.zeros(K, np.int64)
        base[order] = np.concatenate(([0], np.cumsum(seg_bytes[order])[:-1]))
        seg_a, rel_a = np.array(seg_l), np.array(rel_l)
        t_abs = base[seg_a] + rel_a                       # absolute time of each record (row order)
        assert np.array_equal(t_abs[idx], st)
        # sequential consumer in text order: (record j, offset o) -> base[seg_j] + rel_j + o
        out = bytearray(n)
        Tb = T.tobytes()
        for i in range(z):
            ri = int(idx[i])
            t = int(st[i])
            l_ = int(ln[i])
            if src_rec[ri] < 0:
                out[t] = Tb[t]                            # literal: byte read from L/F at its row
                continue
            j = int(src_rec[ri])
            s_ = int(base[seg_a[j]] + rel_a[j] + src_off[ri])
            assert 0 <= s_ < t                            # memory-safety check the consumer needs
            d = t - s_
            if d >= l_:
                out[t:t + l_] = out[s_:s_ + l_]
            else:                                         # overlapping copy (period d)
                for k in range(l_):
                    out[t + k] = out[s_ + k]
        rebuilt_ok = bytes(out) == Tb
    return dict(accept=bool(accept), revisit=bool(revisit), cycle=bool(ok_cycle), steps=int(steps),
                rounds=int(rounds), lane_eff=float(eff), rebuilt_equals_T=rebuilt_ok,
                seg_rec_max_over_mean=float(seg_recs.max() / seg_recs.mean()))


def run(bid):
    t0 = time.time()
    b = B.load(bid)
    n, p = b.n, b.p
    isa = b.isa()
    psi = b.psi()
    sa64 = b.sa.astype(np.int64)
    r = len(b.runs()[0])
    LPF, SRC, _ = ct.lpf(b.sa, b.lcp)
    st, ln = ct.greedy(LPF)
    z = len(st)
    lit = LPF[st] == 0
    x = isa[st]
    e = isa[st + ln - 1]
    xs = isa[(st + ln) % n]
    res = dict(block=bid, split="fit" if bid in B.split()[0] else "held", n=int(n), r=int(r), z=int(z),
               literals=int(lit.sum()), census_text_z=CT_Z.get(bid))
    res["lemma_s"] = bool((psi[e] == xs).all() and (xs[:-1] == x[1:]).all() and xs[-1] == p and x[0] == p)
    dr = np.abs(x[1:].astype(np.int64) - x[:-1])
    res["succ_row_le4096"] = float(np.mean(dr <= 4096))
    o = np.argsort(x, kind="stable")
    res["asc_runs_over_z"] = float((1 + np.count_nonzero(st[o][1:] < st[o][:-1])) / z)
    for K in (96, 256):
        for lanes in (8, 12):
            res[f"dstitch_K{K}_L{lanes}"] = dstitch_sim(n, b.T, st, ln, x, SRC, lit, K, lanes)
    # copies with source in own segment, K = 96 index anchors (anchor times = start times of anchor records)
    lvl = ct.sparse_table(b.lcp.astype(np.int32))
    idx = np.empty(z, np.int64)
    idx[o] = np.arange(z)
    r0 = int(idx[0])
    K = 96
    kk = (r0 + (np.arange(K, dtype=np.int64) * z) // K) % z
    a = np.sort(st[o[kk]])
    assert a[0] == 0
    ends = np.append(a[1:], n)
    cp = np.flatnonzero(~lit)
    sg_t = np.searchsorted(a, st[cp], side="right")
    sg_s = np.searchsorted(a, SRC[st[cp]], side="right")
    res["K96_copies_ctsrc_same_seg"] = float(np.mean(sg_t == sg_s))
    any_same = 0
    any_same_bytes = 0
    zseg = 0
    for lo, hi in zip(a.tolist(), ends.tolist()):
        if hi - lo == 1:
            zseg += 1
            continue
        LPFs = seg_local_lpf(b.T, sa64, isa, lvl, lo, hi)
        s_, _ = ct.greedy(LPFs)
        zseg += len(s_)
        # global phrases starting in this segment whose whole length fits a source inside the segment
        m = (st >= lo) & (st < hi) & ~lit
        tt = st[m] - lo
        ll = np.minimum(ln[m], hi - st[m])
        ok = LPFs[tt] >= ll
        any_same += int(ok.sum())
        any_same_bytes += int(ln[m][ok].sum())
    res["K96_copies_anysrc_same_seg"] = any_same / len(cp)
    res["K96_copied_bytes_anysrc_same_seg"] = any_same_bytes / int(ln[cp].sum())
    res["K96_zseg"] = int(zseg)
    res["K96_zseg_over_z"] = zseg / z
    res["seconds"] = round(time.time() - t0, 1)
    return res


if __name__ == "__main__":
    for bid in map(int, sys.argv[1:]):
        res = run(bid)
        print(json.dumps(res), flush=True)
        print(f"block {bid} {res['seconds']} s", file=sys.stderr, flush=True)
