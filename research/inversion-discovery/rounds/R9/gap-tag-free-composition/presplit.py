#!/usr/bin/env python3
"""R9 gap-tag-free-composition, variant IH-P: compose ONLY strip-strip junctions; every gap tag is static.

Construction (exact; ANALYSIS replay, build-free):
 1. Static restriction (no composition): cut every strip S = rows [s, s+w), translation t_S, at
      (a) the ends of the J runs inside its domain (J = LF(R) positions; J runs = Open's I-gaps), and
      (b) the preimages of the R-block ends inside its image [s+t, s+w+t) (R-blocks = Open's D-gaps).
    Each resulting piece is tagged: started (domain inside a J run: an I-gap tag), terminated (image inside an
    R-block: an R-block tag). The literal cells (J run x R-block overlaps) are tags too and never enter the loop.
 2. Right-end induction over the active pieces with implicit holes (gtf.py IH loop). Active domains are never J
    and active images never R, so the loop has NO start / end events: every iteration is a strip-strip
    composition (hole regions are folded by M := max(end(top-last), end(bottom-last))).
 3. Lift: adjacent final pieces with the same word and translation are merged (one compare per final piece).
 Checked: merged finals + literal cells == oracle band cells (= Open's final nodes).
Counts per block: cut pieces, SS compositions, distinct SS junctions (vs dSS), distinct composed words,
final pieces before/after merge, the static cut work, and Open's steps/puts for comparison.
Usage: presplit.py ID ...
"""
import json
import sys
import time
import bisect

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R9/gap-tag-free-composition")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402
import gtf  # noqa: E402

HB = gtf.HB
MASK = gtf.MASK


def ih_loop(n, init):
    """init: list of (lo, w, t, hid, started, terminated). Returns counts, finals (lo, w, t, hash, len)."""
    K = len(init)
    lo = [0] * (K + 1); wd = [0] * (K + 1); tr = [0] * (K + 1)
    hsh = [0] * (K + 1); hl = [0] * (K + 1); pw = [1] * (K + 1)
    fs = [0] * (K + 1); ls = [0] * (K + 1)
    started = [False] * (K + 1); termd = [False] * (K + 1)
    finals = []
    tops, bots = [], []
    for k, (l_, w_, t_, hid, s_, e_) in enumerate(init):
        u = k + 1
        lo[u] = l_; wd[u] = w_; tr[u] = t_; hsh[u] = hid; hl[u] = 1; pw[u] = HB; fs[u] = hid; ls[u] = hid
        started[u] = s_; termd[u] = e_
        if s_ and e_:
            finals.append((l_, w_, t_, hid, 1))
            continue
        if not s_:
            tops.append(u)
        if not e_:
            bots.append(u)
    tops.sort(key=lambda u: lo[u])
    bots.sort(key=lambda u: lo[u] + tr[u])
    N0 = K + 1
    prv = [[0] * N0, [0] * N0]
    nxt = [[0] * N0, [0] * N0]
    for side, lst in ((0, tops), (1, bots)):
        prev = 0
        for u in lst:
            nxt[side][prev] = u; prv[side][u] = prev; prev = u
        nxt[side][prev] = 0; prv[side][0] = prev

    def pop_tail(u, side):
        q = prv[side][u]; nxt[side][q] = 0; prv[side][0] = q

    def insert(at, u, side):
        nx = nxt[side][at]
        prv[side][u] = at; nxt[side][u] = nx; nxt[side][at] = u; prv[side][nx] = u

    def cut(u, side):
        a, z = prv[side][u], nxt[side][u]
        nxt[side][a] = z; prv[side][z] = a

    C = dict(put_bytes=0, iters=0, folds=0, SS=0, SS_new=0, SS_eq=0, SS_bw=0, SS_tw=0, ST_pop=0, ST_split=0, EN_pop=0, EN_split=0)
    juncs = set(); words = set()
    M = n
    while True:
        x, y = prv[0][0], prv[1][0]
        ex = lo[x] + wd[x] if x else 0
        fy = lo[y] + tr[y] + wd[y] if y else 0
        M2 = ex if ex > fy else fy
        if M2 < M:
            C["folds"] += 1
            M = M2
        if M == 0:
            break
        C["iters"] += 1
        if not (ex == M and fy == M):
            if ex == M:                     # START: bottom hole is J; x's domain ends at M
                if lo[x] >= fy:
                    C["ST_pop"] += 1
                    pop_tail(x, 0); started[x] = True
                    if termd[x]:
                        finals.append((lo[x], wd[x], tr[x], hsh[x], hl[x]))
                    M = lo[x]
                else:
                    C["ST_split"] += 1
                    z = len(lo)
                    for arr in (prv[0], prv[1], nxt[0], nxt[1]):
                        arr.append(0)
                    lo.append(fy); wd.append(M - fy); tr.append(tr[x]); hsh.append(hsh[x]); pw.append(pw[x])
                    hl.append(hl[x]); fs.append(fs[x]); ls.append(ls[x]); started.append(True); termd.append(termd[x])
                    if termd[x]:
                        finals.append((lo[z], wd[z], tr[z], hsh[z], hl[z]))
                    else:
                        insert(x, z, 1)
                    wd[x] = fy - lo[x]
                    M = fy
            else:                           # END: top hole is R; y's image ends at M
                yl = lo[y] + tr[y]
                if yl >= ex:
                    C["EN_pop"] += 1
                    pop_tail(y, 1); termd[y] = True
                    if started[y]:
                        finals.append((lo[y], wd[y], tr[y], hsh[y], hl[y]))
                    M = yl
                else:
                    C["EN_split"] += 1
                    z = len(lo)
                    for arr in (prv[0], prv[1], nxt[0], nxt[1]):
                        arr.append(0)
                    lo.append(ex - tr[y]); wd.append(M - ex); tr.append(tr[y]); hsh.append(hsh[y]); pw.append(pw[y])
                    hl.append(hl[y]); fs.append(fs[y]); ls.append(ls[y]); started.append(started[y]); termd.append(True)
                    if started[y]:
                        finals.append((lo[z], wd[z], tr[z], hsh[z], hl[z]))
                    else:
                        insert(y, z, 0)
                    wd[y] = ex - yl
                    M = ex
            continue
        aw = M - lo[x]
        bw = M - (lo[y] + tr[y])
        jn = (ls[y], fs[x])
        C["SS"] += 1
        if jn not in juncs:
            juncs.add(jn); C["SS_new"] += 1
        nh = (hsh[y] * pw[x] + hsh[x]) & MASK
        npw = (pw[y] * pw[x]) & MASK
        words.add((nh, hl[y] + hl[x]))
        C["put_bytes"] += hl[y] + hl[x]
        if aw <= bw:
            C["SS_eq" if aw == bw else "SS_bw"] += 1
            pop_tail(x, 0)
            lo[x] -= tr[y]; tr[x] += tr[y]
            hsh[x] = nh; pw[x] = npw; hl[x] += hl[y]; fs[x] = fs[y]
            if started[y]:
                started[x] = True
                if termd[x]:
                    finals.append((lo[x], wd[x], tr[x], hsh[x], hl[x]))
            else:
                insert(y, x, 0)
            if aw == bw:
                if not started[y]:
                    cut(y, 0)
                pop_tail(y, 1)
            else:
                wd[y] -= aw
            M -= aw
        else:
            C["SS_tw"] += 1
            pop_tail(y, 1)
            tr[y] += tr[x]
            hsh[y] = nh; pw[y] = npw; hl[y] += hl[x]; ls[y] = ls[x]
            if termd[x]:
                termd[y] = True
                if started[y]:
                    finals.append((lo[y], wd[y], tr[y], hsh[y], hl[y]))
            else:
                insert(x, y, 1)
            wd[x] -= bw
            M -= bw
    C["SS_distinct_words"] = len(words)
    return C, finals


def build_init(strips, lf, comp, inJ, R, jbounds, rbounds, mode):
    """mode: 'JR' cut at J-run and R-block boundaries; 'J' only J; 'R' only R; 'W' no cuts, but whole source /
    sink strips pre-resolved; 'N' nothing pre-resolved (= IH with static literal cells)."""
    init = []
    ncut = 0
    for (s, c, w, tb) in strips:
        t = int(lf[s]) - s
        hid = int(comp[s]) + 1
        pts = [s, s + w]
        if 'J' in mode:
            a = jbounds[np.searchsorted(jbounds, s, side="right"):np.searchsorted(jbounds, s + w, side="left")]
            pts += a.tolist(); ncut += len(a)
        if 'R' in mode:
            bimg = rbounds[np.searchsorted(rbounds, s + t, side="right"):np.searchsorted(rbounds, s + w + t, side="left")] - t
            pts += bimg.tolist(); ncut += len(bimg)
        pts = sorted(set(pts))
        for u, v in zip(pts[:-1], pts[1:]):
            if mode == 'N':
                sj = er = False
            elif 'w' in mode or mode == 'W':      # flags on both sides (whole pieces pre-resolved)
                sj = bool(inJ[u:v].all()); er = bool(R[u + t:v + t].all())
            else:                                  # flags only on the cut side
                sj = bool(inJ[u:v].all()) if 'J' in mode else False
                er = bool(R[u + t:v + t].all()) if 'R' in mode else False
            init.append((u, v - u, t, hid, sj, er))
    return init, ncut


def analyse(i, modes=("JR",)):
    T0 = time.time()
    b = B.load(i)
    n, p = b.n, b.p
    st, ln, by = b.runs()
    pieces = gtf.pieces_of(n, p, st, ln, by)
    m, thin_base, strips = gtf.strips_of(pieces)
    R = b.open_retained()
    lf = b.lf(); psi = b.psi()
    cells, cuts, p8, comp, inJ = gtf.oracle_cells(b, R)
    # J runs (positions) and R-blocks (rows): boundary lists
    Jb = np.flatnonzero(np.diff(np.concatenate(([0], inJ.astype(np.int8), [0]))) != 0)   # alternating starts/ends
    jst, jen = Jb[0::2], Jb[1::2]
    Rb = np.flatnonzero(np.diff(np.concatenate(([0], R.astype(np.int8), [0]))) != 0)
    rst, ren = Rb[0::2], Rb[1::2]
    jbounds = np.unique(np.concatenate((jst, jen)))
    rbounds = np.unique(np.concatenate((rst, ren)))
    # literal cells (J run x R-block overlaps) are static tags: maximal runs of rows that are J and R
    JR = inJ & R
    Lb = np.flatnonzero(np.diff(np.concatenate(([0], JR.astype(np.int8), [0]))) != 0)
    lits = list(zip(Lb[0::2].tolist(), (Lb[1::2] - Lb[0::2]).tolist()))
    out = dict(id=i, n=n, m=m, strips=len(strips), literal_cells=len(lits), oracle_cells=len(cells),
               igaps=int(len(jst)), rblocks=int(len(rst)))
    A = gtf.open_replay(n, strips, m, thin_base)
    out["open_steps"] = A["steps"]; out["open_SS"] = A["SS"]; out["open_SS_new"] = A["SS_new"]
    out["open_ST"] = A["ST"]; out["open_EN"] = A["EN"]; out["open_LIT"] = A["LIT"]
    out["open_puts"] = A["puts"]; out["open_put_bytes"] = A["put_bytes"]
    for mode in modes:
        init, ncut = build_init(strips, lf, comp, inJ, R, jbounds, rbounds, mode)
        C, finals = ih_loop(n, init)
        finals.sort()
        merged = []
        for f in finals:            # lift: merge adjacent finals with equal word and translation
            if merged and merged[-1][0] + merged[-1][1] == f[0] and merged[-1][2:] == f[2:]:
                lo_, w_, t_, h_, l_ = merged[-1]
                merged[-1] = (lo_, w_ + f[1], t_, h_, l_)
            else:
                merged.append(f)
        got = sorted([(lo_, w_, t_, l_, h_) for (lo_, w_, t_, h_, l_) in merged] +
                     [(a, w_, 0, 0, 0) for (a, w_) in lits])
        d = dict(cuts=ncut, pieces=len(init), finals=len(finals), lift_merges=len(finals) - len(merged),
                 exact=(got == sorted(cells)), **C)
        out[mode] = d
    out["secs"] = round(time.time() - T0, 1)
    return out


if __name__ == "__main__":
    MODES = ("JR", "J", "R", "Jw", "Rw", "W", "N")
    for a in sys.argv[1:]:
        print(json.dumps(analyse(int(a), modes=MODES)), flush=True)
