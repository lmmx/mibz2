"""phrase-end-ranks: counts for the R1 inventor (build-free; ANALYSIS ORACLES sa, lcp, isa, T).

usage: python3 pe_counts.py ID [ID ...] > out.jsonl     (one JSON line per block)

Measures, per block:
 A. LZ77 (exact, ct.lpf + ct.greedy; nearest-in-rank maximal earlier source) and the row classes of its cuts.
 B. Crossing law along every copy (t, l, s): target strand x_{t+d}, source strand x_{s+d}, d = 0..l.
    gap g_d = x_{t+d} - x_{s+d}. Checks (exact, every offset of every copy):
      G1 |g_d| >= |g_{d-1}| (monotone gap) for 1 <= d <= l
      G2 |g_d| >  |g_{d-1}|  <=>  x_{t+d}, x_{s+d} lie in different maximal L runs   ("crossing at d")
      X  source below (g_0 > 0): head[x_{t+d}] => crossing at d; source above: tail[x_{t+d}] => crossing at d
      J  first crossing from |g| = 1: target row is the head of the next same-byte run after the source row's
         run, and the source row is a run tail (twin-break jump)
    Counts: crossings, crossing offsets whose source position is an LZ77 cut (a row a pure copy decoder holds),
    twin-prefix bytes, H_in / T_in.
 C. Zero-crossing (arithmetic-resume) parse, two-sided, earliness required (left-to-right decoding):
    from b, copy from the rank predecessor up to the next head-cut, or from the successor up to the next
    tail-cut, whichever is longer (capped by the true lcp); literal step otherwise.
 D. Class-restricted copy parses: copies must END at a time whose row is in class C; elsewhere bytes are
    stepped (the decoder holds the row of a stepped position). Greedy: from a held position b copy to the
    farthest allowed end in (b, b + LPF[b]]; else step one byte.
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402


def next_true_after(mask_t):
    """nx[b] = smallest t > b with mask_t[t] (n if none); array over b = 0..n-1"""
    n = len(mask_t)
    idx = np.where(mask_t, np.arange(n), n)
    # suffix min over t >= b, then shift by one for t > b
    suf = np.minimum.accumulate(idx[::-1])[::-1]
    nx = np.empty(n, np.int64)
    nx[:-1] = suf[1:]
    nx[-1] = n
    return nx


def restricted_parse(LPF, allowed_t, n):
    """greedy class-restricted parse. allowed_t[t]: a copy may end at t (row of time t in class).
    returns copies, copied bytes, stepped bytes, copies>=64 and their bytes, list of copy lengths summary"""
    al = np.append(allowed_t, True)  # position n (block end) always allowed
    pos = np.arange(n + 1)
    prevA = np.maximum.accumulate(np.where(al, pos, -1))
    reach = np.minimum(np.arange(n) + LPF, n)
    E = prevA[reach]
    can = E > np.arange(n)  # a copy from b exists ending at an allowed position
    # nextCopy[b] = smallest b' >= b with can[b']
    idx = np.where(can, np.arange(n), n)
    nxc = np.minimum.accumulate(idx[::-1])[::-1]
    El = E.tolist()
    nxl = nxc.tolist()
    b = 0
    copies = 0
    cbytes = 0
    steps = 0
    long_c = 0
    long_b = 0
    while b < n:
        c = nxl[b]
        if c > b:
            steps += c - b
            b = c
            if b >= n:
                break
        e = El[b]
        ln = e - b
        copies += 1
        cbytes += ln
        if ln >= 64:
            long_c += 1
            long_b += ln
        b = e
    return dict(copies=copies, copied=cbytes, stepped=steps, long64=long_c, long64_bytes=long_b)


def sc_parse(n, isa, sa, Zp, Zs, pred_ok, succ_ok, require_start):
    """self-consistent arithmetic-resume parse. The decoder holds the rows of the positions it lands on
    (cuts and stepped bytes) and nothing else. A copy at b from the rank predecessor (successor) with source
    s = sa[x_b -/+ 1] may end at e only if the source position s + (e - b) is held (twin arithmetic or the
    twin-break jump then gives x_e from that held row); with require_start the source start s must be held
    too (the decoder finds s through a row->time table of held rows). Longest admissible copy, else step."""
    held = np.zeros(n + 1, bool)
    prevHeld = np.full(n + 1, -1, np.int64)
    Zpl, Zsl = Zp.tolist(), Zs.tolist()
    xl = isa.tolist()
    sal = sa.tolist()
    pok, sok = pred_ok.tolist(), succ_ok.tolist()
    b = 0
    last = -1
    copies = steps = cb = l64 = b64 = 0
    while b < n:
        held[b] = True
        if last >= 0:
            prevHeld[last:b] = last
        prevHeld[b] = b
        last = b
        best = 0
        for ok, Z, row in ((pok[b], Zpl[b], xl[b] - 1), (sok[b], Zsl[b], xl[b] + 1)):
            if not ok or Z < 1:
                continue
            s = sal[row]
            if require_start and not held[s]:
                continue
            q = min(s + Z, b)
            h = int(prevHeld[q])
            if h > s and h - s > best:
                best = h - s
        if best >= 1:
            copies += 1
            cb += best
            if best >= 64:
                l64 += 1
                b64 += best
            b += best
        else:
            steps += 1
            b += 1
    return dict(copies=copies, steps=steps, copied=cb, long64=l64, long64_bytes=b64)


def analyse(bid):
    t0 = time.time()
    b = B.load(bid)
    n = b.n
    sa = b.sa.astype(np.int64)
    isa = b.isa()
    lcp = b.lcp.astype(np.int64)
    st, ln, ch = b.runs()
    r = len(st)
    head = np.zeros(n, bool)
    head[st] = True
    tail = np.zeros(n, bool)
    tail[st + ln - 1] = True
    runid = np.repeat(np.arange(r), ln)
    width = np.repeat(ln, ln)
    thin = width <= 16
    retained = thin.copy()
    retained[b.p] = True
    w1 = width == 1
    lf = b.lf()
    pstart = np.zeros(n, bool)
    pstart[lf[st]] = True  # rows y with psi(y) a run head (psi-piece starts = LF(run heads))
    Cc = b.C()
    present = np.bincount(b.L, minlength=256) > 0
    fb = np.zeros(n, bool)
    fb[Cc[present]] = True
    thinb = (head | tail) & thin
    classes = dict(head=head, tail=tail, runbound=head | tail, thin_bound=thinb, retained=retained,
                   width1=w1, psi_piece_start=pstart, fbucket_start=fb)
    # next same-byte run (for the jump law J)
    o = np.lexsort((st, ch))  # runs sorted by (byte, start)
    nxt_same = np.full(r, -1, np.int64)
    same = ch[o][1:] == ch[o][:-1]
    nxt_same[o[:-1][same]] = o[1:][same]

    # ---------------- A. LZ77
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp)
    pst, pln = ct.greedy(LPF)
    z = len(pst)
    iscopy = LPF[pst] > 0
    cuts = pst[1:]  # cut b separates b-1 and b
    cutrow = isa[cuts]
    res = dict(id=bid, n=int(n), r=int(r), m=int(retained.sum()), z=int(z), literals=int((~iscopy).sum()))
    cm = np.zeros(n, bool)
    cm[cutrow] = True
    cm[b.p] = True
    res["cutset_rows"] = int(cm.sum())
    res["cutset_components"] = int(np.count_nonzero(cm & ~np.concatenate(([False], cm[:-1]))))
    res["cut_class_pct"] = {k: round(100 * float(v[cutrow].mean()), 3) for k, v in classes.items()}
    res["base_class_pct"] = {k: round(100 * float(v.mean()), 3) for k, v in classes.items()}

    # ---------------- B. crossing law along copies
    ct_ = pst[iscopy]
    cl = pln[iscopy]
    cs = SRC[ct_]
    nc = len(ct_)
    L1 = cl + 1  # offsets 0..l
    tot = int(L1.sum())
    ph = np.repeat(np.arange(nc), L1)
    off = np.arange(tot) - np.repeat(np.cumsum(L1) - L1, L1)
    tpos = (ct_[ph] + off) % n
    spos = (cs[ph] + off) % n
    gt = isa[tpos]
    gs = isa[spos]
    g = gt - gs
    ag = np.abs(g)
    first = off == 0
    prev_ag = np.empty_like(ag)
    prev_ag[1:] = ag[:-1]
    prev_ag[first] = 0
    dmask = ~first  # offsets d >= 1
    G1 = bool(np.all(ag[dmask] >= prev_ag[dmask]))
    cross = np.zeros(tot, bool)
    cross[dmask] = ag[dmask] > prev_ag[dmask]
    diffrun = runid[gt] != runid[gs]
    G2 = bool(np.all(cross[dmask] == diffrun[dmask]))
    below = np.repeat(g[first] > 0, L1)  # source row below target row at d = 0
    hx = head[gt] & dmask
    tx = tail[gt] & dmask
    X_ok = bool(np.all(cross[hx & below]) and np.all(cross[tx & ~below]))
    # first crossing per phrase
    cidx = np.flatnonzero(cross)
    cph = ph[cidx]
    firstc = np.full(nc, -1, np.int64)
    # first occurrence of each phrase in cidx (cidx sorted by position, phrases contiguous)
    u, fi = np.unique(cph, return_index=True)
    firstc[u] = cidx[fi]
    has = firstc >= 0
    # J law on phrases with |g_0| = 1 and a crossing: target row head of next same-byte run after source run
    g0 = g[first]
    jm = has & (np.abs(g0) == 1)
    fc = firstc[jm]
    jsrc = gs[fc]
    jtgt = gt[fc]
    jb = g0[jm] > 0  # source below
    rs = runid[jsrc]
    J_below = bool(np.all(tail[jsrc[jb]] & (st[np.maximum(nxt_same[rs[jb]], 0)] == jtgt[jb]) & (nxt_same[rs[jb]] >= 0)))
    # source above: target is a run tail and source is the head of the next same-byte run after the target's run
    rt = runid[jtgt[~jb]]
    J_above = bool(np.all(tail[jtgt[~jb]] & (nxt_same[rt] >= 0) & (st[np.maximum(nxt_same[rt], 0)] == jsrc[~jb])))
    # twin prefix bytes: offsets before first crossing (bytes T[t..t+d*)), or l if no crossing at d <= l
    dstar = np.where(has, off[np.maximum(firstc, 0)], cl + 1)
    twin_bytes = int(np.minimum(dstar, cl).sum())
    ncross = np.bincount(cph, minlength=nc)
    Hin = np.bincount(ph[hx], minlength=nc)
    Tin = np.bincount(ph[tx], minlength=nc)
    lower = np.where(g0 > 0, Hin, Tin)
    # crossing source positions that are LZ77 cuts (rows a pure copy decoder holds)
    iscut = np.zeros(n + 1, bool)
    iscut[pst] = True
    iscut[n] = True
    src_known = iscut[spos[cidx]]
    long = cl >= 64
    # closure: the cut set a pure copy decoder must hold for arithmetic resume of the LZ77 copies = LZ77 cuts
    # plus every crossing's source position (one iteration; cascading adds more)
    csrc = spos[cidx]
    U = np.zeros(n + 1, bool)
    U[pst] = True
    U[csrc] = True
    res["closure1_positions"] = int(U[:n].sum())
    res["cross_src_retained"] = int(retained[gs[cidx]].sum())
    res["cross_src_distinct"] = int(len(np.unique(csrc)))
    # walk a pure copy decoder needs to obtain unheld source rows: from the last held row (LZ77 cut) at or
    # before each needed source position, psi-step forward. W_cross: rows needed only at crossing offsets
    # (free crossing detection); W_full: the whole source path of every copy (detection by the decoder).
    posn = np.arange(n + 1)
    pc = np.maximum.accumulate(np.where(iscut, posn, -1))  # last cut position <= q
    def union_len(lo, hi):  # |union of [lo, hi]| on [0, n)
        dif = np.zeros(n + 2, np.int64)
        np.add.at(dif, lo, 1)
        np.add.at(dif, hi + 1, -1)
        return int(np.count_nonzero(np.cumsum(dif)[:n] > 0))
    q = csrc
    res["walk_cross_union"] = union_len(pc[q], q)
    send = np.minimum(cs + cl, n - 1)
    res["walk_full_union"] = union_len(pc[cs], send)
    # Links-frame walks: retained visits (times t with x_t retained) inside the walked sets; pi_R hops land
    # only on retained times, so |U & R| lower-bounds the hops of a Links (pi_R) walk over U.
    rt = retained[isa[np.arange(n)]]
    def union_mask(lo, hi):
        dif = np.zeros(n + 2, np.int64)
        np.add.at(dif, lo, 1)
        np.add.at(dif, hi + 1, -1)
        return np.cumsum(dif)[:n] > 0
    Uf = union_mask(pc[q], q)
    res["walk_cross_union_R"] = int((Uf & rt).sum())
    res["walk_full_union_R"] = int((union_mask(pc[cs], send) & rt).sum())
    # pure source-interval union |U [s, s + l]|: rows a decoder-side crossing detector must know (no approach walk)
    res["src_interval_union"] = union_len(cs, send)
    # two-sided minimum cover (psi forward from the cut a, LF backward from the next cut b): per cut gap
    # [a, b) holding crossing source points, cost = (b - a + 1) - max spacing of a-1 < q_1 <= ... <= q_k < b
    cutpos = np.flatnonzero(iscut)
    qs = np.unique(q)
    gi = np.searchsorted(cutpos, qs, side="right") - 1  # gap index: cutpos[gi] <= q < cutpos[gi+1]
    a = cutpos[gi]
    bnext = cutpos[np.minimum(gi + 1, len(cutpos) - 1)]
    first = np.r_[True, gi[1:] != gi[:-1]]
    last = np.r_[gi[1:] != gi[:-1], True]
    prev = np.where(first, a - 1, np.r_[0, qs[:-1]])
    sp_before = qs - prev  # spacing before each point
    sp_after_last = bnext - qs  # spacing after the last point of its gap
    # per gap: max over spacings before each point and after the last point
    gid = np.cumsum(first) - 1
    ng = int(gid[-1]) + 1 if len(gid) else 0
    mx = np.zeros(ng, np.int64)
    np.maximum.at(mx, gid, sp_before)
    np.maximum.at(mx, gid[last], sp_after_last[last])
    ga = a[first]
    gb = bnext[first]
    res["walk_cross_2sided"] = int(((gb - ga + 1) - mx).sum())
    # its retained visits: rebuild the cover intervals (forward [a, q_i*], backward [q_{i*+1}, b - 1])
    best_before = np.full(ng, -1, np.int64)  # index of point whose preceding spacing is the max (split before it)
    is_mx_before = sp_before == mx[gid]
    idx = np.flatnonzero(is_mx_before)
    best_before[gid[idx][::-1]] = idx[::-1]  # first such point per gap
    split_after_last = (sp_after_last == mx[gid]) & last
    lo_f, hi_f, lo_b, hi_b = [], [], [], []
    starts = np.flatnonzero(first)
    ends = np.flatnonzero(last)
    for g in range(ng):
        s0, e0 = starts[g], ends[g]
        if best_before[g] >= 0:
            k = best_before[g]  # backward covers [qs[k], b-1], forward covers [a, qs[k-1]] if k > s0
            if k > s0:
                lo_f.append(ga[g]); hi_f.append(qs[k - 1])
            lo_b.append(qs[k]); hi_b.append(gb[g] - 1)
        else:  # split after the last point: forward only
            lo_f.append(ga[g]); hi_f.append(qs[e0])
    lo = np.array(lo_f + lo_b, np.int64)
    hi = np.array(hi_f + hi_b, np.int64)
    m2 = union_mask(lo, np.minimum(hi, n - 1)) if len(lo) else np.zeros(n, bool)
    res["walk_cross_2sided_check"] = int(m2.sum())
    res["walk_cross_2sided_R"] = int((m2 & rt).sum())
    res["copies"] = int(nc)
    res["copy_bytes"] = int(cl.sum())
    res["law"] = dict(G1_monotone=G1, G2_cross_iff_diff_run=G2, X_head_tail_force_cross=X_ok, J_below=J_below,
                      J_above=J_above, J_phrases=int(jm.sum()))
    res["cross"] = dict(total=int(ncross.sum()), lower_HT=int(lower.sum()), Hin=int(Hin.sum()), Tin=int(Tin.sum()),
                        phrases_with_cross=int(has.sum()), src_pos_is_cut=int(src_known.sum()),
                        twin_prefix_bytes=twin_bytes,
                        long64_phrases=int(long.sum()), long64_bytes=int(cl[long].sum()),
                        long64_cross=int(ncross[long].sum()), long64_lower=int(lower[long].sum()),
                        long64_twin_bytes=int(np.minimum(dstar, cl)[long].sum()),
                        cross_hist=np.histogram(ncross, bins=[0, 1, 2, 3, 5, 9, 17, 33, 65, 129, 10**9])[0].tolist(),
                        end_cross=int(cross[np.cumsum(L1) - 1].sum()))
    # per-byte crossing density for long phrases: crossings / copied bytes
    del ph, off, tpos, spos, gt, gs, g, ag, prev_ag, cross, diffrun, below, hx, tx

    # ---------------- C. zero-crossing (arithmetic resume) two-sided parse
    headt = head[isa]  # time t: row is a run head
    tailt = tail[isa]
    NH = next_true_after(headt)
    NT = next_true_after(tailt)
    x = isa
    pl_pred = lcp[x]  # lcp with predecessor row
    succ_row = np.minimum(x + 1, n - 1)
    pl_succ = np.where(x + 1 < n, lcp[succ_row], 0)
    tt = np.arange(n)
    pred_ok = (x >= 1) & (sa[np.maximum(x - 1, 0)] < tt)
    succ_ok = (x + 1 < n) & (sa[succ_row] < tt)
    Zp = np.where(pred_ok, np.minimum(np.minimum(NH - tt, pl_pred), n - tt), 0)
    Zs = np.where(succ_ok, np.minimum(np.minimum(NT - tt, pl_succ), n - tt), 0)
    out = {}
    for name, Z in (("two_sided", np.maximum(Zp, Zs)), ("pred_only", Zp), ("succ_only", Zs)):
        Zl = Z.tolist()
        bb = 0
        k = 0
        lit = 0
        cb = 0
        while bb < n:
            zz = Zl[bb]
            if zz >= 1:
                k += 1
                cb += zz
                bb += zz
            else:
                lit += 1
                bb += 1
        out[name] = dict(copies=k, literal_steps=lit, copied=cb)
    res["zero_cross_parse"] = out
    res["zero_cross_selfconsistent"] = dict(
        end_held=sc_parse(n, isa, sa, Zp, Zs, pred_ok, succ_ok, False),
        start_and_end_held=sc_parse(n, isa, sa, Zp, Zs, pred_ok, succ_ok, True))
    # Phi-parse size for reference
    res["phi_phrases"] = int(headt.sum())

    # ---------------- D. class-restricted parses
    rp = {}
    for k, v in list(classes.items()) + [("all", np.ones(n, bool))]:
        rp[k] = restricted_parse(LPF, v[isa], n)
    res["restricted"] = rp
    res["sec"] = round(time.time() - t0, 1)
    return res


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(analyse(int(a))), flush=True)
