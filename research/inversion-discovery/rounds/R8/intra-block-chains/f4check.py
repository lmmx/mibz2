#!/usr/bin/env python3
"""Exactness of the F4 16-B line format, built from maximal runs only (no oracle): encode every line into 4 uint32
words, decode psi(y) for EVERY row y through the line (window of <= 3 interior compares + end compare) and assert
equality with psi = stable argsort(L). Also: per-slot anchor flags round-trip; the singleton sub-piece {LF(p)}
(so the arrival at time n is always a select); worst-case field values.

Bit layout (little-endian dwords; fields chosen so 8-lane AVX2 decode is shift/and per dword after a 4x4 transpose):
  dw0 = Fbase:20 | o1:9 | f0 f1 f2           dw1 = Lbase:20 | o2:9 | f3 | oE[7:9]:2
  dw2 = l1:16 | l2:16                        dw3 = l3:16 | o3:9 | oE[0:7]:7
  o_k = Fstart(slot k) - Fbase (unused slots: o_k = oE), oE = line width <= 511; l_k = Lstart(slot k) - Lbase <= 65535.
usage: python3 f4check.py ID... > f4check.out   (<= 8 ids)
"""
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R8/intra-block-chains")
import ibc  # noqa: E402

M = lambda b: (1 << b) - 1  # noqa: E731


def encode(T_, n, flags_sub):
    sF, sL, sw = T_["sF"], T_["sL"], T_["sw"]
    lst = T_["lstart"]
    nl = len(lst)
    cnt = np.diff(np.append(lst, len(sF)))
    assert cnt.min() >= 1 and cnt.max() <= 4
    Fb = sF[lst]; Lb = sL[lst]
    oE = sF[lst + cnt - 1] + sw[lst + cnt - 1] - Fb
    assert (oE <= 511).all() and (Fb < (1 << 20)).all() and (Lb < (1 << 20)).all()
    o = np.empty((nl, 4), np.int64); l = np.zeros((nl, 4), np.int64); f = np.zeros((nl, 4), np.int64)
    for k in range(4):
        has = cnt > k
        idx = np.where(has, lst + k, lst)
        o[:, k] = np.where(has, sF[idx] - Fb, oE)
        l[:, k] = np.where(has, sL[idx] - Lb, 0)
        f[:, k] = np.where(has, flags_sub[idx], 0)
    assert (o[:, 0] == 0).all() and (o[:, 1:] <= 511).all() and (l >= 0).all() and (l <= 65535).all()
    dw = np.zeros((nl, 4), np.uint64)
    dw[:, 0] = Fb | (o[:, 1] << 20) | (f[:, 0] << 29) | (f[:, 1] << 30) | (f[:, 2] << 31)
    dw[:, 1] = Lb | (o[:, 2] << 20) | (f[:, 3] << 29) | ((oE >> 7) << 30)
    dw[:, 2] = l[:, 1] | (l[:, 2] << 16)
    dw[:, 3] = l[:, 3] | (o[:, 3] << 16) | ((oE & M(7)) << 25)
    assert (dw < (1 << 32)).all()
    return dw.astype(np.uint32)


def decode_psi(dw, y, line):
    w = dw[line].astype(np.int64)
    Fb = w[:, 0] & M(20); o1 = (w[:, 0] >> 20) & M(9)
    Lb = w[:, 1] & M(20); o2 = (w[:, 1] >> 20) & M(9)
    l1 = w[:, 2] & M(16); l2 = (w[:, 2] >> 16) & M(16)
    l3 = w[:, 3] & M(16); o3 = (w[:, 3] >> 16) & M(9)
    oE = (w[:, 3] >> 25) & M(7) | (((w[:, 1] >> 30) & 3) << 7)
    yr = y - Fb
    assert ((yr >= 0) & (yr < oE)).all()            # end compare: y inside the line
    c1 = yr >= o1; c2 = yr >= o2; c3 = yr >= o3      # 3 interior compares
    oo = np.where(c3, o3, np.where(c2, o2, np.where(c1, o1, 0)))   # blends
    ll = np.where(c3, l3, np.where(c2, l2, np.where(c1, l1, 0)))
    slot = c1.astype(int) + c2 + c3
    fl = np.stack([(w[:, 0] >> 29) & 1, (w[:, 0] >> 30) & 1, (w[:, 0] >> 31) & 1, (w[:, 1] >> 29) & 1], 1)
    return Lb + ll + (yr - oo), slot, fl[np.arange(len(y)), slot]


def main(ids):
    for i in ids:
        t0 = time.time()
        b = ibc.B.load(i)
        n = b.n
        Fs, Ls, w, by, ford = ibc.pieces(b)
        # singleton sub-piece {LF(p)}: the arrival of the last chain at p (time n) is then always a select
        lfp = int(np.flatnonzero(b.psi() == b.p)[0]) if False else None
        # LF(p) from runs alone: F-row of p's occurrence = Fstart(piece of p's run) + offset
        st, ln, _ = b.runs()
        rp = int(np.searchsorted(st, b.p, side="right") - 1)
        kp = int(np.flatnonzero(ford == rp)[0])
        lfp = int(Fs[kp] + (b.p - st[rp]))
        assert b.psi()[lfp] == b.p
        cutF = {lfp, lfp + 1}
        sF, sL, sw, sby, par = ibc.subpieces(Fs, Ls, w, by, 511)
        # extra cuts so that {lfp} is its own sub-piece
        extra = sorted(c for c in cutF if 0 < c < n and c not in set(sF[np.searchsorted(sF, c) - 1:np.searchsorted(sF, c) + 1].tolist()))
        if extra:
            allF = np.unique(np.concatenate((sF, np.array(extra))))
            k = np.searchsorted(sF, allF, side="right") - 1
            sL = sL[k] + (allF - sF[k]); sby = sby[k]; par = par[k]
            sF = allF
            sw = np.diff(np.append(sF, n))
        line_of, slot_of, lstart = ibc.pack_lines(sF, sL, sw, sby, "F4")
        T_ = dict(sF=sF, sL=sL, sw=sw, lstart=lstart)
        # anchors: p's pre-image sub-piece + K-1 width-1 runs at row quantiles (as chains.py M2, K = 1024)
        a, seg_of_anchor, rows = ibc.seg_anchor_rows(b, 1024)
        pre = []
        for y_ in rows.tolist():
            r_ = int(np.searchsorted(st, y_, side="right") - 1)
            k_ = int(np.flatnonzero(ford == r_)[0])
            pre.append(int(Fs[k_] + (y_ - st[r_])))
        flags_sub = np.zeros(len(sF), np.int64)
        pidx = ibc.piece_of_rows(sF, np.array(pre))
        assert (sw[pidx] == 1).all()                 # every anchor's pre-image is a singleton sub-piece
        flags_sub[pidx] = 1
        dw = encode(T_, n, flags_sub)
        y = np.arange(n)
        line = np.searchsorted(sF[lstart], y, side="right") - 1
        got, slot, fl = decode_psi(dw, y, line)
        ok = bool((got == b.psi()).all())
        assert ok
        sub_of_y = ibc.piece_of_rows(sF, y)
        assert (slot == slot_of[sub_of_y]).all()
        nflag = int(fl.sum())
        assert nflag == len(set(pre))
        print(f"block {i}: n {n} r {len(Fs)} sub {len(sF)} (+{len(extra)} cuts for {{LF(p)}}) lines {len(lstart)} "
              f"= {16*len(lstart)/len(Fs):.3f} B/run; psi decoded through F4 lines == psi on all {n} rows: {ok}; "
              f"anchor flags {nflag} == anchors {len(set(pre))}; max o {int(np.max((dw[:,3] >> 16) & 511))} "
              f"({time.time()-t0:.1f} s)", flush=True)


if __name__ == "__main__":
    main([int(x) for x in sys.argv[1:]][:8])
