"""compressed-permutation-ops: how many run-level operations / cycle segments does the cycle need?

ANALYSIS ONLY (sa, isa, T are oracles).  usage: python3 segments.py OUTFILE DMAX_N ID [ID ...]

1. Lockstep run-level walk (the natural "walk all runs at once" schedule).  Seeds S; every arc runs from
   one seed to the next seed in time (LF: backward, psi: forward).  At round k every walker in the same
   piece of the map (LF: an L-run; psi: the F-interval of an L-run) is advanced by ONE interval op.
   ops(S, dir) = #distinct (round, piece) over all rows.  Seeds tried: H (run heads), H u E (heads+tails).
2. Translated-copy LZ (TLZ) of the cycle: greedy left-to-right parse of the cycle where a copy phrase at
   time t has a source s < t and offset d (|d| <= D) with row[t+i] = row[s+i] + d and equal output for every
   copied element (co-travel: [y, y+d] inside one piece at each step, and equal bytes / equal words).
   Suffix-closed, so greedy = minimum phrase count for this copy class (sources restricted to |d| <= D).
   n-level: cycle of psi (bytes F); R-level: cycle of psiR (the tour; words W, Open's attribution).
"""
import sys, json, time
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import numpy as np
import blocks as B


def run_from(bt):
    """length of the run of consecutive True starting at each position (no wrap)"""
    N = len(bt)
    out = np.zeros(N + 1, np.int64)
    # positions of False act as resets; distance to next False
    f = np.flatnonzero(~bt)
    nxt = np.full(N + 1, N, np.int64)
    nxt[f] = f
    nxt = np.minimum.accumulate(nxt[::-1])[::-1]
    out[:N] = nxt[:N] - np.arange(N)
    return out[:N]


def greedy(Lmax):
    N = len(Lmax)
    Lmax = np.minimum(Lmax, N - np.arange(N))   # a phrase cannot run past the end of the parsed cycle
    t = 0
    copies = lits = copied = 0
    starts = []
    Lm = Lmax.tolist()
    while t < N:
        L = Lm[t]
        starts.append(t)
        if L >= 1:
            copies += 1; copied += L; t += L
        else:
            lits += 1; t += 1
    return copies, lits, copied, np.array(starts, np.int64)


def lockstep(time_of_row, seeds_mask, piece, n, forward):
    """ops = #distinct (round, piece) pairs; round from the seed that starts the row's arc"""
    t_seed = np.sort(time_of_row[seeds_mask])
    t = time_of_row
    if forward:   # arc from the largest seed time <= t
        k = np.searchsorted(t_seed, t, side='right') - 1
        base = np.where(k >= 0, t_seed[k % len(t_seed)], t_seed[-1] - n)
        rnd = t - base
    else:         # arc from the smallest seed time >= t
        k = np.searchsorted(t_seed, t, side='left')
        base = np.where(k < len(t_seed), t_seed[np.minimum(k, len(t_seed) - 1)], t_seed[0] + n)
        rnd = base - t
    key = rnd.astype(np.int64) * (int(piece.max()) + 1) + piece
    return int(len(np.unique(key))), int(rnd.max())


def block(i, dmax_n):
    b = B.load(i)
    n, p = b.n, b.p
    sa = b.sa.astype(np.int64)
    isa = b.isa()
    psi = b.psi()
    F = b.F()
    st, ln, by = b.runs()
    r = len(st)
    out = dict(id=i, n=n, r=r)
    # ---- 1. lockstep run-level walks
    run_id = np.repeat(np.arange(r), ln)            # L-run of each row (LF piece)
    piece_psi = run_id[psi]                         # psi piece of row x = L-run containing psi(x)
    H = np.zeros(n, bool); H[st] = True
    HE = H.copy(); HE[st + ln - 1] = True
    for name, S in (('H', H), ('HE', HE)):
        out[f'lock_LF_{name}'], out[f'lock_LF_{name}_maxround'] = lockstep(sa, S, run_id, n, forward=False)
        out[f'lock_psi_{name}'], out[f'lock_psi_{name}_maxround'] = lockstep(sa, S, piece_psi, n, forward=True)
    out['seeds_H'] = int(H.sum()); out['seeds_HE'] = int(HE.sum())
    # ---- 2a. TLZ of the n-cycle (psi), |d| <= dmax_n
    Lmax = np.zeros(n, np.int64)
    per_d = {}
    xt = isa                                        # row at time t
    for d in range(1, dmax_n + 1):
        Dd = np.zeros(n, bool)
        Dd[:n - d] = (psi[d:] == psi[:-d] + d) & (F[d:] == F[:-d])
        bt = Dd[xt]                                 # lower strand = row at time t
        cot = run_from(bt)                          # co-travel steps of pair (x_t, x_t + d) from time t
        # (i) current = upper strand, source = lower strand y = x_t - d visited earlier
        y = xt - d
        ok = y >= 0
        s = np.where(ok, sa[np.maximum(y, 0)], n)
        c1 = np.where(ok & (s < np.arange(n)), cot[np.minimum(s, n - 1)], 0)
        # (ii) current = lower strand, source = upper strand x_t + d visited earlier
        y2 = xt + d
        ok2 = y2 < n
        s2 = np.where(ok2, sa[np.minimum(y2, n - 1)], n)
        c2 = np.where(ok2 & (s2 < np.arange(n)), cot, 0)
        Lmax = np.maximum(Lmax, np.maximum(c1, c2))
        if d in (1, 2, 4, 8, 16, 32, 64, dmax_n):
            cp, li, cd, _ = greedy(Lmax)
            per_d[d] = dict(copies=cp, lits=li, copied=cd, phrases=cp + li)
    out['tlz_n'] = per_d
    # ---- 2b. TLZ of the tour (R level, words), |d| <= 16
    mask = b.open_retained()
    R = np.flatnonzero(mask).astype(np.int64)
    m = len(R)
    tR = sa[R]
    o = np.argsort(tR, kind='stable')               # o[j] = R-rank visited at step j
    tpos = np.empty(m, np.int64); tpos[o] = np.arange(m)
    psiR = np.empty(m, np.int64); psiR[o] = np.roll(o, -1)
    l = (tR[psiR] - tR) % n; l[l == 0] = n
    lcp_pad = np.append(b.lcp.astype(np.int64), 0)
    lcpR = np.minimum.reduceat(lcp_pad, R + 1)[:m - 1]
    out['m'] = m
    LmaxR = np.zeros(m, np.int64)
    W = None
    perR = {}
    ar = np.arange(m)
    for d in range(1, 17):
        W = lcpR[:m - d] if d == 1 else np.minimum(W[:m - d], lcpR[d - 1:m - 1])
        Dd = np.zeros(m, bool)
        Dd[:m - d] = (psiR[d:] == psiR[:-d] + d) & (l[d:] == l[:-d]) & (W >= l[:-d])
        bt = Dd[o]
        cot = run_from(bt)
        y = o - d
        ok = y >= 0
        s = np.where(ok, tpos[np.maximum(y, 0)], m)
        c1 = np.where(ok & (s < ar), cot[np.minimum(s, m - 1)], 0)
        y2 = o + d
        ok2 = y2 < m
        s2 = np.where(ok2, tpos[np.minimum(y2, m - 1)], m)
        c2 = np.where(ok2 & (s2 < ar), cot, 0)
        LmaxR = np.maximum(LmaxR, np.maximum(c1, c2))
        if d in (1, 2, 4, 8, 16):
            cp, li, cd, starts = greedy(LmaxR)
            # bytes copied = sum of word lengths of copied visits
            cover = np.zeros(m + 1, np.int64)
            Ls = np.minimum(LmaxR, m - ar)[starts]
            cs = starts[Ls >= 1]; ce = cs + Ls[Ls >= 1]
            np.add.at(cover, cs, 1); np.add.at(cover, ce, -1)
            copied_mask = np.cumsum(cover)[:m] > 0
            lw = l[o]
            perR[d] = dict(copies=cp, lits=li, copied=cd, phrases=cp + li,
                           copied_bytes=int(lw[copied_mask].sum()),
                           copy_len_mean=round(cd / max(cp, 1), 3))
    out['tlz_R'] = perR
    return out


if __name__ == '__main__':
    dst = sys.argv[1]; dmax = int(sys.argv[2])
    with open(dst, 'a') as f:
        for i in map(int, sys.argv[3:]):
            t0 = time.time()
            o = block(i, dmax)
            o['wall_s'] = round(time.time() - t0, 1)
            f.write(json.dumps(o) + '\n'); f.flush()
            print(json.dumps(o), flush=True)
