"""R7 run-signature-sources, exactness: a window certificate certifies ONE byte, not two.

For a certified pair (z in B, z' = z - D in A; A, B = equal windows of W maximal runs, A the nearest
earlier equal window of B) whose true depth is >= 2 on the captured column L1, build a second VALID column
L3 (one LF cycle, same byte counts, same n and primary row, RLE1-parseable output) such that:
  - L3 == L1 on every row of A and B and on the two runs around each (so A, B and their run widths are
    unchanged), and on every row of the source path LF^j(z'), j = 0..k (all the source-side content);
  - the Pass-1 table still pairs B with A (nearest earlier equal window recomputed on L3);
  - LF(z) is the same row, but L3[LF(z)] != L1[LF(z)] = L1[LF(z')]: the depth of (z, z') drops to 1.
So a decoder that copied >= 2 bytes from the certificate and the source alone is wrong on L3 (an attacker
also sets the stored CRC to match that wrong output), and every further byte must be read at the target
side (LF^j(z)). Construction: R6 mtf-window's swap law (an adjacent swap of distinct bytes composes LF
with a transposition) at (y, y+1), y = LF(z) a run boundary, then one repair swap merging the two cycles.
ANALYSIS ONLY.
usage: python3 fool.py id W count
"""
import sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R7/run-signature-sources")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R6/mtf-window")
import blocks as B
from wincount import classes, prev_same, depth_pairs
from mw_fool import lf_of, cycle_ids, invert, rle1_ok, runs_of

rng = np.random.default_rng(11)


def window_table(L, W):
    st, ln = runs_of(L)
    by = L[st]
    r = len(st)
    v = (by.astype(np.uint32) << 20) | np.minimum(ln, (1 << 20) - 1).astype(np.uint32)
    nw = r - W + 1
    K = np.stack([v[j:j + nw] for j in range(W)], axis=1)
    prev = prev_same(classes(K))
    return st, ln, prev


def main(bid, W, want):
    b = B.load(bid)
    L1 = b.L.copy()
    n, p = b.n, b.p
    lf1 = b.lf()
    R = b.open_retained()
    st, ln, prev = window_table(L1, W)
    r = len(st)
    run_of = np.repeat(np.arange(r), ln)
    # certified pairs from the window ending at z's run, z retained
    rows = np.flatnonzero(R)
    jr = run_of[rows]
    i = jr - (W - 1)
    ok = (i >= 0) & (i < len(prev))
    ok[ok] &= prev[i[ok]] >= 0
    z = rows[ok]; ii = i[ok]
    zp = z - (st[ii] - st[prev[ii]])
    k, _, _ = depth_pairs(L1, lf1, R, z, zp)
    cand = np.flatnonzero(k >= 2)
    rng.shuffle(cand)
    made = 0
    tried = 0
    for c in cand.tolist():
        if made >= want or tried > 200:
            break
        tried += 1
        zz, zq, kk = int(z[c]), int(zp[c]), int(min(k[c], 64))
        iB = int(ii[c]); iA = int(prev[iB])
        y = int(lf1[zz]); yq = int(lf1[zq])
        # protected rows: windows A, B with one run of margin on each side, the source path, z, p
        prot = set()
        for i0 in (iA, iB):
            lo = st[max(i0 - 1, 0)]
            hi = st[min(i0 + W, r - 1)] + ln[min(i0 + W, r - 1)]
            prot.update(range(int(lo), int(hi)))
        x = zq
        for _ in range(kk + 1):
            prot.add(int(x)); x = lf1[x]
        prot.update([zz, p])
        # swap 1 at (y, y+1) or (y-1, y): y must sit at a run boundary
        for s in (y, y - 1):
            if s < 0 or s + 1 >= n or L1[s] == L1[s + 1] or s in prot or s + 1 in prot:
                continue
            L2 = L1.copy(); L2[s], L2[s + 1] = L2[s + 1], L2[s]
            lf2, _ = lf_of(L2)
            if np.count_nonzero(lf2 != lf1) != 2:
                continue
            cid, nc = cycle_ids(lf2)
            if nc != 2:
                continue
            js = np.flatnonzero(L2[:-1] != L2[1:])
            js = js[cid[js] != cid[js + 1]]
            good = None
            for j in js[rng.permutation(len(js))][:40].tolist():
                if j in prot or j + 1 in prot or abs(j - s) < 3:
                    continue
                L3 = L2.copy(); L3[j], L3[j + 1] = L3[j + 1], L3[j]
                lf3, _ = lf_of(L3)
                if cycle_ids(lf3)[1] != 1:
                    continue
                # same counts, protected rows unchanged, table pairing unchanged, LF(z) same row, byte changed
                pr = np.fromiter(prot, np.int64)
                if not np.array_equal(L3[pr], L1[pr]):
                    continue
                st3, ln3, prev3 = window_table(L3, W)
                run3 = np.repeat(np.arange(len(st3)), ln3)
                iB3 = run3[zz] - (W - 1)
                if iB3 < 0 or prev3[iB3] < 0 or st3[prev3[iB3]] != st[iA] or st3[iB3] != st[iB]:
                    continue
                if lf3[zz] != y or L3[y] == L1[y]:
                    continue
                k3, _, _ = depth_pairs(L3, lf3, retained_mask(L3, p), np.array([zz]), np.array([zq]))
                T3 = invert(L3, p)
                if not rle1_ok(T3):
                    continue
                good = (j, int(k3[0]))
                break
            if good:
                made += 1
                print(f"block {bid} W {W}: pair z={zz} z'={zq} (D={zz - zq}) depth L1={int(k[c])} -> L3={good[1]};"
                      f" swaps ({s},{s+1}) and ({good[0]},{good[0]+1}); L3 valid: 1 cycle, counts equal, RLE1 ok;"
                      f" windows A,B + source path ({kk+1} rows) unchanged; table still pairs B->A; LF(z)={y} unchanged,"
                      f" L1[LF z]={int(L1[y])} L3[LF z]={int(L3[y])}", flush=True)
                break
    print(f"block {bid} W {W}: built {made} fooling pairs from {tried} tried candidates (depth>=2 pairs: {len(cand)})")


def retained_mask(L, p):
    st, ln = runs_of(L)
    keep = np.repeat(ln <= 16, ln)
    keep[p] = True
    return keep


if __name__ == "__main__":
    main(int(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3]))
