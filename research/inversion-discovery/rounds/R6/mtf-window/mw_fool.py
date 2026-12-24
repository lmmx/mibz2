"""R6 mtf-window, step 3: constructive fooling pairs (no bounded lookahead, with ANY state, decides literal(x),
a maximal or sealed band start, the strip-image piece (PIDX), or the C-thin chain length).

Swap law (asserted on every construction): swapping two adjacent distinct bytes of L composes LF with the
transposition of the two positions (LF'(i) = LF(i+1), LF'(i+1) = LF(i), every other entry unchanged, since every
other occurrence count and the byte counts are unchanged). One swap therefore splits LF's single cycle; a second swap
at j, j+1 lying in different cycles of the split permutation merges it back. A string is the BWT of a primitive word
iff its standard permutation is one cycle, so two swaps placed after the window give a second VALID block column
L2 (single n-cycle, same byte counts, same n and primary row) that agrees with L1 on every position, record and MTF
rank up to the end of the window, hence on every state an online Pass 1 can hold at that point.

Target: a row z far ahead (> W + 2 runs after the decision's own run) that is the HEAD of a maximal run of width
exactly 17. Swap 1 exchanges that run's tail with the next byte, so the run becomes width 16 (thin) while z stays in
it. Decisions flipped:
  LIT   x in R, x-1 in R, same F bucket, psi(x) = z, psi(x-1) thin: literal(x) False -> True; the D-consecutive
        pair (x-1, x) goes from mixed (a maximal-band break) to both-literal and row-adjacent in one bucket (never a
        break); Open's sealed bands are replayed on both columns (exact mirror of map/open-structure/verify.py).
  PIDX  a strip s whose image start f_s = z: the row-tiling piece holding f_s goes from a strip to an R-block.
  CTHIN a thin group G_0 (2 <= w <= 16) with G_1 = LF(G_0) ending at the tail of a width-17 run (swap 1 removes
        that tail from the run): the chain's first step stays inside one run in L1 but not in L2, so l >= 2 vs l = 1.

Every partner L2 is checked to be a complete valid input: one LF cycle (cycle_ids), same byte counts, same n and
primary row, identical through the window's end position, and T2 = invert(L2, p) passes mibz2's RLE1 parse
(src/rle.rs:28-46; any count byte is accepted, a final four-byte run without a count byte is rejected).

usage: python3 mw_fool.py id W [W ...]
"""
import sys

import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R6/mtf-window')
import blocks as B  # noqa: E402
from mw_counts import open_replay  # noqa: E402

LIMIT = 16


def lf_of(L):
    psi = np.argsort(L, kind='stable')
    lf = np.empty(len(L), np.int64)
    lf[psi] = np.arange(len(L))
    return lf, psi


def cycle_ids(perm):
    n = len(perm)
    cid = -np.ones(n, np.int64)
    c = 0
    for s in range(n):
        if cid[s] >= 0:
            continue
        x = s
        while cid[x] < 0:
            cid[x] = c
            x = perm[x]
        c += 1
    return cid, c


def runs_of(L):
    n = len(L)
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    return st, ln


def retained(L, p):
    st, ln = runs_of(L)
    keep = np.repeat(ln <= LIMIT, ln)
    keep[p] = True
    return keep


def invert(L, p):
    """T from L and the primary row: x_0 = p, T[t] = F[x_t], x_{t+1} = psi(x_t)"""
    psi = np.argsort(L, kind='stable').tolist()
    F = np.sort(L, kind='stable')
    xs = np.empty(len(L), np.int64)
    x = p
    for t in range(len(L)):
        xs[t] = x
        x = psi[x]
    return F[xs]


def rle1_ok(T):
    """src/rle.rs:28-46 greedy parse: four equal bytes take the next byte as a count (any value 0..255); the only
    rejection is a four-byte run with no count byte left (ErrorKind::RunUnfinished)"""
    t = T.tolist()
    n = len(t)
    i = 0
    while i < n:
        c = t[i]
        if i + 3 < n and t[i + 1] == c and t[i + 2] == c and t[i + 3] == c:
            if i + 4 >= n:
                return False
            i += 5
        else:
            i += 1
    return True


def make_pair(L1, lf1, p, tail, cut, avoid_byte):
    """swap 1 at (tail, tail+1); swap 2 after cut merging the two cycles; returns (L3, j) with T3 RLE1-valid, or None"""
    n = len(L1)
    if tail <= cut or tail + 1 >= n or p in (tail, tail + 1):
        return None
    L2 = L1.copy()
    L2[tail], L2[tail + 1] = L2[tail + 1], L2[tail]
    lfa, _ = lf_of(L2)
    assert lfa[tail] == lf1[tail + 1] and lfa[tail + 1] == lf1[tail] and np.count_nonzero(lfa != lf1) == 2
    cid, nc = cycle_ids(lfa)
    assert nc == 2, nc
    js = np.flatnonzero((L2[:-1] != L2[1:]) & (L2[:-1] != avoid_byte) & (L2[1:] != avoid_byte))
    js = js[(js > cut) & (np.abs(js - tail) > 20) & (js != p) & (js + 1 != p)]
    js = js[cid[js] != cid[js + 1]]
    for j in js[:4].tolist():
        L3 = L2.copy()
        L3[j], L3[j + 1] = L3[j + 1], L3[j]
        lf3, _ = lf_of(L3)
        _, nc3 = cycle_ids(lf3)
        assert nc3 == 1
        assert np.array_equal(np.bincount(L1, minlength=256), np.bincount(L3, minlength=256))
        assert np.array_equal(L1[:cut + 1], L3[:cut + 1])
        if rle1_ok(invert(L3, p)):
            return L3, j
    return None


def sealed_starts(L, p, R):
    b = B.Block(-1, len(L), p, 0, L, None, None, None)
    rp = open_replay(b, R)
    return set(q[2] for q in rp['bands'])


def main(i, Ws):
    b = B.load(i)
    L1 = b.L.copy()
    n, p = b.n, b.p
    lf1, psi1 = lf_of(L1)
    R1 = retained(L1, p)
    st, ln = runs_of(L1)
    nr = len(st)
    run_of = np.repeat(np.arange(nr), ln)
    F = np.sort(L1, kind='stable')
    D1 = np.cumsum(R1) - 1
    ss1 = sealed_starts(L1, p, R1)
    head17 = (ln == LIMIT + 1)
    T1 = invert(L1, p)
    print(f'block {i} n {n} runs {nr} p {p}; inversion convention check T(L1,p) == captured T: '
          f'{bool(np.array_equal(T1, b.T))}; T1 RLE1-valid: {rle1_ok(T1)}')
    for W in Ws:
        res = {}
        # ---- LIT + band starts ----
        xs = np.flatnonzero(R1[1:] & R1[:-1] & (F[1:] == F[:-1])) + 1
        z = psi1[xs]
        rz = run_of[z]
        ok = (st[rz] == z) & head17[rz] & (rz - run_of[xs] > W + 2) & R1[psi1[xs - 1]] & (xs != p) & (xs - 1 != p)
        for x in np.random.default_rng(W).permutation(xs[ok])[:30]:
            k = run_of[psi1[x]]
            cut = st[min(run_of[x] + W + 1, nr - 1)]
            r = make_pair(L1, lf1, p, st[k] + ln[k] - 1, cut, F[x])
            if r is None:
                continue
            L3, j = r
            lf3, psi3 = lf_of(L3)
            R3 = retained(L3, p)
            lit = (bool(R1[psi1[x]]), bool(R3[psi3[x]]))
            litp = (bool(R1[psi1[x - 1]]), bool(R3[psi3[x - 1]]))
            inR = bool(R1[x] and R3[x] and R1[x - 1] and R3[x - 1])
            mb = (lit[0] != litp[0], lit[1] != litp[1])
            ss3 = sealed_starts(L3, p, R3)
            d = int(D1[x])
            sb = (d in ss1, d in ss3)
            if inR and lit[0] != lit[1] and mb[0] != mb[1]:
                res['LIT'] = (f'x={x} run {run_of[x]}, psi(x) {k - run_of[x]} runs ahead, swaps {st[k] + ln[k] - 1},{j}; '
                              f'literal(x) {lit[0]}->{lit[1]}; literal(x-1) {litp[0]}->{litp[1]}; '
                              f'maximal-band break at D(x) {mb[0]}->{mb[1]}; Open sealed band start at D(x) {sb[0]}->{sb[1]}')
                res['SEALED_FLIP'] = sb[0] != sb[1]
                break
        # ---- PIDX ----
        thick = np.flatnonzero(ln > LIMIT)
        f = lf1[st[thick]]
        rf = run_of[f]
        ok = (st[rf] == f) & head17[rf] & (rf - thick > W + 2)
        for k0 in np.random.default_rng(W + 1).permutation(thick[ok])[:30]:
            fz = lf1[st[k0]]
            k = run_of[fz]
            cut = st[min(k0 + W + 1, nr - 1)]
            r = make_pair(L1, lf1, p, st[k] + ln[k] - 1, cut, L1[fz])
            if r is None:
                continue
            L3, j = r
            R3 = retained(L3, p)
            st3, ln3 = runs_of(L3)
            k3 = np.searchsorted(st3, fz, 'right') - 1
            typ = ('strip' if not R1[fz] else 'R-block', 'strip' if not R3[fz] else 'R-block')
            same_fs = bool(lf_of(L3)[0][st[k0]] == fz)
            if typ[0] != typ[1] and same_fs:
                res['PIDX'] = (f'strip run {k0} (width {ln[k0]}), f_s={fz} lies {k - k0} runs ahead; f_s unchanged {same_fs}; '
                               f'piece holding f_s {typ[0]}->{typ[1]} (run width {ln[k]}->{ln3[k3]})')
                break
        # ---- CTHIN: G_1 = LF(G_0) ends at the tail of a width-17 run far ahead ----
        g0 = np.flatnonzero((ln >= 2) & (ln <= LIMIT))
        f = lf1[st[g0]]
        e = f + ln[g0] - 1
        re_ = run_of[e]
        ok = (run_of[f] == re_) & head17[re_] & (st[re_] + ln[re_] - 1 == e) & (re_ - g0 > W + 2) & (ln[re_] > ln[g0])
        for k0 in np.random.default_rng(W + 2).permutation(g0[ok])[:30]:
            fz = lf1[st[k0]]
            k = run_of[fz]
            cut = st[min(k0 + W + 1, nr - 1)]
            r = make_pair(L1, lf1, p, st[k] + ln[k] - 1, cut, L1[fz])
            if r is None:
                continue
            L3, j = r
            st3, ln3 = runs_of(L3)
            lf3, _ = lf_of(L3)
            run3 = np.repeat(np.arange(len(st3)), ln3)
            w = ln[k0]
            g1 = (lf1[st[k0]], lf3[st[k0]])
            ins = (bool(run_of[g1[0]] == run_of[g1[0] + w - 1]), bool(run3[g1[1]] == run3[g1[1] + w - 1]))
            if g1[0] == g1[1] and ins[0] != ins[1]:
                res['CTHIN'] = (f'group run {k0} (w {w}), G_1 at {g1[0]} lies {k - k0} runs ahead; '
                                f'G_1 inside one run {ins[0]}->{ins[1]} (chain l >= 2 vs l = 1)')
                break
        for kk in ('LIT', 'PIDX', 'CTHIN'):
            print(f'  W={W} {kk}: ' + (('FOUND ' + res[kk]) if kk in res else 'not found'))
        if 'SEALED_FLIP' in res:
            print(f'  W={W} sealed band start flipped: {res["SEALED_FLIP"]}')


if __name__ == '__main__':
    main(int(sys.argv[1]), [int(a) for a in sys.argv[2:]])
