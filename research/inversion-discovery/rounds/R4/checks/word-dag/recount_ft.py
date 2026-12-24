#!/usr/bin/env python3
"""Independent recount + end-to-end check of word-dag's forward tower (FT) on captured blocks.  Checker's code.

Construction uses runs + p + n ONLY: run widths/bytes from L, LF base of a run = exclusive prefix of run widths
over runs stably sorted by byte (= C[c] + occ), no psi/lf/sa/T.  Oracles (sa, T, manifest CRC) are used only to
check: (1) every band word equals T at the band's first and last rows, (2) a full decode (bands + per-byte thin
queue order, tour from the mark) equals T, (3) RLE1 decode of the output has the stored block CRC (CRC-32/BZIP2).

Counted with the inventor's event definitions (word-dag.md s Mechanism W3; wdag.py), recomputed here:
  walk searches  = pieces at step >= 1 lying in a strip that is NOT fn (fn: strip rows inside one F-segment)
  jumps          = pieces at step >= 1 in an fn strip whose parent was an R-block (step 1) or a non-fn strip
  lane exits     = pieces at step >= 1 wholly inside one root        walk splits = pieces at step >= 1 with >= 2 overlaps
  lane starts    = step-0 strip overlaps + sum over splits of (strip children - 1)^+
Extra (not in the inventor's file): spans > 256, fn-chain cycle guard, subtree (lane-drain) loads, working set.
Usage: recount_ft.py ID [ID ...]   (<= 8 blocks per run)
"""
import csv
import json
import sys
import time
import zlib

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

COSTS = {}
with open("/home/user/mibz2/research/cost-map/results/block-costs.tsv") as f:
    for r_ in csv.DictReader(f, delimiter="\t"):
        COSTS[int(r_["block"])] = r_

REV8 = np.array([int(f"{i:08b}"[::-1], 2) for i in range(256)], np.uint8)


def crc_bzip2(data: bytes) -> int:
    """CRC-32/BZIP2 (MSB-first, poly 0x04C11DB7, init/xorout 0xFFFFFFFF) via reflected zlib on bit-reversed bytes"""
    rb = REV8[np.frombuffer(data, np.uint8)].tobytes()
    c = zlib.crc32(rb) & 0xFFFFFFFF
    return int(f"{c:032b}"[::-1], 2)


def rle1_decode(T: bytes) -> bytes:
    out = bytearray()
    i, n = 0, len(T)
    while i < n:
        k0 = T[i]
        j = i + 1
        while j < n and j - i < 4 and T[j] == k0:
            j += 1
        run = j - i
        if run == 4:
            if j >= n:
                raise ValueError("RLE1 overrun")
            out += bytes([k0]) * (4 + T[j])
            i = j + 1
        else:
            out += bytes([k0]) * run
            i = j
    return bytes(out)


def greedy_makespan(loads, K):
    """online assignment in D order to the lane that frees first; returns makespan"""
    if len(loads) == 0:
        return 0
    lanes = np.zeros(K, np.int64)
    for x in loads:
        j = int(np.argmin(lanes))
        lanes[j] += int(x)
    return int(lanes.max())


def occupancy_cost_ratio(loads, K, c_simd, c_sc):
    """greedy D-order schedule of subtree loads on K lockstep lanes; per iteration cost = min(K*c_simd, a*c_sc)
    (switch to scalar when few lanes are busy); returns cost / (total * c_simd)"""
    tot = int(np.sum(loads))
    if tot == 0:
        return 1.0
    lanes = np.zeros(K, np.int64)
    starts, ends = [], []
    for x in loads:
        j = int(np.argmin(lanes))
        starts.append(lanes[j])
        lanes[j] += int(x)
        ends.append(lanes[j])
    mk = int(lanes.max())
    diff = np.zeros(mk + 1, np.int64)
    np.add.at(diff, np.array(starts, np.int64), 1)
    np.add.at(diff, np.array(ends, np.int64), -1)
    occ = np.cumsum(diff)[:mk]
    cost = np.minimum(K * c_simd, occ * c_sc).sum()
    return round(float(cost / (tot * c_simd)), 4)


def analyse(bid, limit=16):
    t0 = time.time()
    b = B.load(bid)
    n, L, p = b.n, b.L, b.p
    # ---------------- runs + p only ----------------
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head).astype(np.int64)
    ln = np.diff(np.append(st, n)).astype(np.int64)
    by = L[st].astype(np.int64)
    r = len(st)
    o = np.argsort(by, kind="stable")
    lfb = np.empty(r, np.int64)
    lfb[o] = np.cumsum(ln[o]) - ln[o]  # LF of a run's first row = C[c] + occ
    R = np.repeat(ln <= limit, ln)
    R[p] = True
    m = int(R.sum())
    runid = np.repeat(np.arange(r, dtype=np.int64), ln)
    cb = np.zeros(n, bool)
    cb[0] = True
    cb[1:] = (R[1:] != R[:-1]) | ((~R[1:]) & (~R[:-1]) & (runid[1:] != runid[:-1]))
    cs = np.flatnonzero(cb).astype(np.int64)
    ce = np.append(cs[1:], n)
    cR = R[cs]
    ncomp = len(cs)
    Dcum = np.concatenate(([0], np.cumsum(R))).astype(np.int64)
    cD = Dcum[cs]
    sidx = np.flatnonzero(~cR)
    s_lf = lfb[runid[cs[sidx]]] + (cs[sidx] - st[runid[cs[sidx]]])
    s_w = ce[sidx] - cs[sidx]
    # F-segments: strip images + roots (J gaps split at bucket boundaries)
    cnt = np.bincount(by, weights=ln, minlength=256).astype(np.int64)
    C = np.concatenate(([0], np.cumsum(cnt)))
    cuts = np.unique(np.concatenate(([0, n], s_lf, s_lf + s_w, C[(C > 0) & (C < n)])))
    seg_a, seg_e = cuts[:-1], cuts[1:]
    io = np.argsort(s_lf, kind="stable")
    img_a, img_w, img_c = s_lf[io], s_w[io], sidx[io]
    k_img = np.searchsorted(img_a, seg_a, side="right") - 1
    kk = np.maximum(k_img, 0)
    is_img = (k_img >= 0) & (seg_a < img_a[kk] + img_w[kk])
    assert (seg_a[is_img] == img_a[k_img[is_img]]).all() and (seg_e[is_img] == (img_a + img_w)[k_img[is_img]]).all()
    seg_root = ~is_img
    seg_comp = np.where(is_img, img_c[kk], -1)
    rw = np.where(seg_root, seg_e - seg_a, 0)
    seg_I = np.cumsum(rw) - rw
    seg_byte = np.searchsorted(C, seg_a, side="right") - 1
    assert int(rw.sum()) == m and seg_a[0] == 0 and seg_e[-1] == n and (seg_a[1:] == seg_e[:-1]).all()
    seg_tgt = np.where(seg_root, seg_I, cs[np.maximum(seg_comp, 0)])
    n_seg = len(seg_a)
    n_roots = int(seg_root.sum())
    # fn flags, spans, chains (with a cycle guard)
    seg_of_cs = np.searchsorted(seg_a, cs, side="right") - 1
    seg_of_ce = np.searchsorted(seg_a, ce - 1, side="right") - 1
    span = seg_of_ce - seg_of_cs + 1
    fn = np.zeros(ncomp, bool)
    fn[sidx] = span[sidx] == 1
    fn_root = fn & seg_root[seg_of_cs]
    nxt = np.full(ncomp, -1, np.int64)
    fnS = np.flatnonzero(fn & ~fn_root)
    nxt[fnS] = seg_comp[seg_of_cs[fnS]]
    chain = np.zeros(ncomp, np.int64)
    cur = np.where(fn, np.arange(ncomp), -1)
    it, cyc = 0, 0
    while True:
        act = cur >= 0
        act[act] = fn[cur[act]]
        if not act.any():
            break
        chain[act] += 1
        cur = np.where(act, nxt[np.maximum(cur, 0)], -1)
        it += 1
        if it > ncomp + 1:
            cyc = int(act.sum())
            break
    # ---------------- forward tower, level by level ----------------
    rb = np.flatnonzero(cR)
    qa, qw, qD = cs[rb], ce[rb] - cs[rb], cD[rb]
    qanc = np.full(len(rb), -1, np.int64)
    qpfn = np.zeros(len(rb), bool)
    qcum = np.zeros(len(rb), np.int64)  # walk searches on the path so far (critical path)
    crit = 0
    steal_bytes = 0  # prefix bytes a work-stealing lane would copy for each pushed sibling
    lvl = 0
    S = dict(pieces=0, walk_searches=0, jumps=0, lane_exits=0, walk_splits=0, split_overlaps=0, allroot_splits=0,
             lane_starts=0, bands_literal=0, split_root_bands=0, span_gt16=0, span_gt256=0, span_max_search=0,
             floors=0, floor_width_sum=0, rblock_overlaps=0, step0_children=0, fnroot_exits=0)
    par_l, inb_l = [None], [None]
    bandrec = []
    anc_search = np.zeros(0, np.int64)
    anc_pieces = np.zeros(0, np.int64)
    n0 = 0
    while len(qa):
        k = len(qa)
        S["pieces"] += k
        first = np.searchsorted(seg_a, qa, side="right") - 1
        last = np.searchsorted(seg_a, qa + qw - 1, side="right") - 1
        cn = last - first + 1
        tot = int(cn.sum())
        rep = np.repeat(np.arange(k), cn)
        offs = np.arange(tot) - np.repeat(np.cumsum(cn) - cn, cn)
        sg = first[rep] + offs
        os_ = np.maximum(qa[rep], seg_a[sg])
        oe_ = np.minimum(qa[rep] + qw[rep], seg_e[sg])
        isr = seg_root[sg]
        nstrip = np.bincount(rep[~isr], minlength=k)
        if lvl == 0:
            S["rblock_overlaps"] += tot
            S["bands_literal"] += int(isr.sum())
            S["step0_children"] += int((~isr).sum())
            S["lane_starts"] += int((~isr).sum())
            ci = None
        else:
            S["floors"] += k
            S["floor_width_sum"] += int(qw.sum())
            ci = np.searchsorted(cs, qa, side="right") - 1
            assert (~cR[ci]).all() and (qa + qw <= ce[ci]).all()
            f_ = fn[ci]
            srch = ~f_
            S["walk_searches"] += int(srch.sum())
            S["jumps"] += int((f_ & ~qpfn).sum())
            sp = span[ci[srch]]
            S["span_gt16"] += int((sp > 16).sum())
            S["span_gt256"] += int((sp > 256).sum())
            if len(sp):
                S["span_max_search"] = max(S["span_max_search"], int(sp.max()))
            ex = (cn == 1) & seg_root[first]
            spl = cn > 1
            S["lane_exits"] += int(ex.sum())
            S["fnroot_exits"] += int((ex & f_).sum())
            S["walk_splits"] += int(spl.sum())
            S["split_overlaps"] += int(cn[spl].sum())
            S["allroot_splits"] += int((spl & (nstrip == 0)).sum())
            S["lane_starts"] += int(np.maximum(nstrip[spl] - 1, 0).sum())
            S["split_root_bands"] += int((np.bincount(rep[isr], minlength=k) * spl).sum())
            anc_search += np.bincount(qanc[srch], minlength=n0)
            anc_pieces += np.bincount(qanc, minlength=n0)
            qcum = qcum + srch
            crit = max(crit, int(qcum.max()))
            steal_bytes += int((np.maximum(nstrip[spl] - 1, 0) * (lvl + 1)).sum())
        bR = np.flatnonzero(isr)
        bandrec.append(np.stack([qD[rep[bR]] + (os_[bR] - qa[rep[bR]]), seg_tgt[sg[bR]] + (os_[bR] - seg_a[sg[bR]]),
                                 oe_[bR] - os_[bR], np.full(len(bR), lvl, np.int64), rep[bR],
                                 seg_byte[sg[bR]]], 1))
        cS = np.flatnonzero(~isr)
        if lvl == 0:
            n0 = len(cS)
            nanc = np.arange(n0, dtype=np.int64)
            anc_search = np.zeros(n0, np.int64)
            anc_pieces = np.zeros(n0, np.int64)
            npfn = np.zeros(n0, bool)
        else:
            nanc = qanc[rep[cS]]
            npfn = fn[ci][rep[cS]]
        par_l.append(rep[cS])
        inb_l.append(seg_byte[sg[cS]])
        nqa = seg_tgt[sg[cS]] + (os_[cS] - seg_a[sg[cS]])
        nqw = oe_[cS] - os_[cS]
        nqD = qD[rep[cS]] + (os_[cS] - qa[rep[cS]])
        qa, qw, qD, qanc, qpfn = nqa, nqw, nqD, nanc, npfn
        qcum = (qcum[rep[cS]] if lvl > 0 else np.zeros(len(cS), np.int64))
        lvl += 1
    max_level = lvl - 1
    band = np.concatenate(bandrec)
    o = np.argsort(band[:, 0], kind="stable")
    band = band[o]
    nb = len(band)
    Dst, Ist, Wd, Lv, Pi, Rb = band.T
    assert int(Wd.sum()) == m and (np.diff(Dst) == Wd[:-1]).all() and Dst[0] == 0
    # ---------------- words from parent pointers (no oracle) ----------------
    wl = Lv + 1
    off = np.cumsum(wl) - wl
    words = np.zeros(int(wl.sum()), np.uint8)
    words[off + Lv] = Rb
    # walk parent pointers from the deepest level down; a band joins when its own level is reached
    by_lv = np.argsort(-Lv, kind="stable")
    Lv_sorted = Lv[by_lv]
    curP = np.zeros(0, np.int64)
    pos = np.zeros(0, np.int64)
    j = 0
    for lv in range(max_level, 0, -1):
        j2 = j
        while j2 < nb and Lv_sorted[j2] == lv:
            j2 += 1
        if j2 > j:
            nw = by_lv[j:j2]
            curP = np.concatenate([curP, Pi[nw]])
            pos = np.concatenate([pos, off[nw] + lv - 1])
            j = j2
        words[pos] = inb_l[lv][curP]
        curP = par_l[lv][curP]
        pos = pos - 1
    # content suffix trie of band words (= R2/inventor 'content suffix nodes'), from my FT words, no oracle
    wb = [words[s:s + l].tobytes() for s, l in zip(off, wl)]
    dist = sorted(set(w[::-1] for w in wb))
    suf_nodes, prev = 0, b""
    for x in dist:
        lc, mx = 0, min(len(x), len(prev))
        while lc < mx and x[lc] == prev[lc]:
            lc += 1
        suf_nodes += len(x) - lc
        prev = x
    # ---------------- oracle checks ----------------
    sa = b.sa.astype(np.int64)
    T = b.T
    Rrows = np.flatnonzero(R)
    fr = Rrows[Dst]
    lr = Rrows[Dst + Wd - 1]
    bi = np.repeat(np.arange(nb), wl)
    oo = np.arange(len(words)) - np.repeat(off, wl)
    ok_first = bool((T[(sa[fr][bi] + oo) % n] == words).all())
    ok_last = bool((T[(sa[lr][bi] + oo) % n] == words).all())
    # full decode from the bands: succ via the per-byte thin queue order (Q_a), tour from the mark
    qorder = Rrows[np.argsort(L[Rrows], kind="stable")]
    dband = np.repeat(np.arange(nb), Wd)
    doff = np.arange(m) - np.repeat(Dst, Wd)
    succ = Dcum[qorder[Ist[dband] + doff]]
    d0 = int(Dcum[p])
    seq = np.empty(m, np.int64)
    d = d0
    closed = False
    for t in range(m):
        seq[t] = d
        d = int(succ[d])
        if d == d0:
            closed = t == m - 1
            break
    bseq = dband[seq]
    lens = wl[bseq]
    starts = off[bseq]
    total = int(lens.sum())
    idx = np.repeat(starts, lens) + (np.arange(total) - np.repeat(np.cumsum(lens) - lens, lens))
    out = words[idx]
    ok_decode = bool(closed and total == n and (out == T).all())
    crc_ok = None
    if ok_decode:
        crc_ok = bool(crc_bzip2(rle1_decode(out.tobytes())) == b.crc)
    # ---------------- per-class band counts vs Open ----------------
    c = COSTS[bid]
    res = dict(id=bid, n=n, m=m, r=r, p=p, p_in_thick=bool(ln[runid[p]] > limit), n_comp=ncomp,
               n_strips=int(len(sidx)), n_rblocks=int(cR.sum()), n_roots=n_roots, n_seg=n_seg,
               open_steps=int(c["steps"]), open_bands=int(c["bands"]), open_bands_long=int(c["bands_long"]),
               open_bands_short=int(c["bands_short"]), bands=nb, bands_long=int((wl > 16).sum()),
               bands_short=int(((wl >= 2) & (wl <= 16)).sum()), band_word_bytes=int(wl.sum()),
               long_bytes=int(wl[wl > 16].sum()), max_level=int(max_level),
               fn_strips=int(fn.sum()), fn_root_strips=int(fn_root.sum()), fn_cycle_strips=cyc,
               chain_sum=int(chain[fn].sum()), chain_max=int(chain.max()) if ncomp else 0,
               chain_le32=int((chain[fn] <= 32).sum()), span_max_strip=int(span[sidx].max()),
               cutlist_entries=int(span[sidx][~fn[sidx]].sum()), **S)
    res["content_suffix_nodes"] = suf_nodes
    res["band_floors"] = int((wl - 1).sum())
    res["distinct_words"] = len(dist)
    res["bands_eq_open"] = bool(nb == res["open_bands"] and res["bands_long"] == res["open_bands_long"]
                                and res["bands_short"] == res["open_bands_short"])
    res["ok_words_first_last"] = ok_first and ok_last
    res["ok_decode"] = ok_decode
    res["ok_crc"] = crc_ok
    res["floor_width_eq_thick"] = bool(S["floor_width_sum"] == n - m)
    res["lane_balance_ok"] = bool(S["lane_starts"] == S["lane_exits"] + S["allroot_splits"])
    res["nonliteral_bands_eq"] = bool(S["lane_exits"] + S["split_root_bands"] == nb - S["bands_literal"])
    # lane-drain model: load = walk searches per step-0 child subtree (D order), K lanes, greedy refill
    tot_s = int(anc_search.sum())
    res["subtree_max_search"] = int(anc_search.max()) if len(anc_search) else 0
    res["subtree_max_share"] = round(res["subtree_max_search"] / max(tot_s, 1), 4)
    res["crit_path_searches"] = crit
    res["crit_share"] = round(crit / max(tot_s, 1), 4)
    res["steal_prefix_bytes"] = steal_bytes
    for K, cs_ in ((16, 6.0), (16, 7.9), (8, 6.0)):
        res[f"occ_cost_ratio_K{K}_sc{cs_}"] = occupancy_cost_ratio(anc_search, K, 2.85, cs_)
    for K in (8, 16):
        mk = greedy_makespan(anc_search, K)
        res[f"drain_eff_K{K}"] = round(tot_s / max(K * mk, 1), 4)
        res[f"drain_tail_K{K}"] = int(max(mk - tot_s / K, 0))  # events the longest lane runs beyond the mean
    # working set (bytes): F-segment records 16 B (target, translation, I/byte, chain ptr+len), cut entries 8 B,
    # chain strings, component records 8 B, 16 lane stacks of 1 KiB
    res["ws_bytes"] = int(16 * n_seg + 8 * res["cutlist_entries"] + res["chain_sum"] + 8 * ncomp + 16 * 1024)
    res["secs"] = round(time.time() - t0, 2)
    return res


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1:]] or [47]
    assert len(ids) <= 8
    for i in ids:
        print(json.dumps(analyse(i)), flush=True)
