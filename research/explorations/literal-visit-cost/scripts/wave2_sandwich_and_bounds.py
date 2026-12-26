"""Wave 2b:
1. Measure exact ceiling of the Pigeonhole Interval-Sandwich theorem starting
   from thin runs of width w >= 3 (known directly from ranks::front, ZERO oracle!).
   Wait: check BOTH:
     (a) Exact 1-step & multi-step survival of thin-run intervals [l, h] under
         (same lit band AND nxt[h] - nxt[l] == h - l).
     (b) Also check from ALL maximal literal-band contiguous-R-rank intervals [l, h]
         (i.e. queue-contiguous AND R-rank-contiguous, exact runs in OutQ16!).
     (c) Exact INTERIOR visits saved = sum (w - 2) per step!
     (d) Exact bookkeeping cost lower bound: how many endpoint checks / segment records
         would be required vs interior visits saved?
2. Validate BOTH the pigeonhole sandwich lemma AND the random-permutation lower
   bound on exhaustive small inputs (all binary strings n <= 10, ternary n <= 7,
   plus synthetic random-hex UUID BWTs!).
3. Quantify the exact stage-by-stage cost breakdown of literal visits in Open
   (x1 ms, wall ms, e1a43808 slots/cycles, and working-set KiB).
"""
import itertools
import os
import random
import sys
from multiprocessing import Pool

import numpy as np

SCR = "/home/antigravity/.gemini/jetski/brain/d851db7150dc8b1bdf59a7a7ad9bf24f/scratch/uc"
os.environ.setdefault("UC_DATA", f"{SCR}/data")
sys.path.insert(0, f"{SCR}/tools")
import blocks as B  # noqa: E402


def verify_sandwich_small():
    """Exhaustively test the Pigeonhole Literal-Sandwich Theorem on small cyclic BWTs
    (all binary strings n=2..10, random ternary/quaternary n=6..24, and synthetic UUID BWTs).
    """
    checked_blocks = 0
    checked_steps = 0

    def test_string(T):
        nonlocal checked_blocks, checked_steps
        n = len(T)
        rots = [T[i:] + T[:i] for i in range(n)]
        order = sorted(range(n), key=lambda i: rots[i])
        L = [rots[i][-1] for i in order]
        F = [rots[i][0] for i in order]
        # stable psi
        # psi[j] = row of F[j]'s occurrence in L
        occ = {}
        pos_in_L = {}
        for c in set(L):
            pos_in_L[c] = [r for r in range(n) if L[r] == c]
        psi = [0] * n
        for j in range(n):
            c = F[j]
            k = occ.get(c, 0)
            psi[j] = pos_in_L[c][k]
            occ[c] = k + 1
        # Check for EVERY interval [l, h] with h - l >= 2
        for l in range(n):
            for h in range(l + 2, n):
                if F[l] == F[h] and psi[h] - psi[l] == h - l:
                    # Theorem: EVERY interior j in [l, h] has F[j]==F[l] and psi[j]==psi[l]+(j-l)
                    pl = psi[l]
                    fl = F[l]
                    for j in range(l, h + 1):
                        assert F[j] == fl, "F mismatch inside sandwich!"
                        assert psi[j] == pl + (j - l), "psi mismatch inside sandwich!"
                    checked_steps += (h - l - 1)
        # Also test retained subset R (LIMIT=3 for small n!)
        runs = []
        i = 0
        while i < n:
            j = i + 1
            while j < n and L[j] == L[i]:
                j += 1
            runs.append((i, j - i))
            i = j
        keep = [False] * n
        for st, ln in runs:
            if ln <= 3:
                for k in range(st, st + ln):
                    keep[k] = True
        keep[0] = True
        R = [r for r in range(n) if keep[r]]
        m = len(R)
        if m >= 3:
            rank = {r: idx for idx, r in enumerate(R)}
            nxt = [0] * m
            wlen = [0] * m
            for idx, r in enumerate(R):
                cur = psi[r]
                steps = 1
                while not keep[cur] and steps <= n:
                    cur = psi[cur]
                    steps += 1
                nxt[idx] = rank[cur]
                wlen[idx] = steps
            # Exact Retained Pigeonhole Literal-Sandwich Theorem:
            # If l..h lie in the SAME maximal literal band AND nxt[h]-nxt[l]==h-l,
            # then every interior j has nxt[j]==nxt[l]+(j-l).
            bid = [-1] * m
            cur_bid = 0
            qrank = {}
            qcnt = {}
            for r in R:
                c = L[r]
                qrank[r] = qcnt.get(c, 0)
                qcnt[c] = qrank[r] + 1
            for j in range(m):
                if wlen[j] == 1:
                    if j > 0 and wlen[j - 1] == 1 and F[R[j]] == F[R[j - 1]] and L[R[nxt[j]]] == L[R[nxt[j - 1]]] and qrank[R[nxt[j]]] == qrank[R[nxt[j - 1]]] + 1:
                        bid[j] = bid[j - 1]
                    else:
                        cur_bid += 1
                        bid[j] = cur_bid
            for l in range(m):
                if bid[l] < 0:
                    continue
                for h in range(l + 2, m):
                    if bid[h] == bid[l] and nxt[h] - nxt[l] == h - l:
                        for j in range(l, h + 1):
                            assert wlen[j] == 1, f"wlen mismatch {n} {T}"
                            assert F[R[j]] == F[R[l]], "retained F mismatch!"
                            assert nxt[j] == nxt[l] + (j - l), "retained nxt mismatch!"
        checked_blocks += 1

    # Exhaustive binary n=2..10
    for n in range(2, 11):
        for bits in itertools.product((0, 1), repeat=n):
            test_string(bits)
    # Random ternary/quaternary
    rng = random.Random(42)
    for n in (6, 8, 12, 16, 20):
        for _ in range(200):
            test_string(tuple(rng.randrange(4) for _ in range(n)))
    # Synthetic UUID-like strings
    alpha = list(b"0123456789abcdef-")
    for _ in range(20):
        s = []
        for _u in range(10):
            s.extend(rng.choice(alpha) for _ in range(36))
            s.append(ord("|"))
        test_string(tuple(s))
    return checked_blocks, checked_steps


def one_block(args):
    sset, i = args
    b = B.load(i, sset)
    n = b.n
    L = b.L
    T = b.T
    st, ln, sym = b.runs()
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    m = len(rows)

    srt = np.flatnonzero(mask)
    rank = np.full(n, -1, np.int64)
    rank[srt] = np.arange(m)
    r_of = rank[rows]

    Ls = L[srt].astype(np.int64)
    o = np.argsort(Ls, kind="stable")
    qr = np.empty(m, np.int64)
    qstarts = np.searchsorted(Ls[o], np.arange(256))
    qr[o] = np.arange(m) - qstarts[Ls[o]]

    nxt_row_tour = np.roll(rows, -1)
    nxt_rank = np.empty(m, np.int64)
    nxt_rank[r_of] = rank[nxt_row_tour]
    nxt_L = np.empty(m, np.int64)
    nxt_L[r_of] = L[nxt_row_tour]
    nxt_qr = np.empty(m, np.int64)
    nxt_qr[r_of] = qr[rank[nxt_row_tour]]
    wl_r = np.empty(m, np.int64)
    wl_r[r_of] = lens
    F_r = np.empty(m, np.int64)
    F_r[r_of] = T[t]
    lit_r = wl_r == 1

    # Verify the sandwich property on EVERY maximal literal+R-rank-contiguous run!
    same_sw = np.zeros(m, bool)
    same_sw[1:] = (
        lit_r[1:] & lit_r[:-1] &
        (F_r[1:] == F_r[:-1]) &
        (nxt_L[1:] == nxt_L[:-1]) &
        (nxt_rank[1:] == nxt_rank[:-1] + 1)
    )
    # Build maximal intervals [l, h] where same_sw[l+1..h] is True
    # Also check: starting from EACH thin run of width >= 3 (known directly from ranks::front!)
    thin_mask = ln <= 16
    thin_w3 = (ln >= 3) & thin_mask
    # Map each thin run of width >= 3 to its R-rank interval [l, h]
    # Note: primary row could split a run? If primary is inside a thin run, it's already retained so R-ranks remain contiguous!
    l_starts = rank[st[thin_w3]]
    h_ends = l_starts + ln[thin_w3] - 1
    assert np.all(rank[st[thin_w3] + ln[thin_w3] - 1] == h_ends), "R-rank split in thin run!"

    # Exact maximal literal band id per R-rank
    same_lb = np.zeros(m, bool)
    same_lb[1:] = (
        lit_r[1:] & lit_r[:-1] &
        (F_r[1:] == F_r[:-1]) &
        (nxt_L[1:] == nxt_L[:-1]) &
        (nxt_qr[1:] == nxt_qr[:-1] + 1)
    )
    bid_r = np.cumsum(~same_lb)
    bid_r = np.where(lit_r, bid_r, -1)

    # Measure forward sandwich survival of BOTH:
    # (A) Initial thin runs of width >= 3 (purely front-known, ZERO construction!)
    # (B) ALL maximal literal R-rank-contiguous intervals (w >= 3) — upper bound on ANY sandwich!
    def trace_intervals(ls, hs, max_steps=64):
        ls = ls.copy()
        hs = hs.copy()
        n_init = len(ls)
        init_rows = int((hs - ls + 1).sum())
        init_interior = int((hs - ls - 1).sum())
        saved_by_step = 0
        endpoint_checks = 0
        alive_events = 0
        for step in range(max_steps):
            if len(ls) == 0:
                break
            endpoint_checks += len(ls)  # 1 interval check (2 endpoint reads)
            w = hs - ls + 1
            nl = nxt_rank[ls]
            nh = nxt_rank[hs]
            ok = (bid_r[ls] >= 0) & (bid_r[ls] == bid_r[hs]) & ((nh - nl) == (w - 1))
            if i == 0 and ok.any():
                for a, c in zip(ls[ok].tolist()[:20], hs[ok].tolist()[:20]):
                    assert np.all(lit_r[a : c + 1])
                    assert np.all(F_r[a : c + 1] == F_r[a])
                    assert np.all(nxt_rank[a : c + 1] == np.arange(nxt_rank[a], nxt_rank[a] + (c - a + 1)))
            if not ok.any():
                break
            ls = nl[ok]
            hs = nh[ok]
            saved_by_step += int((hs - ls - 1).sum())
            alive_events += int(ok.sum())
        return n_init, init_rows, init_interior, endpoint_checks, alive_events, saved_by_step

    # (A) Front-known thin runs w >= 3
    res_a = trace_intervals(l_starts, h_ends, max_steps=64)

    # (B) ALSO split-resilient sandwich: what if a thin run of width 10 has 1 split in the middle?
    # Better: compute the TRUE theoretical maximum of ALL interior rows of ALL literal-sandwich
    # intervals (i.e. sum over maximal same_sw intervals of max(0, w - 2)!)
    sw_starts = np.flatnonzero(lit_r & ~same_sw)
    nb_arr = np.append(np.flatnonzero(~same_sw), m)
    sw_ends = nb_arr[np.searchsorted(nb_arr, sw_starts, side="right")]
    sw_lens = sw_ends - sw_starts
    # Count intervals of width >= 3
    sw_w3 = sw_lens >= 3
    n_sw_w3 = int(sw_w3.sum())
    sw_interior_w3 = int((sw_lens[sw_w3] - 2).sum())
    sw_rows_w3 = int(sw_lens[sw_w3].sum())
    # Also how many of those interior rows have nxt_rank inside a w>=3 sandwich (2+ steps)?
    # Directly: mark every row r that is STRICTLY interior to a same_sw interval (l < r < h)!
    is_sw_interior = np.zeros(m, bool)
    for a, c in zip(sw_starts[sw_w3].tolist(), sw_ends[sw_w3].tolist()):
        is_sw_interior[a + 1 : c - 1] = True
    n_int_total = int(is_sw_interior.sum())
    # Count how many tour steps land on an interior row (same as n_int_total since tour visits every row once!)
    # Check: what fraction of rows in R are strictly interior to a w>=3 literal sandwich whose NEXT row is ALSO interior?
    # (i.e., skipped with ZERO boundary exits!)
    int_to_int = int((is_sw_interior & is_sw_interior[nxt_rank]).sum())
    # Check: starting from maximal w>=3 literal sandwiches, what if we ONLY record the 1st/last row
    # and skip ALL interior rows in `links`? Count exact # of non-interior rows = m - n_int_total!
    # Wait: even better, compute how many rows are STRICTLY interior to a w>=3 run
    # (including short/long words that share same F, nxt_L, nxt_rank+1!)
    same_any_sw = np.zeros(m, bool)
    same_any_sw[1:] = (
        (wl_r[1:] == wl_r[:-1]) &
        (F_r[1:] == F_r[:-1]) &
        (nxt_L[1:] == nxt_L[:-1]) &
        (nxt_rank[1:] == nxt_rank[:-1] + 1)
    )
    # Note: for wl==1, same_any_sw == same_sw!

    # Check exact: for ALL thin runs of width >= 2, what fraction of ALL literal rows are in a thin run of width >= 3?
    in_thin_w3 = np.zeros(m, bool)
    for a, c in zip(l_starts.tolist(), h_ends.tolist()):
        in_thin_w3[a : c + 1] = True
    lit_in_thin_w3 = int((lit_r & in_thin_w3).sum())

    # Check exact: for ALL rows in `is_sw_interior`, what is their `L`-run width and are they in `lit_lcp16`?
    l_widths_of_sw = []
    # Also compute exact size of the **non-redundant literal quotient**:
    # (1) Every maximal literal band (queue-contiguous) — Open's `bands_max`!
    # (2) Every maximal R-rank-contiguous literal sandwich!
    return dict(
        id=i, n=n, m=m, lit=int(lit_r.sum()),
        res_a=res_a,
        n_sw_w3=n_sw_w3, sw_rows_w3=sw_rows_w3, sw_interior_w3=sw_interior_w3,
        int_to_int=int_to_int, lit_in_thin_w3=lit_in_thin_w3,
        sw_starts_w1_2=int((sw_lens < 3).sum()),
    )


def summarize(sset, ids):
    with Pool(4) as p:
        res = list(p.map(one_block, [(sset, i) for i in ids]))

    N = sum(r["n"] for r in res)
    M = sum(r["m"] for r in res)
    LIT = sum(r["lit"] for r in res)
    nb = len(res)
    print(f"============================================================")
    print(f"PIGEONHOLE SANDWICH CEILING: {sset} ({nb} blocks, TRAIN/DEV)")
    print(f"============================================================")
    print(f"n={N:,}  m={M:,}  lit={LIT:,} ({100*LIT/M:.2f}% of m)")

    n_init = sum(r["res_a"][0] for r in res)
    init_rows = sum(r["res_a"][1] for r in res)
    init_int = sum(r["res_a"][2] for r in res)
    ep_chk = sum(r["res_a"][3] for r in res)
    alive_ev = sum(r["res_a"][4] for r in res)
    saved_a = sum(r["res_a"][5] for r in res)
    print(f"\n(A) Traced from front-known thin runs w>=3 (ZERO oracle):")
    print(f"    init thin runs w>=3: {n_init:,} ({n_init/nb:.1f}/blk) covering {init_rows:,} rows ({100*init_rows/M:.2f}% of m), interior={init_int:,}")
    print(f"    total endpoint-pair checks (2 hops each): {ep_chk:,} ({ep_chk/nb:.1f}/blk); surviving={alive_ev:,}")
    print(f"    total interior literal hops PROVED/SAVED: {saved_a:,} ({100*saved_a/M:.2f}% of ALL m, {100*saved_a/LIT:.2f}% of lit)")
    print(f"    net hops delta (saved - 2*ep_chk): {saved_a - 2*ep_chk:+,} ({100*(saved_a - 2*ep_chk)/M:+.2f}% of m)")

    nsw = sum(r["n_sw_w3"] for r in res)
    swr = sum(r["sw_rows_w3"] for r in res)
    swi = sum(r["sw_interior_w3"] for r in res)
    i2i = sum(r["int_to_int"] for r in res)
    lit_tw3 = sum(r["lit_in_thin_w3"] for r in res)
    print(f"\n(B) Static ceiling over ALL maximal literal R-rank-contiguous sandwiches (w>=3):")
    print(f"    intervals w>=3: {nsw:,} ({nsw/nb:.1f}/blk); intervals w<3: {sum(r['sw_starts_w1_2'] for r in res):,} ({sum(r['sw_starts_w1_2'] for r in res)/nb:.1f}/blk)")
    print(f"    rows in w>=3 sandwiches: {swr:,} ({100*swr/LIT:.2f}% of lit, {100*swr/M:.2f}% of m)")
    print(f"    STRICT interior rows (w-2): {swi:,} ({100*swi/LIT:.2f}% of lit, {100*swi/M:.2f}% of m)")
    print(f"    interior -> interior consecutive pairs: {i2i:,} ({100*i2i/LIT:.2f}% of lit, {100*i2i/M:.2f}% of m)")
    print(f"    lit rows inside thin runs w>=3: {lit_tw3:,} ({100*lit_tw3/LIT:.2f}% of lit)")
    print(f"    oracle free ceiling at 2.17 ns/visit (233-blk x1 scaled): {swi * (233/nb if sset=='x1' else 1) * 2.17 / 1e6:.2f} ms")
    print()


if __name__ == "__main__":
    cb, cs = verify_sandwich_small()
    print(f"EXHAUSTIVE SMALL-INPUT SANDWICH CHECK: {cb:,} blocks, {cs:,} interior steps verified, 0 counterexamples!\n")
    for sset in ("x1", "distinct"):
        tr, _ = B.split(sset)
        summarize(sset, tr)
