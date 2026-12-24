"""R2 lex-phrase-starts: census of the lex parse's rank-space structure on captured blocks (ANALYSIS ONLY:
sa, lcp, T, isa are oracles; every count is a property of the block, not a charged mechanism).

usage: python3 census.py ID [ID ...]   -> one JSON line per block on stdout

Per block:
 * lex parse (census-text definition) from position 0; v; checks vs the L4 synchronisation law
   (every PLCP = 0 position is a phrase start) and the L5 p-free attractor (S(p) = transient + A);
 * L3 irreducible decomposition on ALL heads, verified with an independent sparse-table RMQ:
   lcp[k] = d(k) - 1 + [k1 not first of its byte] * (1 + min lcp(pc(k1), k1]);
 * L6 sources: Phi(s) = Phi(h) + (s - h), isa[Phi(h)] = isa[h] - 1 a run tail;
 * positional content: head starts, distinct tail samples a copy schedule must carry, sources that
   start a phrase / lie in a stretch that holds a phrase start, stretch offsets (LF steps to a head);
 * R1 B2 gap-filling bound (rounds/R1/visit-lower-bound/analysis3.py formula) for R containing
   S (phrase-start rows), S' (source rows x-1), S u S', and the head set H (nxt = first return to H).
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

PAIRS = {"floor_seal": (0.9326 + 0.2151, 5.9209),                # R1 analysis3.py PAIRS (i9-floors.json)
         "floor_seal_arena": (0.9326 + 0.2151, 5.9209 + 7.7853),
         "price_direct": (42.644 / 26.567581 + 13.312 / 26.567581, 11.5415 + 8.65 + 11.5421)}


def gapbound(rows, p):
    s = np.unique(np.append(rows, p))
    g = np.diff(s) - 1
    out = dict(S=int(len(s)), kS=1 + int((g > 0).sum()), gap_rows=int(g.sum()))
    for name, (cv, cp) in PAIRS.items():
        out[name] = (cv * len(s) + cp + np.minimum(cv * g, cp).sum()) / 1e6   # ms
    return out


def sparse_min(a):
    lv = [a.astype(np.int32)]
    k = 1
    while 2 * k <= len(a):
        prev = lv[-1]
        lv.append(np.minimum(prev[:-k], prev[k:]))
        k *= 2
    return lv


def rmq(lv, lo, hi):
    """min a[lo..hi] inclusive, vectorised"""
    ln = hi - lo + 1
    j = np.floor(np.log2(ln)).astype(np.int64)
    out = np.empty(len(lo), np.int64)
    for jj in np.unique(j):
        m = j == jj
        t = lv[jj]
        out[m] = np.minimum(t[lo[m]], t[hi[m] - (1 << jj) + 1])
    return out


def lex_parse(PL, n):
    st = []
    i = 0
    PLl = PL.tolist()
    while i < n:
        st.append(i)
        l = PLl[i]
        if l > n - i:
            l = n - i
        i += l if l > 1 else 1
    return np.array(st, np.int64)


def main(ids):
    for bid in ids:
        t0 = time.time()
        b = B.load(bid)
        n, p = b.n, b.p
        L = b.L
        sa = b.sa.astype(np.int64)
        lcp = b.lcp.astype(np.int64)
        isa = b.isa()
        PL = lcp[isa]
        st, ln, by = b.runs()
        r = len(st)
        head = np.zeros(n, bool)
        head[st] = True
        rec = dict(id=bid, n=n, r=r)

        # ---- lex parse and synchronisation (L4) ----
        S = lex_parse(PL, n)
        v = len(S)
        Srow = isa[S]
        lens = np.diff(np.append(S, n))
        rec["v"] = v
        Z = np.flatnonzero(lcp == 0)                    # F-bucket starts (row 0 included)
        Zpos = np.sort(sa[Z])
        inS = np.zeros(n + 1, bool)
        inS[S] = True
        rec["lcp0_rows"] = int(len(Z))
        rec["L4_lcp0_all_starts"] = bool(inS[Zpos].all())
        i1 = int(Zpos[0])
        rec["transient_bytes"] = i1
        rec["transient_phrases"] = int((S < i1).sum())
        # ---- L5: cyclic chain from the last lcp-0 position across n back to i1 ----
        A0 = []
        j = int(Zpos[-1])
        PLl = PL.tolist()
        while j < n + i1:
            if j >= n:
                A0.append(j - n)
            l = PLl[j % n]
            j += l if l > 1 else 1
        A0 = np.array(A0, np.int64)
        lin_tail = S[S >= int(Zpos[-1])]
        # cyclic chain from z_last agrees with the linear parse on [z_last, n) (cap affects only the end)
        cyc = []
        j = int(Zpos[-1])
        while j < n:
            cyc.append(j)
            l = PLl[j]
            j += l if l > 1 else 1
        rec["L5_tail_agrees"] = bool(np.array_equal(np.array(cyc), lin_tail))
        trans_rows = set(isa[S[S < i1]].tolist())
        A0_rows = set(isa[A0].tolist())
        rec["L5_symdiff_rows"] = len(trans_rows ^ A0_rows)
        rec["A_part_in_transient"] = len(A0)

        # ---- stretches (Phi phrases): head positions in text order ----
        hpos = np.sort(sa[st])                          # positions whose row is a head
        dlen = np.diff(np.append(hpos, hpos[0] + n))    # stretch lengths d (cyclic)
        hrow_of_pos = isa[hpos]
        idx = np.searchsorted(hpos, S, side="right") - 1
        off = np.where(idx >= 0, S - hpos[np.maximum(idx, 0)], S + n - hpos[-1])
        idx = np.where(idx >= 0, idx, len(hpos) - 1)
        rec["starts_head"] = int(head[Srow].sum())
        rec["starts_offset_sum"] = int(off.sum())
        rec["starts_offset_gt0"] = int((off > 0).sum())
        rec["distinct_start_stretches"] = int(len(np.unique(idx)))
        dS = dlen[idx]
        rec["start_stretch_d1"] = int((dS == 1).sum())
        # attractor heads: lcp at the stretch heads of phrase starts (psi-power exponents of rho)
        kS = hrow_of_pos[idx]
        rec["sum_lcp_stretch_heads"] = int(lcp[kS].sum())
        rec["max_phrase_len"] = int(lens.max())
        rec["max_lcp"] = int(lcp.max())

        # ---- L3 decomposition on all heads (independent RMQ) ----
        lv = sparse_min(lcp)
        k1_pos = np.append(hpos[1:], hpos[0])            # next head position (cyclic)
        k1 = isa[k1_pos]
        kk = hrow_of_pos
        # previous same-byte run tail for each run (rank order)
        run_of_row = np.repeat(np.arange(r), ln)
        o = np.lexsort((st, by))
        prev_tail = np.full(r, -1, np.int64)
        same = by[o][1:] == by[o][:-1]
        prev_tail[o[1:][same]] = (st[o[:-1]] + ln[o[:-1]] - 1)[same]
        rk = run_of_row[k1]
        pc = prev_tail[rk]
        dk = dlen
        pred = dk - 1
        has = pc >= 0
        lam = np.zeros(len(kk), np.int64)
        lam[has] = rmq(lv, pc[has] + 1, k1[has])
        pred = np.where(has, dk + lam, dk - 1)
        pred = np.minimum(pred, n)
        rec["L3_heads"] = int(len(kk))
        rec["L3_ok"] = bool(np.array_equal(pred, lcp[kk]))
        rec["L3_with_lam"] = int(has.sum())
        rec["L3_rmq_range_rows"] = int((k1[has] - pc[has]).sum())
        # (pc, k1) holds whole runs: pc + 1 is a head
        rec["L3_whole_runs"] = bool(head[pc[has] + 1].all())
        rec["L3_runs_inside_ranges"] = int((run_of_row[k1[has]] - run_of_row[pc[has]] - 1).sum())
        del lv
        # interior claim: is lam(j) attained at a HEAD row of (pc(j), j]? (run-level RMQ over irreducible lcps)
        hl = np.where(head, lcp, np.int64(1 << 30))
        lvh = sparse_min(hl)
        lamh = rmq(lvh, pc[has] + 1, k1[has])
        rec["lam_eq_head_min"] = int((lamh == lam[has]).sum())
        del lvh

        # ---- L6 sources and positional content ----
        cp = (Srow > 0) & (PL[S] > 0)
        y = Srow[cp] - 1                                  # source rows (rank predecessors)
        phi = sa[y]
        hh = hpos[idx[cp]]
        phih = sa[isa[hh] - 1]
        rec["L6_ok"] = bool(np.array_equal((phih + off[cp]) % n, phi))
        rec["copies"] = int(cp.sum())
        hs = head[Srow[cp]]
        rec["copy_head_starts"] = int(hs.sum())
        rec["head_start_source_is_tail"] = bool((L[Srow[cp][hs] - 1] != L[Srow[cp][hs]]).all())
        rec["distinct_tail_samples"] = int(len(np.unique(y[hs])))
        rec["source_rows_distinct"] = int(len(np.unique(y)))
        rec["source_is_start"] = int(inS[phi].sum())
        yidx = np.searchsorted(hpos, phi, side="right") - 1
        yoff = np.where(yidx >= 0, phi - hpos[np.maximum(yidx, 0)], phi + n - hpos[-1])
        yidx = np.where(yidx >= 0, yidx, len(hpos) - 1)
        has_start = np.zeros(len(hpos), bool)
        has_start[idx] = True
        rec["source_stretch_has_start"] = int(has_start[yidx].sum())
        rec["source_is_head"] = int(head[y].sum())
        rec["source_offset_sum"] = int(yoff.sum())
        # text distance from the source to the previous phrase start (positions known from the chain)
        prv = np.searchsorted(S, phi, side="right") - 1
        rec["source_dist_prev_start_sum"] = int((phi - S[prv]).sum())

        # ---- R1 B2 gap-filling bounds ----
        Sp = np.unique(y)
        rec["B2_S"] = gapbound(Srow, p)
        rec["B2_Ssrc"] = gapbound(Sp, p)
        rec["B2_SuSsrc"] = gapbound(np.union1d(Srow, Sp), p)
        rec["B2_H"] = gapbound(st, p)
        tails = st + ln - 1
        rec["B2_HuSsrc"] = gapbound(np.union1d(st, Sp), p)
        rec["B2_HuTails"] = gapbound(np.union1d(st, tails), p)
        rec["B2_HuTailsuS"] = gapbound(np.union1d(np.union1d(st, tails), Srow), p)
        rec["secs"] = round(time.time() - t0, 1)
        print(json.dumps(rec), flush=True)


if __name__ == "__main__":
    main([int(x) for x in sys.argv[1:]])
