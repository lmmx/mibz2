"""E3 (ANALYSIS ONLY): (a) "a few transpositions at known rows": F-side adjacent swaps at every F-bucket
boundary (psi'' = psi o tau, ~sigma-1 transpositions); (b) exactness check of law T5 (excision =
induction): for disjoint thick-strip chains, sigma = pointwise exchange of G_0 and G_l splits off w
identical cycles of the shared context u (|u| = l) per strip; the residual cycle is T with the copies
excised, and psi' on residual rows equals the first-return map of psi to the complement.
Also counts how many excised rows are Open-retained (visits) vs the cuts (2w per strip) the split adds.
"""
import sys, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R1/lyndon-cycle-splitting')
import blocks as B
import grlib as G


def fbucket(b):
    n = b.n
    F = b.F()
    psi = b.psi()
    bnd = np.flatnonzero(F[1:] != F[:-1])  # F rows j with F[j] != F[j+1]
    tau = np.arange(n)
    tau[bnd], tau[bnd + 1] = bnd + 1, bnd
    pi2 = psi[tau]
    a = G.analyse(pi2, F)
    cl = a['clen']
    return len(bnd), a, cl


def excision(b, max_strips=200):
    n = b.n
    L = b.L
    st, ln, by = b.runs()
    lf = b.lf()
    psi = b.psi()
    run_of = np.repeat(np.arange(len(st)), ln)
    retained = b.open_retained()
    used = np.zeros(n, bool)
    chosen = []
    for k in np.flatnonzero(ln > 16).tolist():
        h, w = int(st[k]), int(ln[k])
        lo = h
        G0 = (h, w)
        chain = [lo]
        ok = True
        # follow G_t = LF^t(G_0) while G_{t} lies inside one L-run
        while True:
            r0 = run_of[lo]
            inside = run_of[lo + w - 1] == r0
            nxt = int(lf[lo])
            if not inside:
                break
            lo = nxt
            chain.append(lo)
            if len(chain) > 5000:
                ok = False
                break
        ell = len(chain) - 1  # chain = [G_0, G_1, ..., G_ell] lower ends; G_ell not inside one run
        if not ok or ell < 2:
            continue
        rows = np.concatenate([np.arange(c, c + w) for c in chain])
        # need G_0..G_ell (and G_{ell+1} rows for the reconnect) pairwise disjoint and unused
        if len(np.unique(rows)) != len(rows) or used[rows].any():
            continue
        used[rows] = True
        chosen.append((h, w, ell, chain))
        if len(chosen) >= max_strips:
            break
    sig = np.arange(n)
    exc_rows = []
    for h, w, ell, chain in chosen:
        g0 = np.arange(chain[0], chain[0] + w)
        gl = np.arange(chain[ell], chain[ell] + w)
        sig[g0], sig[gl] = gl, g0
        for c in chain[1:]:
            exc_rows.append(np.arange(c, c + w))
    exc = np.zeros(n, bool)
    if exc_rows:
        exc[np.concatenate(exc_rows)] = True
    pi2 = sig[psi]
    a = G.analyse(pi2, b.F())
    # predicted: 1 residual + sum w cycles; duplicates >= sum (w-1); dedup >= sum (w-1) ell
    pred_cycles = 1 + sum(w for _, w, _, _ in chosen)
    pred_dup = sum(w - 1 for _, w, _, _ in chosen)
    pred_dedup = sum((w - 1) * ell for _, w, ell, _ in chosen)
    # residual = cycle of the primary row; check it is T with the excised positions removed (oracle sa)
    lab = G.cycle_labels(pi2)
    sa = b.sa.astype(np.int64)
    nonexc = np.flatnonzero(~exc)
    res = lab == lab[nonexc[0]]
    res_pos_ok = bool((res == ~exc).all())
    p_in_copy = bool(exc[b.p])  # the primary row may lie inside an excised copy (then T starts mid-copy)
    # residual walk from its earliest-time row equals T restricted to non-excised times, in order
    x = int(nonexc[np.argmin(sa[nonexc])])
    m = int(res.sum())
    walk = np.empty(m, np.int64)
    for t in range(m):
        walk[t] = x
        x = pi2[x]
    times = sa[walk]
    order_ok = bool((np.diff(times) > 0).all()) and bool((np.sort(times) == np.flatnonzero(~exc[b.isa()])).all())
    # first-return map of psi to the complement equals psi' on residual rows
    fr_ok = True
    rr = np.flatnonzero(res)
    samp = rr[:: max(1, len(rr) // 20000)]
    for y in samp.tolist():
        z = psi[y]
        while exc[z]:
            z = psi[z]
        if z != pi2[y]:
            fr_ok = False
            break
    exc_retained = int((exc & retained).sum())
    cuts = int(2 * sum(w for _, w, _, _ in chosen))
    return dict(strips=len(chosen), cycles=a['cycles'], pred_cycles=pred_cycles, dup=a['dup_cycles'],
                pred_dup=pred_dup, dedup=a['dedup'], pred_dedup=pred_dedup, excised=int(exc.sum()),
                excised_retained=exc_retained, cuts=cuts, res_rows_ok=res_pos_ok, res_order_ok=order_ok,
                first_return_ok=fr_ok, p_in_copy=p_in_copy, mean_w=float(np.mean([w for _, w, _, _ in chosen])) if chosen else 0,
                mean_ell=float(np.mean([e for _, _, e, _ in chosen])) if chosen else 0)


def main(ids):
    for i in ids:
        b = B.load(i)
        t0 = time.time()
        k, a, cl = fbucket(b)
        print(f"{i}\tFb\ttranspositions={k}\tcycles={a['cycles']}\tmax_len={int(cl.max())}\t"
              f"max_frac={cl.max()/b.n:.3f}\tcyc_le64={int((cl<=64).sum())}\tD={a['D']}\tdedup={a['dedup']}\t"
              f"dup_cycles={a['dup_cycles']}\t{time.time()-t0:.1f}s", flush=True)
        t0 = time.time()
        e = excision(b)
        print(f"{i}\tT5-excision\t" + "\t".join(f"{kk}={vv}" for kk, vv in e.items()) + f"\t{time.time()-t0:.1f}s", flush=True)


if __name__ == '__main__':
    main([int(x) for x in sys.argv[1:]])
