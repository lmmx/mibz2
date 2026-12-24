#!/usr/bin/env python3
"""R4 simd-realisation: P8 F-piece move structure, Nishimoto-Tabei style balancing, band-path census.

Mechanism inputs: L (maximal runs) and p only.  No sa / isa / T is used anywhere in this file.
(psi = stable argsort of L is the plain LF/psi permutation derived from L; a decoder gets the
 per-fragment LF bases from Pass-1 counters.  It is used here to lay out the F-piece table and to
 simulate paths vectorised for COUNTING; the counts are of the mechanism's own operations.)

Per block:
 1. F-piece table (P8 / R3 fsim.py piece_table semantics): fragments = thick runs (> 16) split at p;
    F-pieces = LF(fragment) images + maximal LF(R) blocks inside one F bucket.
 2. Balancing with max K interior starts per strip-piece output interval: an interval with k >= K+1
    interior starts is cut at u_K, u_2K, ... (P9.3 rule for K = 3), sub-pieces keep translation,
    byte and ORIGINAL end; rounds repeat until no heavy interval.  Counts new pieces, rounds,
    new starts per round, heavy splits per round, and the extra splits for u16 offsets (width < 65536).
 3. Vectorised forward simulation of ALL R rows (total work = n); bands = maximal glued runs
    (x, x+1 glued iff same ORIGINAL piece at every step) -> band starts; per band-start step:
    balanced window position = (sub-piece holding z) - target(sub-piece of y).
Usage: python3 bal.py ID [ID ...]  -> one JSON line per block
"""
from __future__ import annotations

import csv
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

LIMIT = 16
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"


def costs_row(i):
    for r in csv.DictReader(open(COSTS), delimiter="\t"):
        if int(r["block"]) == i:
            return r
    raise KeyError(i)


def piece_table(b):
    n, p, L = b.n, b.p, b.L
    R = b.open_retained(LIMIT)
    thick = ~R
    head = np.ones(n, bool)
    head[1:] = (L[1:] != L[:-1]) | (thick[1:] & ~thick[:-1])
    fmask = thick & head
    fpos = np.flatnonzero(fmask)
    brk = np.flatnonzero(np.diff(np.concatenate((thick.astype(np.int8), [0]))) == -1) + 1
    nxt_f = np.append(fpos[1:], n)
    se = brk[np.searchsorted(brk, fpos, side="right")]
    fend = np.minimum(nxt_f, se)
    psi = b.psi()
    fid = np.full(n, -1, np.int64)
    fid[thick] = np.cumsum(fmask)[thick] - 1
    lab = fid[psi]
    F = L[psi]
    newp = np.ones(n, bool)
    newp[1:] = (lab[1:] != lab[:-1]) | (F[1:] != F[:-1])
    pstart = np.flatnonzero(newp)
    pidx = np.cumsum(newp) - 1
    npc = len(pstart)
    pend = np.append(pstart[1:], n)
    pfrag = lab[pstart]
    ptype = (pfrag >= 0).astype(np.int8)
    pdelta = np.zeros(npc, np.int64)
    sp = ptype == 1
    pdelta[sp] = fpos[pfrag[sp]] - pstart[sp]
    return dict(n=n, R=R, fpos=fpos, fend=fend, pstart=pstart, pend=pend, ptype=ptype, pfrag=pfrag,
                pdelta=pdelta, pidx=pidx, nf=len(fpos), np=npc, pbyte=F[pstart])


def balance(T, K, wcap=None, max_rounds=10000):
    """Sub-pieces of strip pieces: arrays (a = input start, lo = output start, w, parent piece).
    S = sorted input starts of all F-pieces / sub-pieces.  Returns stats and the balanced S + sub-piece
    arrays (strip sub-pieces only; LF(R) blocks are never split)."""
    pstart, pend, ptype, pdelta = T["pstart"], T["pend"], T["ptype"], T["pdelta"]
    sp = np.flatnonzero(ptype == 1)
    a = pstart[sp].copy()
    w = (pend[sp] - pstart[sp]).copy()
    lo = a + pdelta[sp]
    par = sp.copy()
    S = pstart.copy()
    st = dict(rounds=0, new_starts=0, heavy_splits=0, per_round=[], cap_splits=0)
    if wcap is not None:
        # split pieces wider than wcap (input-side) so that relative offsets fit u16
        big = np.flatnonzero(w > wcap)
        if len(big):
            reps = (w[big] + wcap - 1) // wcap
            st["cap_splits"] = int((reps - 1).sum())
            # LF(R) blocks wider than wcap too (terminal offsets): count only
        st["lfr_wider_than_cap"] = int(((pend - pstart)[ptype == 0] > wcap).sum())
        st["strip_wider_than_cap"] = int(len(big))
        if len(big):
            ia = []
            for j in big.tolist():
                k = int((w[j] + wcap - 1) // wcap)
                for t in range(1, k):
                    ia.append((j, t * wcap))
            ja = np.array([x[0] for x in ia]); off = np.array([x[1] for x in ia])
            na = a[ja] + off; nlo = lo[ja] + off
            # rebuild sub-piece arrays
            cut_by = {}
            for j, o in zip(ja.tolist(), off.tolist()):
                cut_by.setdefault(j, []).append(o)
            A, LO, W, P = [], [], [], []
            for j in range(len(a)):
                if j in cut_by:
                    offs = [0] + cut_by[j] + [int(w[j])]
                    for u, v in zip(offs[:-1], offs[1:]):
                        A.append(a[j] + u); LO.append(lo[j] + u); W.append(v - u); P.append(par[j])
                else:
                    A.append(a[j]); LO.append(lo[j]); W.append(w[j]); P.append(par[j])
            a, lo, w, par = map(lambda x: np.array(x, np.int64), (A, LO, W, P))
            S = np.sort(np.concatenate((S, na)))
    while True:
        l_idx = np.searchsorted(S, lo, side="right")
        r_idx = np.searchsorted(S, lo + w, side="left")
        k = r_idx - l_idx
        heavy = np.flatnonzero(k >= K + 1)
        if len(heavy) == 0:
            break
        st["rounds"] += 1
        if st["rounds"] > max_rounds:
            raise RuntimeError("no termination")
        nc = k[heavy] // K                      # cuts at u_K, u_2K, ..., u_{K*nc}
        hj = np.repeat(heavy, nc)
        t = np.arange(nc.sum()) - np.repeat(np.cumsum(nc) - nc, nc) + 1
        u = S[l_idx[hj] + t * K - 1]            # output positions of the cuts
        off = u - lo[hj]
        new_in = a[hj] + off                    # new input starts
        st["per_round"].append(dict(heavy=int(len(heavy)), new=int(len(new_in)),
                                    k_mean=float(k[heavy].mean())))
        st["new_starts"] += int(len(new_in))
        st["heavy_splits"] += int(len(heavy))
        # split sub-pieces: build new arrays (sorted by (index, offset))
        cnt = np.zeros(len(a), np.int64)
        np.add.at(cnt, hj, 1)
        tot = cnt + 1
        rep = np.repeat(np.arange(len(a)), tot)
        first_of = np.cumsum(tot) - tot
        pos_in = np.arange(tot.sum()) - np.repeat(first_of, tot)
        # offsets per sub-piece: 0 for pos 0, else cut offsets in order
        offs_all = np.zeros(tot.sum(), np.int64)
        # place cut offsets: for each cut (hj, t) at slot first_of[hj] + t
        offs_all[first_of[hj] + t] = off
        ends_all = np.empty_like(offs_all)
        nxt = np.arange(1, tot.sum() + 1)
        last = pos_in == np.repeat(tot - 1, tot)
        ends_all[~last] = offs_all[nxt[~last]]
        ends_all[last] = w[rep[last]]
        a = a[rep] + offs_all
        lo = lo[rep] + offs_all
        par = par[rep]
        w = ends_all - offs_all
        S = np.sort(np.concatenate((S, new_in)))
    return st, S, a, lo, w, par


def simulate_all(b, T, S, a_sub, lo_sub, w_sub):
    """Vectorised forward paths of all R rows; bands by the glue law; window positions on the
    balanced structure for band-start steps."""
    n = b.n
    R = T["R"]
    pstart, pend, ptype, pdelta, pidx = T["pstart"], T["pend"], T["ptype"], T["pdelta"], T["pidx"]
    rows = np.flatnonzero(R)
    m = len(rows)
    # balanced sub-piece index of every F-row
    nb = len(S)
    flag = np.zeros(n, bool)
    flag[S] = True
    bpid = np.cumsum(flag) - 1                       # sub-piece (input interval) holding F-row j
    # strip sub-pieces: map input start -> its sub-piece index; target = sub-piece holding lo
    sub_of_start = bpid[a_sub]
    tgt = np.full(nb, -1, np.int64)
    tgt[sub_of_start] = bpid[lo_sub]
    isstrip = np.zeros(nb, bool)
    isstrip[sub_of_start] = True
    # interior count of each strip sub-piece's output interval
    kint = np.full(nb, -1, np.int64)
    kint[sub_of_start] = np.searchsorted(S, lo_sub + w_sub, side="left") - np.searchsorted(S, lo_sub, side="right")
    # component (maximal R block) id of each R row: x, x+1 both in R and consecutive rows
    cont = np.zeros(m, bool)
    cont[1:] = rows[1:] == rows[:-1] + 1
    y = rows.copy()
    alive = np.ones(m, bool)
    glued = cont.copy()          # glued[k]: entry k glued to entry k-1 (so far)
    steps_len = np.zeros(m, np.int64)    # number of strip steps on the path of entry k
    rec_src, rec_win, rec_kint, rec_ent = [], [], [], []
    # band starts are only known at the end; record windows for all entries' steps? too big (n).
    # Two passes: pass 1 -> glue; pass 2 -> band-start entries only.
    for pas in (1, 2):
        y = rows.copy()
        alive = np.ones(m, bool) if pas == 1 else bstart_mask.copy()
        act = np.flatnonzero(alive)
        while len(act):
            P = pidx[y[act]]
            if pas == 1:
                # glue: compare with predecessor entry (k-1) still glued
                kk = act[glued[act]]
                if len(kk):
                    same = pidx[y[kk]] == pidx[y[kk - 1]]
                    glued[kk] = same & alive[kk - 1]
            strip = ptype[P] == 1
            done = act[~strip]
            alive[done] = False
            go = act[strip]
            Pg = P[strip]
            z = y[go] + pdelta[Pg]
            if pas == 2:
                sb = bpid[y[go]]
                rec_src.append(sb)
                rec_win.append(bpid[z] - tgt[sb])
                rec_kint.append(kint[sb])
            steps_len[go] += (1 if pas == 1 else 0)
            y[go] = z
            act = go
        if pas == 1:
            bstart_mask = ~glued
    src = np.concatenate(rec_src) if rec_src else np.zeros(0, np.int64)
    win = np.concatenate(rec_win) if rec_win else np.zeros(0, np.int64)
    kin = np.concatenate(rec_kint) if rec_kint else np.zeros(0, np.int64)
    wB = steps_len[bstart_mask] + 1
    return dict(bands=int(bstart_mask.sum()), word_bytes=int(wB.sum()), steps=int((wB - 1).sum()),
                lit=int((wB == 1).sum()), short=int(((wB > 1) & (wB <= 16)).sum()), long=int((wB > 16).sum()),
                win_hist=np.bincount(np.minimum(win, 9), minlength=10).tolist() if len(win) else [],
                win_max=int(win.max()) if len(win) else 0,
                win_neg=int((win < 0).sum()),
                steps_rigid=int((kin == 0).sum()),
                comps=int((~cont).sum()))


def run(i, Ks=(1, 3, 7), sim=True):
    t0 = time.time()
    b = B.load(i)
    T = piece_table(b)
    cr = costs_row(i)
    out = dict(block=i, n=b.n, m=int(T["R"].sum()), fragments=int(T["nf"]), fpieces=int(T["np"]),
               fpieces_strip=int(T["ptype"].sum()), open_bands=int(cr["bands"]), open_long=int(cr["bands_long"]))
    # unbalanced interior counts per fragment output interval
    S0 = T["pstart"]
    sp = np.flatnonzero(T["ptype"] == 1)
    lo0 = T["pstart"][sp] + T["pdelta"][sp]
    w0 = T["pend"][sp] - T["pstart"][sp]
    k0 = np.searchsorted(S0, lo0 + w0, side="left") - np.searchsorted(S0, lo0, side="right")
    out["interior0_hist_0_1_2_3_4_7_8_15_16p"] = [int((k0 == 0).sum()), int((k0 == 1).sum()), int((k0 == 2).sum()),
                                                  int((k0 == 3).sum()), int(((k0 >= 4) & (k0 <= 7)).sum()),
                                                  int(((k0 >= 8) & (k0 <= 15)).sum()), int((k0 >= 16).sum())]
    out["interior0_max"] = int(k0.max()) if len(k0) else 0
    out["strip_w_gt_65535"] = int((w0 > 65535).sum())
    out["lfr_w_gt_65535"] = int(((T["pend"] - T["pstart"])[T["ptype"] == 0] > 65535).sum())
    keep = None
    for K in Ks:
        st, S, a, lo, w, par = balance(T, K)
        out[f"K{K}"] = dict(pieces=int(len(S)), new=int(len(S) - T["np"]), rounds=st["rounds"],
                            heavy_splits=st["heavy_splits"],
                            per_round=[(r["heavy"], r["new"]) for r in st["per_round"][:8]])
        if K == 3:
            keep = (S, a, lo, w)
    # u16-offset variant: cap widths at 65535 then K = 3
    st, S16, a16, lo16, w16, _ = balance(T, 3, wcap=65535)
    out["K3_cap16"] = dict(pieces=int(len(S16)), new=int(len(S16) - T["np"]), rounds=st["rounds"],
                           cap_splits=st["cap_splits"])
    out["table_kb_16B_K3"] = round(len(S16) * 16 / 1024, 1)
    out["table_kb_32B_K3"] = round(len(keep[0]) * 32 / 1024, 1)
    if sim:
        S, a, lo, w = keep
        out["sim"] = simulate_all(b, T, S, a, lo, w)
        out["sim"]["bands_eq_open"] = out["sim"]["bands"] == out["open_bands"]
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    for a_ in sys.argv[1:]:
        print(json.dumps(run(int(a_))), flush=True)
