"""R1 cylinder-copies, part 2: exact (uncapped) adaptive cylinder copies in D coordinates.

ANALYSIS ONLY (sa, lcp, T oracles; counts, not a decoder).  Conventions = cyl.py / census-tour.

Co-travel horizon of an adjacent D pair (a, a+1): h(a) = max k with tw_k[a] (k-cylinder unbroken).
Since tw_k[a] = AND_{s<k} twin1[psiR^s(a)] and psiR^s(x_j) = x_{j+s}, h(x_j) is the run length of
twin1 flags along the tour starting at time j (cyclic).  Rows y, x lie in one k-cylinder iff
min h over the pairs between them >= k (cylinders = maximal intervals of pairs with h >= k).

A visitor x (time j) can copy c visits from a source y (time j' < j) iff c <= min h(y..x) and
c <= j - j' (the source's c-visit output and its end row x_{j'+c} exist: resume = x_{j'+c} + (x-y)).
Variants of the source set:
  ANY   every earlier visit is a source (needs per-visit registration: twin-like bookkeeping)
  SEG   ANY restricted to the visitor's anchor segment (Open's 96 D-rank anchors; lanes walk a
        segment in tour order); copies also stop at the segment end
  DEC   only decision points are sources (records written once per decision); a visitor scans the
        recorded rows of its own P_1 piece (all of them: upper bound) -- "DEC1": one slot per P_1
        piece holding the most recent decision row (a single table lookup per decision)
Greedy parse: at a decision point, copy c visits if c >= theta, else chase k0 visits (k0 = 1:
a decision at every chased visit).
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

SLIM = False


def greedy(cj, ell_t, theta, k0, cap_end):
    m = len(cj)
    cum = np.concatenate(([0], np.cumsum(ell_t)))
    cjl = cj.tolist()
    capl = cap_end.tolist()
    j = 0
    copies = cv = cb = chased = decisions = 0
    lens = []
    while j < m:
        decisions += 1
        c = min(cjl[j], capl[j] - j)
        if c >= theta:
            copies += 1
            cv += c
            cb += int(cum[j + c] - cum[j])
            lens.append(c)
            j += c
        else:
            s = min(k0, m - j)
            chased += s
            j += s
    lens = np.asarray(lens) if lens else np.zeros(1, np.int64)
    return dict(decisions=decisions, copies=copies, copied_visits=cv, copied_bytes=cb, chased=chased,
                mean=float(lens.mean()), p50=float(np.median(lens)), p90=float(np.percentile(lens, 90)),
                max=int(lens.max()))


def greedy_dec(trk, hp, ell_t, theta, k0, single_slot, pid1, seg_of_time, seg_end):
    """sources = earlier decision points only (sequential simulation).  hp = h per D pair (len m-1).
    single_slot: one record per P_1 piece (the most recent decision row in it)."""
    m = len(trk)
    cum = np.concatenate(([0], np.cumsum(ell_t)))
    rec = [-1] * m
    slot = {}
    hpl = hp.tolist()
    trl = trk.tolist()
    pidl = pid1.tolist()
    segl = seg_of_time.tolist()
    segend = seg_end.tolist()
    jof = [0] * m
    for j, x in enumerate(trl):
        jof[x] = j
    j = 0
    copies = cv = cb = chased = decisions = 0
    lens = []
    while j < m:
        decisions += 1
        x = trl[j]
        best = 0
        if single_slot:
            y = slot.get(pidl[x], -1)
            if y >= 0 and segl[rec[y]] == segl[j]:
                lo, hi = (y, x) if y < x else (x, y)
                cot = min(hpl[lo:hi]) if hi > lo else 0
                best = min(cot, j - rec[y])
            slot[pidl[x]] = x
        else:
            cur = 1 << 60
            d = 1
            while x - d >= 0:
                cur = min(cur, hpl[x - d])
                if cur == 0:
                    break
                t = rec[x - d]
                if t >= 0 and segl[t] == segl[j]:
                    best = max(best, min(cur, j - t))
                d += 1
            cur = 1 << 60
            d = 1
            while x + d <= m - 1:
                cur = min(cur, hpl[x + d - 1])
                if cur == 0:
                    break
                t = rec[x + d]
                if t >= 0 and segl[t] == segl[j]:
                    best = max(best, min(cur, j - t))
                d += 1
        rec[x] = j
        c = min(best, segend[j] - j)
        if c >= theta:
            copies += 1
            cv += c
            cb += int(cum[j + c] - cum[j])
            lens.append(c)
            j += c
        else:
            s = min(k0, m - j)
            chased += s
            j += s
    lens = np.asarray(lens) if lens else np.zeros(1, np.int64)
    return dict(decisions=decisions, copies=copies, copied_visits=cv, copied_bytes=cb, chased=chased,
                mean=float(lens.mean()), p50=float(np.median(lens)), p90=float(np.percentile(lens, 90)),
                max=int(lens.max()))


def run(i, full=True):
    T0 = time.time()
    b = B.load(i)
    n = b.n
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    trk = rank_of[tr]
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)
    ell = tl[jof]
    psiR = trk[(jof + 1) % m]
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1])
    twin1 = eqw & (psiR[1:] == psiR[:-1] + 1)
    out = dict(id=i, n=n, m=m)

    # ---- horizon h per pair from run lengths of twin flags along the tour
    s = np.zeros(m, bool)
    v = trk < m - 1
    s[v] = twin1[trk[v]]
    assert not s.all()
    ss = np.concatenate((s, s)).astype(np.int8)
    dd = np.diff(np.concatenate(([0], ss, [0])))
    st, en = np.flatnonzero(dd == 1), np.flatnonzero(dd == -1)
    h2 = np.zeros(2 * m, np.int64)
    pos = np.flatnonzero(ss)
    h2[pos] = en[np.repeat(np.arange(len(st)), en - st)] - pos
    h_time = h2[:m]
    hp = h_time[jof[: m - 1]]                     # h of pair (a, a+1)
    # cross-check against direct composition for k <= 8
    tw = twin1.copy()
    img = psiR.copy()
    for k in range(1, 9):
        if k > 1:
            idx = img[:-1]
            ok = idx < m - 1
            nw = np.zeros(m - 1, bool)
            sel = tw & ok
            nw[sel] = twin1[idx[sel]]
            tw = nw
            img = psiR[img]
        assert ((hp >= k) == tw).all(), (i, k)
    out["h_pairs_hist_log2"] = np.bincount(np.floor(np.log2(hp[hp > 0])).astype(int), minlength=16).tolist()
    out["h_zero"] = int((hp == 0).sum())
    out["h_max"] = int(hp.max())
    pid1 = np.concatenate(([0], np.cumsum(hp == 0)))   # P_1 piece id per D-rank
    out["P1"] = int(pid1[-1] + 1)
    out["piece_width_max"] = int(np.bincount(pid1).max())

    # ---- segments
    mark = int(rank_of[b.p])
    anchors = np.unique((mark + (np.arange(96) * m) // 96) % m) if m >= 96 else np.array([mark])
    at = np.sort(jof[anchors])
    seg_of_time = np.searchsorted(at, np.arange(m), side="right") - 1
    seg_end_by_seg = np.append(at[1:], m)
    seg_end = seg_end_by_seg[seg_of_time]          # time at which the visitor's segment ends
    out["segments"] = int(len(at))

    # ---- best complete source per visitor (ANY, SEG), vectorised over offsets
    best_any = np.zeros(m, np.int64)
    best_seg = np.zeros(m, np.int64)
    segx = seg_of_time[jof]                          # segment of each D-rank's visit
    for side in (-1, 1):
        if side < 0:
            xs = np.arange(1, m)
            cur = hp[xs - 1].copy()
        else:
            xs = np.arange(0, m - 1)
            cur = hp[xs].copy()
        d = 1
        while len(xs):
            keep = cur > 0
            xs, cur = xs[keep], cur[keep]
            if not len(xs):
                break
            y = xs + side * d
            dt = jof[xs] - jof[y]
            ok = dt > 0
            c = np.minimum(cur, dt)
            np.maximum.at(best_any, xs[ok], c[ok])
            oks = ok & (segx[xs] == segx[y])
            np.maximum.at(best_seg, xs[oks], c[oks])
            d += 1
            if side < 0:
                valid = xs - d >= 0
                xs, cur = xs[valid], cur[valid]
                cur = np.minimum(cur, hp[xs - d])
            else:
                valid = xs + d <= m - 1
                xs, cur = xs[valid], cur[valid]
                cur = np.minimum(cur, hp[xs + d - 1])
    cj_any = best_any[trk]
    cj_seg = best_seg[trk]
    out["cj_any_hist_log2"] = np.bincount(np.floor(np.log2(cj_any[cj_any > 0])).astype(int), minlength=16).tolist()
    out["cj_any_zero"] = int((cj_any == 0).sum())
    out["cj_any_max"] = int(cj_any.max())
    end_all = np.full(m, m, np.int64)
    res = {}
    thetas, k0s = ((2, 4), (1, 4, 8)) if SLIM else ((2, 3, 4, 8), (1, 2, 4, 8, 16))
    for theta in thetas:
        for k0 in k0s:
            res[f"ANY_t{theta}_k{k0}"] = greedy(cj_any, tl, theta, k0, end_all)
            res[f"SEG_t{theta}_k{k0}"] = greedy(cj_seg, tl, theta, k0, seg_end)
    if full:
        for theta in (2, 4):
            for k0 in ((1, 4) if SLIM else (1, 4, 8)):
                res[f"DEC_t{theta}_k{k0}"] = greedy_dec(trk, hp, tl, theta, k0, False, pid1, seg_of_time * 0, end_all)
                res[f"DECSEG_t{theta}_k{k0}"] = greedy_dec(trk, hp, tl, theta, k0, False, pid1, seg_of_time, seg_end)
                res[f"DEC1SEG_t{theta}_k{k0}"] = greedy_dec(trk, hp, tl, theta, k0, True, pid1, seg_of_time, seg_end)
    out["greedy"] = res
    out["secs"] = round(time.time() - T0, 2)
    return out


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1].split(",")]
    dst = sys.argv[2]
    full = "--nodec" not in sys.argv
    SLIM = "--slim" in sys.argv
    with open(dst, "a") as f:
        for i in ids:
            r = run(i, full)
            f.write(json.dumps(r) + "\n")
            f.flush()
            print(i, r["m"], r["secs"], flush=True)
