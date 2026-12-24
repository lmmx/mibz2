#!/usr/bin/env python3
"""Independent recount of the cut-orbit tower on captured blocks (checker's own code; ANALYSIS ONLY).

Setup from runs + p only (my own runs, LF bases C[c] + occ, components, nesting, chains with a cycle guard,
roots from the sorted strip images). The walk is an explicit DFS in the candidate's A4 form: every strip S gets a
uniform record (tot, clen, N): a floor [os, oe) in S has child [os + tot(S), oe + tot(S)) inside LF(N), N = chain end
(N = S if S is not nested), depth += clen; the child is located by a 16-ary search over the cut list of LF(N).
Counted per executed operation: root events, search events (+ 16-ary levels), chain jumps, overlaps, bands by
class, floors (incl. chain-interior floors), multi-overlap pieces, stack pushes, max depth, word-stack bytes,
per-root subtree events (lane drain), working set. Oracles sa/T used ONLY to verify words and the decode.
"""
import json
import math
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

LIMIT = 16


def setup(L, p):
    n = len(L)
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head).astype(np.int64)
    ln = np.diff(np.append(st, n)).astype(np.int64)
    by = L[st].astype(np.int64)
    cnt = np.bincount(L, minlength=256).astype(np.int64)
    C = np.concatenate(([0], np.cumsum(cnt)))[:256]
    # occ of byte before each run: stable order by byte, exclusive cumsum within byte
    o = np.lexsort((np.arange(len(st)), by))
    cs_ = np.cumsum(ln[o]) - ln[o]
    grp_start = np.searchsorted(by[o], by[o], side="left")
    occ = np.empty(len(st), np.int64)
    occ[o] = cs_ - (np.cumsum(ln[o]) - ln[o])[grp_start]
    lfb = C[by] + occ  # LF base of each run
    # fragments (split thick run at p)
    fr = []
    k = int(np.searchsorted(st, p, side="right") - 1)
    for j in range(len(st)):
        s, w, c, base = int(st[j]), int(ln[j]), int(by[j]), int(lfb[j])
        if w <= LIMIT:
            fr.append((s, w, True, c, base))
        elif j == k:
            if p > s:
                fr.append((s, p - s, False, c, base))
            fr.append((p, 1, True, c, base + p - s))
            if p + 1 < s + w:
                fr.append((p + 1, s + w - p - 1, False, c, base + p + 1 - s))
        else:
            fr.append((s, w, False, c, base))
    # components
    cst, cen, cR, cby, clf, cD = [], [], [], [], [], []
    D = 0
    for s, w, keep, c, base in fr:
        if keep and cR and cR[-1]:
            cen[-1] = s + w
        else:
            cst.append(s); cen.append(s + w); cR.append(keep); cby.append(c); clf.append(base); cD.append(D)
        if keep:
            D += w
    m = D
    cst = np.array(cst, np.int64); cen = np.array(cen, np.int64); cR = np.array(cR, bool)
    cby = np.array(cby, np.int64); clf = np.array(clf, np.int64); cD = np.array(cD, np.int64)
    return n, m, C, cnt, cst, cen, cR, cby, clf, cD


def analyse(i, check=True):
    t0 = time.time()
    b = B.load(i)
    L, p = b.L, b.p
    n, m, C, cnt, cst, cen, cR, cby, clf, cD = setup(L, p)
    nc = len(cst)
    sidx = np.flatnonzero(~cR)
    sw = cen[sidx] - cst[sidx]
    f0 = clf[sidx]
    first = np.searchsorted(cst, f0, side="right") - 1
    last = np.searchsorted(cst, f0 + sw - 1, side="right") - 1
    span = last - first + 1
    nested = (span == 1) & (~cR[first])
    span_c = np.zeros(nc, np.int64); span_c[sidx] = span
    first_c = np.full(nc, -1, np.int64); first_c[sidx] = first
    nest_c = np.zeros(nc, bool); nest_c[sidx] = nested
    # uniform chain records: N, clen, tot, chain bytes (guarded memo)
    N = np.arange(nc); clen = np.ones(nc, np.int64); tot = clf - cst
    done = ~nest_c.copy()
    nested_cycle = False
    for s0 in np.flatnonzero(nest_c):
        if done[s0]:
            continue
        path, cur, seen = [], int(s0), set()
        while not done[cur]:
            if cur in seen:
                nested_cycle = True
                break
            seen.add(cur); path.append(cur); cur = int(first_c[cur])
        if nested_cycle:
            break
        for s in reversed(path):  # s nested into par = first_c[s]
            par = int(first_c[s])
            N[s] = N[par]; clen[s] = 1 + clen[par]
            tot[s] = (clf[s] - cst[s]) + tot[par]
            done[s] = True
    assert not nested_cycle
    chain_bytes = int((clen[nest_c] - 0).sum())  # bytes stored per nested strip (clen incl. its own byte)
    # roots: complement of strip images in F order, split at bucket starts
    order = np.argsort(f0, kind="stable")
    ia, ib = f0[order], f0[order] + sw[order]
    cuts = np.unique(np.concatenate(([0, n], C[cnt > 0], ia, ib)))
    inimg = np.zeros(n + 1, np.int64)
    np.add.at(inimg, ia, 1); np.add.at(inimg, ib, -1)
    inimg = np.cumsum(inimg)[:n] > 0
    a_, b_ = cuts[:-1], cuts[1:]
    keep = (b_ > a_) & ~inimg[np.minimum(a_, n - 1)]
    ra, rb = a_[keep], b_[keep]
    rw = rb - ra
    rI = np.concatenate(([0], np.cumsum(rw)))[:-1]
    assert rw.sum() == m
    Fbyte = np.repeat(np.arange(256), cnt)
    rby = Fbyte[ra]
    rfirst = np.searchsorted(cst, ra, side="right") - 1
    rlast = np.searchsorted(cst, rb - 1, side="right") - 1
    root_overlaps = int((rlast - rfirst + 1).sum())
    overlay = int(span.sum()) + root_overlaps
    cut_entries = int(span[~nested].sum())
    # ---- DFS walk (A4 uniform records) ----
    cstl, cenl, cRl = cst.tolist(), cen.tolist(), cR.tolist()
    cbyl, cDl, totl, clenl, Nl = cby.tolist(), cD.tolist(), tot.tolist(), clen.tolist(), N.tolist()
    firstl, spanl, nestl = first_c.tolist(), span_c.tolist(), nest_c.tolist()
    lfl = clf.tolist()
    ev = dict(root=0, search=0, jump=0, lvl16=0, lvl2=0, overlaps=0, floors_walk=0, floors_all=0, bands=0,
              lit=0, short=0, long=0, multi=0, pushes=0, span_gt16=0, word_bytes=0, long_bytes=0)
    bands = []
    sub_events = np.zeros(len(ra), np.int64)
    max_depth = 0
    max_stack = 0
    for r in range(len(ra)):
        e0 = ev["root"] + ev["search"] + ev["jump"]
        ev["root"] += 1
        # stack items: ("P", f, w, I, word, Nstrip) or ("B", band)
        stack = [("P", int(ra[r]), int(rw[r]), int(rI[r]), (int(rby[r]),), -1)]
        while stack:
            if len(stack) > max_stack:
                max_stack = len(stack)
            it = stack.pop()
            if it[0] == "B":
                bands.append(it[1])
                continue
            _t, f, w, I, word, Ns = it
            if Ns < 0:
                k = int(rfirst[r])
            else:
                ev["search"] += 1
                sp = spanl[Ns]
                if sp == 1:
                    ev["search_span1"] = ev.get("search_span1", 0) + 1
                if sp > 1:
                    ev["lvl16"] += math.ceil(math.log2(sp) / 4)
                    ev["lvl2"] += math.ceil(math.log2(sp))
                if sp > 16:
                    ev["span_gt16"] += 1
                # locate inside LF(N)'s cut list (the components [first, first+span))
                lo = firstl[Ns]
                hi = lo + sp - 1
                while lo < hi:
                    mid = (lo + hi + 1) // 2
                    if cstl[mid] <= f:
                        lo = mid
                    else:
                        hi = mid - 1
                k = lo
            items = []
            while k < nc and cstl[k] < f + w:
                os_, oe = max(f, cstl[k]), min(f + w, cenl[k])
                ev["overlaps"] += 1
                if cRl[k]:
                    d = len(word) - 1
                    items.append(("B", (cDl[k] + os_ - cstl[k], I + os_ - f, oe - os_, word)))
                    ev["bands"] += 1
                    ev["word_bytes"] += len(word)
                    if d == 0:
                        ev["lit"] += 1
                    elif d <= 15:
                        ev["short"] += 1
                    else:
                        ev["long"] += 1
                        ev["long_bytes"] += len(word)
                else:
                    ev["floors_walk"] += 1
                    ev["floors_all"] += clenl[k]
                    if nestl[k]:
                        ev["jump"] += 1
                    # chain bytes: S, then the nested chain up to N (bytes pushed as one string)
                    chain = []
                    s = k
                    for _ in range(clenl[k]):
                        chain.append(cbyl[s])
                        if nestl[s]:
                            s = firstl[s]
                    nw = tuple(reversed(chain)) + word
                    if len(nw) - 1 > max_depth:
                        max_depth = len(nw) - 1
                    items.append(("P", os_ + totl[k], oe - os_, I + os_ - f, nw, Nl[k]))
                k += 1
            if len(items) > 1:
                ev["multi"] += 1
                ev["pushes"] += len(items) - 1
            for x in reversed(items):
                stack.append(x)
        sub_events[r] = ev["root"] + ev["search"] + ev["jump"] - e0
    E = ev["root"] + ev["search"] + ev["jump"]
    res = dict(id=i, n=n, m=m, comps=nc, strips=len(sidx), rblocks=int(cR.sum()), roots=len(ra),
               nested_strips=int(nested.sum()), overlay=overlay, root_overlaps=root_overlaps,
               cut_entries=cut_entries, chain_bytes=chain_bytes, chain_len_max=int(clen.max()),
               E=E, pieces=len(ra) + ev["floors_all"], max_depth=max_depth, max_stack=max_stack, **ev)
    # ---- lane drain: 8 lanes, contiguous equal-count root ranges; and best contiguous split (lower bound) ----
    tot_ev = int(sub_events.sum())
    res["max_root_share"] = round(float(sub_events.max() / tot_ev), 4)
    for lanes in (8, 12):
        bounds = np.linspace(0, len(ra), lanes + 1).astype(int)
        loads = np.array([sub_events[bounds[j]:bounds[j + 1]].sum() for j in range(lanes)])
        res[f"lane{lanes}_max_over_mean"] = round(float(loads.max() / loads.mean()), 3)
        # interleaved rounds: k active lanes per round, round time = max(3.91, k * 1.33) ns
        srt = np.sort(loads)
        t_sched, prev = 0.0, 0
        for j, ld in enumerate(srt):
            k_act = lanes - j
            t_sched += (ld - prev) * max(3.91, k_act * 1.33)
            prev = ld
        res[f"lane{lanes}_sched_ns"] = round(t_sched, 1)
        res[f"lane{lanes}_ideal_ns"] = round(tot_ev * 1.33, 1)
    # cumulative-balanced split (needs subtree sizes, an oracle): lower bound on any contiguous split
    cs = np.cumsum(sub_events)
    tgt = cs[-1] / 8 * np.arange(1, 8)
    cutsb = np.concatenate(([0], np.searchsorted(cs, tgt) + 1, [len(ra)]))
    loadsb = np.array([sub_events[cutsb[j]:cutsb[j + 1]].sum() for j in range(8)])
    res["lane8_balanced_max_over_mean"] = round(float(loadsb.max() / loadsb.mean()), 3)
    # ---- working set (bytes) of random-access walk tables ----
    res["ws_comp16"] = 16 * nc
    res["ws_cut4"] = 4 * cut_entries
    res["ws_chain"] = chain_bytes
    res["ws_wordstack8"] = 8 * (max_depth + 1)
    res["ws_stack8"] = 8 * 24 * max_stack
    res["out_stream_bytes"] = 16 * ev["bands"] + 16 * ev["short"] + ev["long_bytes"]
    res["ws_total"] = res["ws_comp16"] + res["ws_cut4"] + res["ws_chain"] + res["ws_wordstack8"] + res["ws_stack8"] + 8192
    # ---- oracle checks (sa/T ONLY here) ----
    if check:
        Is = np.array([x[1] for x in bands], np.int64)
        Ws = np.array([x[2] for x in bands], np.int64)
        res["emitted_in_I_order"] = bool(Is[0] == 0 and (Is[1:] == Is[:-1] + Ws[:-1]).all())
        res["emitted_bands"] = len(bands)
        sa = b.sa.astype(np.int64)
        T = b.T
        hd = np.r_[True, L[1:] != L[:-1]]
        rl = np.diff(np.append(np.flatnonzero(hd), n))
        Rmask = np.repeat(rl <= LIMIT, rl)
        Rmask[p] = True
        Rrows = np.flatnonzero(Rmask)
        assert len(Rrows) == m
        okw = True
        for D, I, w, word in bands:
            t = int(sa[Rrows[D]])
            if bytes(T[np.arange(t, t + len(word)) % n]) != bytes(word):
                okw = False
                break
            if w > 1:
                t2 = int(sa[Rrows[D + w - 1]])
                if bytes(T[np.arange(t2, t2 + len(word)) % n]) != bytes(word):
                    okw = False
                    break
        res["words_ok"] = okw
        # full decode: links from bands + thin queues, tour from the mark, compare with T
        Lr = L[Rrows]
        Q = np.lexsort((np.arange(m), Lr))  # I -> D
        succ = np.empty(m, np.int64)
        wid = np.empty(m, np.int64)
        words = [x[3] for x in bands]
        for q, (D, I, w, word) in enumerate(bands):
            succ[D:D + w] = Q[I:I + w]
            wid[D:D + w] = q
        mark = int(np.searchsorted(Rrows, p))
        out = bytearray()
        a = mark
        for _ in range(m):
            out += bytes(words[wid[a]])
            a = int(succ[a])
        res["decode_eq_T"] = bool(a == mark and len(out) == n and bytes(out) == T.tobytes())
    res["secs"] = round(time.time() - t0, 1)
    return res


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1:]]
    for i in ids:
        print(json.dumps(analyse(i)), flush=True)
