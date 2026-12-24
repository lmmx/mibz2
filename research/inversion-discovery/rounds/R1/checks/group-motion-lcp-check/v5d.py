"""Independent check of V5-D (rounds/R1/group-motion-lcp.md): own A1-parse selection + executable D-space mechanism.

  python3 v5d.py OUT.jsonl L0 ID [ID ...]

1. A1 parse (ORACLE: sa, lcp, isa, T are used here only; this is the candidate's FREE allowance A1), written
   independently of greedy4.py: own LPF (stack PSV/NSV), own greedy LZ77, own LCP-group bounds, same selection
   rule, and the rigid prefix sp of a pair computed EXPLICITLY (isa differences), not by the brk formula.
   Reproduces greedy4's counts (kept_nl, V, rigid_visits, chase_sv, spell_sv, long_sv, bytes, ps_multi,
   splits, leaders, leader_bytes, leader_visits, leader_f0_sum) for comparison.
2. Mechanism in D-space, decoder-legal except for A1: links/bands/words from openmirror.build(L, p) (no oracle).
   Pre-pass per group: pieces of located members move by head-link + tail-link reads; certification = band-start
   bitmap test on (d_h, d_t] + link difference; failed pieces are split by bisection on member links; members are
   located at their A1 level f_i at d_{i-1} + (x_i - x_{i-1}); the leader's words fill the dictionary; at the
   phrase end every member's y_last link is read. Then link[y_first] := COPY(e) and the main chase runs from the
   mark. Checks: tracked D-ranks == oracle D-ranks at every step; output == T.
   Counts: pre-pass link reads by kind, tail reads (= D-space piece-steps), splits by cause (band boundary inside a
   row-rigid pair = SPURIOUS, link difference, row break), bisection probes, main-pass reads, entries.
"""
from __future__ import annotations

import heapq
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/checks/group-motion-lcp-check")
import blocks as B  # noqa: E402
import openmirror as OM  # noqa: E402


# ---------------------------------------------------------------- oracle-side helpers (A1 parse only)
def sparse_min(a):
    lv = [np.asarray(a)]
    h = 1
    while 2 * h <= len(a):
        p = lv[-1]
        lv.append(np.minimum(p[:-h], p[h:]))
        h *= 2
    return lv


def range_min(lv, lo, hi):  # inclusive, scalar
    ln = hi - lo + 1
    j = ln.bit_length() - 1
    t = lv[j]
    return min(int(t[lo]), int(t[hi - (1 << j) + 1]))


def lpf_linear(sa, lcp):
    """LPF[t] = max_{j<t} lcp of suffixes t, j (linear, overlap allowed): nearest rank with smaller time on each
    side, range-min of rotation lcp, capped at n - t."""
    n = len(sa)
    sal = sa.tolist()
    psv = [-1] * n
    nsv = [-1] * n
    stack = []
    for k in range(n):
        v = sal[k]
        while stack and sal[stack[-1]] > v:
            nsv[stack.pop()] = k
        psv[k] = stack[-1] if stack else -1
        stack.append(k)
    lv = sparse_min(lcp.astype(np.int64))
    LPF = np.zeros(n, np.int64)
    for k in range(n):
        best = 0
        if psv[k] >= 0:
            best = range_min(lv, psv[k] + 1, k)
        if nsv[k] >= 0:
            best = max(best, range_min(lv, k + 1, nsv[k]))
        LPF[sal[k]] = min(best, n - sal[k])
    return LPF


def lpf_linear_fast(sa, lcp):
    """same as lpf_linear, vectorised range-min (stack PSV/NSV kept in Python)."""
    n = len(sa)
    sal = sa.tolist()
    psv = np.full(n, -1, np.int64)
    nsv = np.full(n, -1, np.int64)
    stack = []
    ps = [-1] * n
    ns = [-1] * n
    for k in range(n):
        v = sal[k]
        while stack and sal[stack[-1]] > v:
            ns[stack.pop()] = k
        ps[k] = stack[-1] if stack else -1
        stack.append(k)
    psv[:] = ps
    nsv[:] = ns
    lv = sparse_min(lcp.astype(np.int64))

    def rmin(lo, hi):
        ln = hi - lo + 1
        j = np.floor(np.log2(np.maximum(ln, 1))).astype(np.int64)
        j = np.where((1 << (j + 1)) <= ln, j + 1, j)
        j = np.where((1 << j) > ln, j - 1, j)
        out = np.empty(len(lo), np.int64)
        for jj in np.unique(j):
            s = np.flatnonzero(j == jj)
            out[s] = np.minimum(lv[jj][lo[s]], lv[jj][hi[s] - (1 << jj) + 1])
        return out

    k = np.arange(n)
    best = np.zeros(n, np.int64)
    s = np.flatnonzero(psv >= 0)
    best[s] = rmin(psv[s] + 1, k[s])
    s = np.flatnonzero(nsv >= 0)
    best[s] = np.maximum(best[s], rmin(k[s] + 1, nsv[s]))
    LPF = np.zeros(n, np.int64)
    LPF[sa.astype(np.int64)] = np.minimum(best, n - sa.astype(np.int64))
    return LPF


def greedy_parse(LPF):
    n = len(LPF)
    Ll = LPF.tolist()
    st, ln, cp = [], [], []
    t = 0
    while t < n:
        st.append(t)
        w = max(1, Ll[t])
        ln.append(w)
        cp.append(Ll[t] > 0)
        t += w
    return np.array(st, np.int64), np.array(ln, np.int64), np.array(cp, bool)


def a1_parse(b, R, L0, explicit_check=True):
    """returns list of used groups with kept members, plus the candidate-model counts."""
    n = b.n
    sa = b.sa.astype(np.int64)
    lcp = b.lcp.astype(np.int64)
    isa = b.isa()
    ret_time = R[isa].astype(np.int64)
    Rc = np.concatenate(([0], np.cumsum(ret_time)))
    rt = np.flatnonzero(ret_time)
    M = len(rt)
    wl = np.diff(np.append(rt, rt[0] + n))
    longv = wl > 16
    LSc = np.zeros(n + 1, np.int64)
    LSc[1:] = np.cumsum(np.bincount(rt[longv], minlength=n)[:n])
    LPF = lpf_linear_fast(b.sa, b.lcp)
    st, ln, cp = greedy_parse(LPF)
    sel = np.flatnonzero(cp & (ln >= L0))
    lcpl = lcp.tolist()
    groups = {}
    for q in sel.tolist():
        t, l = int(st[q]), int(ln[q])
        x = int(isa[t])
        a = x
        while lcpl[a] >= l:  # lcp[0] = 0 < l stops it
            a -= 1
        bb = x + 1
        while bb < n and lcpl[bb] >= l:
            bb += 1
        groups.setdefault((a, l), bb)
    keys = sorted(groups, key=lambda kl: kl[0] * (n + 1) + kl[1])
    gv = []
    for (a, l) in keys:
        bb = groups[(a, l)]
        tm = sa[a:bb]
        gv.append(int((Rc[np.minimum(tm + l, n)] - Rc[tm]).sum()))
    order = np.argsort(-np.array(gv), kind="stable")
    covered = np.zeros(n + 1, bool)
    INF = 1 << 60
    used = []
    cnt = dict(kept_nl=0, V=0, rigid_visits=0, chase_sv=0, spell_sv=0, long_sv=0, nonleader_bytes=0, ps_multi=0,
               splits=0, leaders=0, leader_bytes=0, leader_visits=0, leader_f0_sum=0, cand_groups=len(keys))
    for g in order.tolist():
        a, l = keys[g]
        bb = groups[(a, l)]
        if bb - a < 2:
            continue
        rows = list(range(a, bb))
        rows.sort(key=lambda y: int(sa[y]))
        chosen = []
        for y in rows:
            s = int(sa[y])
            e = s + l
            if e > n or covered[s:e].any():
                continue
            covered[s:e] = True
            chosen.append(y)
        if len(chosen) == 1:
            s = int(sa[chosen[0]])
            covered[s:s + l] = False
            continue
        if not chosen:
            continue
        chosen.sort()
        S = [int(sa[y]) for y in chosen]
        k0 = int(Rc[S[0]])
        f_prev = (int(rt[k0]) - S[0]) if k0 < M else INF
        if f_prev >= l:
            continue
        mem = [dict(x=chosen[0], s=S[0], f=f_prev, sp=None)]
        f0 = f_prev
        sp_prev = None
        for i2 in range(1, len(S)):
            si, sprev = S[i2], S[i2 - 1]
            off = chosen[i2] - chosen[i2 - 1]
            # explicit rigid prefix: first level j in [0, l) with isa[si+j] - isa[sprev+j] != off
            dif = isa[si:si + l] - isa[sprev:sprev + l]
            bad = np.flatnonzero(dif != off)
            spi = int(bad[0]) if len(bad) else l
            T0 = si + max(f_prev, 1)
            k = int(Rc[T0]) if T0 <= n else M
            lvl = (int(rt[k]) - si) if k < M else INF
            if lvl >= spi:
                break
            fi = lvl
            e = si + l
            Vp = int(Rc[e] - Rc[si + fi])
            Rp = int(Rc[si + spi] - Rc[si + fi])
            kl = int(Rc[e]) - 1
            ll_last = 1 if longv[kl] else 0
            lo = fi if i2 == 1 else max(fi, sp_prev)
            cnt["kept_nl"] += 1
            cnt["V"] += Vp
            cnt["rigid_visits"] += Rp
            cnt["chase_sv"] += Rp - 1
            cnt["spell_sv"] += Vp - 1
            cnt["long_sv"] += int(LSc[e] - LSc[si + fi]) - ll_last
            cnt["nonleader_bytes"] += l - fi
            if spi > lo:
                cnt["ps_multi"] += int(Rc[si + spi] - Rc[si + lo])
            if spi < l:
                cnt["splits"] += 1
            mem.append(dict(x=chosen[i2], s=si, f=fi, sp=spi, off=off))
            f_prev = fi
            sp_prev = spi
        if len(mem) >= 2:
            cnt["leaders"] += 1
            cnt["leader_bytes"] += l
            cnt["leader_visits"] += int(Rc[S[0] + l] - Rc[S[0]])
            cnt["leader_f0_sum"] += f0
            used.append(dict(l=l, a=a, mem=mem))
    return used, cnt, dict(Rc=Rc, rt=rt, longv=longv, isa=isa)


# ---------------------------------------------------------------- D-space mechanism (decoder side + A1)
def run_mechanism(b, o, used, isa, check=True):
    """D-space pre-pass + COPY main pass. Per pop of a piece at level lam:
       locate pending members (tail extension, A1 level f_i), read head link; multi-member: read tail link,
       band test on (d_h, d_t] (bitmap) -> on failure split by the bitmap and re-pop the sub-pieces at the same
       level; band-free -> one word length for all members: if lam + |W| >= l every member's y_last is here
       (read the remaining members' links), else link-difference test -> move, or split by bisection on member
       links and move each sub-piece (same band, same next level)."""
    n, m = b.n, o["m"]
    D = o["D"]
    lc = o["link_code"].tolist()
    lnx = o["link_next"].tolist()
    wlen = o["wlen"].tolist()
    words = o["word_of_code"]
    bs = o["band_start"]
    bscum = np.concatenate(([0], np.cumsum(bs[:m]))).tolist()  # bscum[d] = #band starts < d
    Rrow = o["R"]

    def band_free(dh, dt):  # no band start in (dh, dt]
        return bscum[dt + 1] - bscum[dh + 1] == 0

    C = dict(pre_reads=0, head_reads=0, tail_reads=0, split_reads=0, ylast_reads=0, steps_single=0,
             piece_steps=0, split_band=0, split_diff=0, pair_splits=0, pair_splits_spurious=0,
             pair_splits_real=0, spurious_lost_visits=0, d_rigid_beyond_row=0, track_mismatch=0, entries=0,
             dict_bytes=0, located=0, leader_reads=0, nl_head_steps=0, piece_ends=0, piece_ends_multi=0,
             groups=0, max_entries=0, a1_items=0)
    copy_at = {}
    dicts = []
    for g in used:
        l = g["l"]
        mem = g["mem"]
        K = len(mem)
        S = [mm["s"] for mm in mem]
        X = [mm["x"] for mm in mem]
        F = [mm["f"] for mm in mem]
        SP = [None] + [mm["sp"] for mm in mem[1:]]
        d0 = int(D[isa[S[0] + F[0]]])  # A1: leader start D-rank
        dic = bytearray()
        leader_lvl = [-1]
        gi = len(dicts)
        pieces = {}
        heap = []
        pid = [0]

        def push(level, mm_, dd, known=None):
            pieces[pid[0]] = dict(level=level, mem=mm_, d=dd, known=known or {})
            heapq.heappush(heap, (level, pid[0]))
            pid[0] += 1

        push(F[0], [0], {0: d0})
        nxt_loc = 1
        yfirst = {0: d0}
        last = {}
        while heap:
            lam, q = heapq.heappop(heap)
            pc = pieces.pop(q)
            mems, dd, known = pc["mem"], pc["d"], pc["known"]
            while nxt_loc < K and F[nxt_loc] == lam and mems[-1] == nxt_loc - 1:
                j = nxt_loc
                dd[j] = dd[j - 1] + (X[j] - X[j - 1])
                mems.append(j)
                yfirst[j] = dd[j]
                C["located"] += 1
                nxt_loc += 1
            if check:
                for j in mems:
                    if dd[j] != int(D[isa[S[j] + lam]]):
                        C["track_mismatch"] += 1

            def rd(j, kind):
                if j not in known:
                    known[j] = (lc[dd[j]], lnx[dd[j]])
                    C["pre_reads"] += 1
                    C[kind] += 1
                return known[j]

            jh, jt = mems[0], mems[-1]
            dh, dt = dd[jh], dd[jt]
            first_pop = not pc.get("repop")
            ch, nh = rd(jh, "head_reads" if first_pop else "split_reads")
            if jh == 0 and leader_lvl[0] != lam:
                dic += words[ch]
                leader_lvl[0] = lam
                C["leader_reads"] += 1
            elif jh != 0 and first_pop:
                C["nl_head_steps"] += 1  # a non-leader head: its word length must be looked up to advance the level
            if len(mems) == 1:
                lam2 = lam + wlen[ch]
                if lam2 >= l:
                    last[jh] = (ch, nh, l - lam)
                    C["piece_ends"] += 1
                else:
                    C["steps_single"] += 1
                    push(lam2, [jh], {jh: nh})
                continue
            if first_pop:
                C["piece_steps"] += 1
            ct, nt = rd(jt, "tail_reads" if first_pop else "split_reads")
            if not band_free(dh, dt):
                C["split_band"] += 1
                # split members by band starts (bitmap only), re-pop sub-pieces at the same level
                subs = [[mems[0]]]
                for ja, jb in zip(mems[:-1], mems[1:]):
                    if band_free(dd[ja], dd[jb]):
                        subs[-1].append(jb)
                    else:
                        subs.append([jb])
                        self_pair(C, SP, S, Rrow, isa, ja, jb, lam, lam + wlen[ch])
                for sm in subs:
                    pieces[pid[0]] = dict(level=lam, mem=sm, d={j: dd[j] for j in sm},
                                          known={j: known[j] for j in sm if j in known}, repop=True)
                    heapq.heappush(heap, (lam, pid[0]))
                    pid[0] += 1
                continue
            lam2 = lam + wlen[ch]
            if lam2 >= l:
                for j in mems:
                    last[j] = rd(j, "ylast_reads") + (l - lam,)
                C["piece_ends"] += 1
                C["piece_ends_multi"] += 1
                continue
            if nt - nh == dt - dh:
                push(lam2, list(mems), {j: nh + (dd[j] - dh) for j in mems})
                continue
            C["split_diff"] += 1
            subs = []

            def solve(i0, i1):
                ja, jb = mems[i0], mems[i1]
                if i0 == i1 or rd(jb, "split_reads")[1] - rd(ja, "split_reads")[1] == dd[jb] - dd[ja]:
                    subs.append([i0, i1])
                    return
                if i1 == i0 + 1:
                    subs.append([i0, i0]); subs.append([i1, i1])
                    return
                mid = (i0 + i1) // 2
                solve(i0, mid)
                solve(mid + 1, i1)

            solve(0, len(mems) - 1)
            subs.sort()
            merged = [subs[0]]
            for (u0, u1) in subs[1:]:
                ja, jb = mems[merged[-1][0]], mems[u1]
                if rd(jb, "split_reads")[1] - rd(ja, "split_reads")[1] == dd[jb] - dd[ja]:
                    merged[-1][1] = u1
                else:
                    merged.append([u0, u1])
            for (u0, u1) in merged:
                sm = mems[u0:u1 + 1]
                nh2 = rd(sm[0], "split_reads")[1]
                push(lam2, sm, {j: nh2 + (dd[j] - dd[sm[0]]) for j in sm})
            for (u0, u1), (v0, v1) in zip(merged[:-1], merged[1:]):
                self_pair(C, SP, S, Rrow, isa, mems[u1], mems[v0], lam, lam2)
        for j in range(K):
            code_l, next_l, offl = last[j]
            e = (gi, F[j] - F[0], l - F[j], code_l, next_l, offl)
            assert yfirst[j] not in copy_at
            copy_at[yfirst[j]] = e
            C["entries"] += 1
        C["dict_bytes"] += len(dic)
        C["groups"] += 1
        C["a1_items"] += 3 + 2 * (K - 1)
        dicts.append(bytes(dic))
    C["max_entries"] = C["entries"]
    out = bytearray()
    d = o["root"]
    main_reads = 0
    copies = 0
    while True:
        main_reads += 1
        e = copy_at.get(d)
        if e is not None:
            gi, off, ln_, code_l, next_l, offl = e
            out += dicts[gi][off:off + ln_]
            out += words[code_l][offl:]
            copies += 1
            d = next_l
        else:
            out += words[lc[d]]
            d = lnx[d]
        if d == o["root"] or len(out) > n:
            break
    C["main_reads"] = main_reads
    C["copies"] = copies
    C["out_ok"] = bytes(out) == b.T.tobytes()
    C["out_len"] = len(out)
    return C


def self_pair(C, SP, S, Rrow, isa, ja, jb, lam, lam2):
    """classify a pair split between consecutive members ja < jb (jb = ja + 1) found at level lam."""
    C["pair_splits"] += 1
    sp_pair = SP[jb]
    if lam2 < sp_pair:  # still row-rigid at the next level: the split is caused by a band boundary only
        C["pair_splits_spurious"] += 1
        C["spurious_lost_visits"] += int(np.count_nonzero(Rrow[isa[S[jb] + lam + 1:S[jb] + sp_pair]]))
    else:
        C["pair_splits_real"] += 1


def main():
    dst, L0 = sys.argv[1], int(sys.argv[2])
    with open(dst, "a") as f:
        for i in map(int, sys.argv[3:]):
            t0 = time.time()
            b = B.load(i)
            o = OM.build(b.L, b.p, 16)
            R = o["R"]
            used, cnt, aux = a1_parse(b, R, L0)
            t1 = time.time()
            C = run_mechanism(b, o, used, aux["isa"])
            rec = dict(id=i, n=b.n, m=o["m"], L0=L0, bands=len(o["bands"]), parse=cnt, mech=C,
                       secs=round(time.time() - t0, 1), parse_secs=round(t1 - t0, 1))
            f.write(json.dumps(rec) + "\n")
            f.flush()
            print(json.dumps(rec), flush=True)


if __name__ == "__main__":
    main()
