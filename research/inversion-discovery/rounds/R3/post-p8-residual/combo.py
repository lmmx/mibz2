"""Does row-order prefix reuse compose with rigid-chain precomposition (forward-band-sim's variant)?
My own (independent, approximate) fragment model, oracles sa/isa for counting only:
  F-pieces: LF images of L-runs; consecutive images of thin same-char runs merge (maximal LF(R) blocks).
  fragment(y) = L-run(y) ∩ F-piece(y);  ST(y) ("single target") = piece(y) is a single-run image and
  psi(fragment(y)) lies inside one F-piece (so psi∘psi is rigid on the fragment; precomposable).
Lookups (dependent piece acquisitions) per band, steps j = 0..w-2 (from y_j to y_{j+1}):
  plain P8: w-1;  chain-compressed: 1 + #{j in 1..w-2 : not ST(y_{j-1})}  (if w >= 2);
  prefix reuse r (verify_prefix.py rule): own steps j = r..w-2: lookups 1 + #{j in r+1..w-2 : not ST(y'_{j-1})}."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

def run(bid, limit=16):
    b = B.load(bid); n = b.n
    sa = b.sa.astype(np.int64); isa = b.isa(); L = b.L; p = int(b.p)
    st, ln, ch = b.runs(); st = np.asarray(st, np.int64); ln = np.asarray(ln, np.int64); ch = np.asarray(ch)
    nr = len(st)
    R = b.open_retained(limit)
    rowsR = np.flatnonzero(R); m = len(rowsR)
    tR = sa[rowsR]; pos = np.sort(tR)
    k = np.searchsorted(pos, tR, side='right')
    nxt = np.where(k < m, pos[np.minimum(k, m - 1)], pos[0] + n)
    w = nxt - tR
    head = np.zeros(n, bool); head[st] = True
    Ht = head[isa].astype(np.int64)
    CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))
    F = np.sort(L, kind='stable')
    # ---- F-pieces
    thin = ln <= limit
    order = np.lexsort((st, ch))                       # runs by (char, row)
    lo_sorted = ln[order]
    cum = np.cumsum(lo_sorted) - lo_sorted             # F-space image start (C[c] + occ before) since sorted by char
    img = np.empty(nr, np.int64); img[order] = cum
    prev_same = np.full(nr, -1, np.int64)
    same_char_prev = np.concatenate(([False], ch[order][1:] == ch[order][:-1]))
    prev_same[order[1:]] = np.where(same_char_prev[1:], order[:-1], -1)
    merged = (prev_same >= 0) & thin & np.where(prev_same >= 0, thin[np.maximum(prev_same, 0)], False)
    PB = np.zeros(n + 1, bool); PB[img[~merged]] = True; PB[n] = True
    pid = np.cumsum(PB[:n]) - 1
    pstarts = np.flatnonzero(PB[:n]); pends = np.append(pstarts[1:], n) - 1
    nruns_in_piece = np.bincount(np.searchsorted(pstarts, img, side='right') - 1, minlength=len(pstarts))
    single_run_piece = nruns_in_piece == 1
    rid = np.repeat(np.arange(nr), ln)
    rs = st[rid]; re = rs + ln[rid] - 1
    flo = np.maximum(rs, pstarts[pid]); fhi = np.minimum(re, pends[pid])
    psi_lo = isa[(sa[flo] + 1) % n]
    img_hi = psi_lo + (fhi - flo)
    cPB = np.concatenate(([0], np.cumsum(PB[:n].astype(np.int64))))
    ok_img = img_hi < n
    nb_in = cPB[np.minimum(img_hi, n - 1) + 1] - cPB[psi_lo + 1]
    ST = single_run_piece[pid] & ok_img & (nb_in == 0)
    # ---- bands (as verify_prefix.py)
    a, a2 = rowsR[:-1], rowsR[1:]
    same = (a2 == a + 1) & (w[:-1] == w[1:]) & ((CH[tR[1:] + w[1:]] - CH[tR[1:] + 1]) == 0) & (F[a] == F[a2])
    bst = np.flatnonzero(np.concatenate(([True], ~same)))
    bend = np.append(bst[1:], m) - 1
    x0 = rowsR[bst]; wB = w[bst]; nb = len(bst)
    xl = rowsR[bend[:-1]]; xp = x0[1:]; g = xp - xl; wn = wB[1:]; wprev = wB[:-1]
    tl = sa[xl]
    HR = np.concatenate(([0], np.cumsum(head.astype(np.int64))))
    cap = np.minimum(wn - 1, wprev - 1)
    r = np.zeros(nb, np.int64)
    rr = np.zeros(len(xp), np.int64)
    active = np.flatnonzero(cap > 0); i = 1
    while len(active):
        P = isa[(tl[active] + i) % n]; hi = P + g[active]
        bad = (hi >= n); hic = np.minimum(hi, n - 1)
        bad |= (HR[hic + 1] - HR[P + 1]) > 0
        bad |= (p > P) & (p <= hic)
        good = active[~bad]; rr[good] = i
        active = good[i < cap[good]]; i += 1
    r[1:] = rr
    # ---- per-step ST along each band path: rows y_j, j = 0..w-2 (lookup sites)
    t0 = sa[x0]
    cnt = np.maximum(wB - 1, 0)
    idx = np.repeat(np.arange(nb), cnt)
    j = np.arange(cnt.sum()) - np.repeat(np.cumsum(cnt) - cnt, cnt)        # j = 0..w-2
    y = isa[(t0[idx] + j) % n]
    stj = ST[y]
    # lookup needed at site j: j == 0 or not ST(y_{j-1})
    prevST = np.concatenate(([False], stj[:-1])); prevST[j == 0] = False
    need_cc = ~prevST
    steps = int(cnt.sum()); cc = int(need_cc.sum())
    # with prefix reuse: sites j >= r_b ; lookup at j == r_b always, else need_cc
    own = j >= r[idx]
    need_reuse_cc = own & ((j == r[idx]) | need_cc)
    need_reuse = own
    rig = float(stj[j >= 1].mean()) if (j >= 1).any() else 0.0
    return dict(block=bid, n=int(n), m=int(m), bands=int(nb), steps=steps, chain_cc=cc, reuse=int(need_reuse.sum()),
                reuse_cc=int(need_reuse_cc.sum()), rigid_frac=rig, pieces=int(len(pstarts)),
                ratio_cc=cc / steps, ratio_reuse=int(need_reuse.sum()) / steps, ratio_both=int(need_reuse_cc.sum()) / steps)

if __name__ == '__main__':
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
