"""Independent runs-only replay of P8 band discovery, with and without row-order prefix reuse.

Checker for R3 post-p8-residual. Written from the definitions (BRIEF s1, principal notes P8), not from the
candidate's scripts. Inputs are ONLY the L column (as runs) and the primary row p; no sa / isa / T.

Definitions
  runs: maximal L runs (start s, width w, byte c); a run head is its first row (row 0 is a head).
  R (retained): rows of runs with w <= LIMIT, plus p.  A thick run containing p is split at p.
  LF(run start) = C[c] + #c before s ; psi(y) = s + (y - LF(s)) on the F image of a run (rigid).
  F-pieces (F order): (a) strip pieces = LF images of thick run segments (thick runs split at p);
                      (b) LFR blocks = maximal F-contiguous runs of LF(R) rows inside one bucket.
  Band at x in R: path y_0 = x, y_{j+1} = psi(y_j) while y_j is in a strip piece; w = 1 + #strip lookups.
     height dr = min(comp_end(x) - x, min_j (strip_piece_end(y_j) - y_j), lfr_block_end(y_{w-1}) - y_{w-1});
     successor I-start = rank of y_{w-1} among LF(R) rows of its bucket; succ(x + k) = Q_a[I + k].
  Prefix reuse (candidate's mechanism): cache of the previous band B (last row xl = x0 + dr_B):
     P_i = y_i + dr_B, mu_i = (strip_piece_end(y_{i-1}) - y_{i-1}) - dr_B, i = 1..w_B-1.
     next band at x', g = x' - xl: j* = first i with mu_i < g (else w_B); r = j* - 1;
     y'_i = P_i + g and margins mu_i - g for i <= r; own simulation from y'_r.
  Optional terminal reuse (variant T, as in the principal's native simulate_pr): if r = w_B - 1 and the cached
     terminal LFR margin - g >= 0, the band ends at the same step with successor I + g and no lookup at all.
"""
from __future__ import annotations

import bisect
import numpy as np


class Col:
    """F-piece table and retained structure from (L, p, LIMIT) only."""

    def __init__(self, L, p, limit):
        L = np.asarray(L, dtype=np.int64)
        n = len(L)
        self.n, self.p, self.limit = n, int(p), limit
        head = np.ones(n, bool)
        head[1:] = L[1:] != L[:-1]
        st = np.flatnonzero(head)
        ln = np.diff(np.append(st, n))
        ch = L[st]
        cnt = np.bincount(L, minlength=256)
        C = np.concatenate(([0], np.cumsum(cnt)))[:256]
        # LF image start of each run: C[c] + occurrences of c in earlier runs
        order = np.lexsort((st, ch))
        lo = ln[order]
        cum = np.cumsum(lo) - lo                      # global cumulative in (char, row) order == C[c] + occ before
        img = np.empty(len(st), np.int64)
        img[order] = cum
        thin = ln <= limit
        R = np.repeat(thin, ln)
        R[self.p] = True
        self.R = R
        self.L = L
        # --- strip pieces: thick run segments, split at p
        pieces = []        # (fstart, fend_incl, kind, data)   kind 0 strip: data = (Lstart, byte); kind 1 lfr
        lfr_rows = []      # (frow_start, length, byte, Lstart) per LF(R) element (thin run or p)
        p_ = self.p
        for k in range(len(st)):
            s, w, c, f = int(st[k]), int(ln[k]), int(ch[k]), int(img[k])
            if thin[k]:
                lfr_rows.append((f, w, c, s))
            else:
                if s <= p_ < s + w:
                    o = p_ - s
                    if o > 0:
                        pieces.append((f, f + o - 1, 0, (s, c)))
                    lfr_rows.append((f + o, 1, c, p_))
                    if o < w - 1:
                        pieces.append((f + o + 1, f + w - 1, 0, (p_ + 1, c)))
                else:
                    pieces.append((f, f + w - 1, 0, (s, c)))
        # --- LFR blocks: merge F-contiguous LF(R) elements of the same byte
        lfr_rows.sort()
        # I-rank: rank among LF(R) rows of the same bucket, in F order == rank among retained rows of that byte in L order
        Q = {}
        Ibase = {}
        for (f, w, c, s) in sorted(lfr_rows, key=lambda t: (t[2], t[3])):   # by byte, then L row
            q = Q.setdefault(c, [])
            Ibase[(f, c)] = len(q)
            q.extend(range(s, s + w))
        self.Q = Q
        blocks = []
        for (f, w, c, s) in lfr_rows:
            if blocks and blocks[-1][2] == c and blocks[-1][1] + 1 == f:
                b = blocks[-1]
                blocks[-1] = (b[0], f + w - 1, c, b[3])
            else:
                blocks.append((f, f + w - 1, c, Ibase[(f, c)]))
        for (f0, f1, c, ib) in blocks:
            pieces.append((f0, f1, 1, (c, ib)))
        pieces.sort()
        # sanity: pieces tile [0, n)
        pos = 0
        for (f0, f1, kind, d) in pieces:
            assert f0 == pos, (f0, pos)
            pos = f1 + 1
        assert pos == n
        self.pieces = pieces
        self.pstart = [q[0] for q in pieces]
        # R components
        Ri = np.flatnonzero(R)
        if len(Ri):
            brk = np.flatnonzero(np.diff(Ri) > 1)
            cs = np.concatenate(([Ri[0]], Ri[brk + 1]))
            ce = np.concatenate((Ri[brk], [Ri[-1]]))
        else:
            cs = ce = np.zeros(0, np.int64)
        self.comps = list(zip(cs.tolist(), ce.tolist()))
        self.stats = dict(runs=len(st), thick=int((~thin).sum()), strip_pieces=sum(1 for q in pieces if q[2] == 0),
                          lfr_blocks=len(blocks), pieces=len(pieces), m=int(R.sum()))

    def piece(self, y):
        return bisect.bisect_right(self.pstart, y) - 1


def simulate(col: Col, reuse=False, term_reuse=False, seg_starts=None, per_band=False):
    """Return (bands, counters). bands: list of (x, dr, word(bytes), byte_a, Istart).
    reuse: candidate's prefix reuse over strip steps. term_reuse: also reuse the terminal LFR lookup when the whole
    cached path is reused (principal's native variant). seg_starts: sorted rows where a new lane segment begins
    (cache dropped at the first band starting at or after each)."""
    pieces = col.pieces
    pstart = col.pstart
    bands = []
    ctr = dict(bands=0, steps=0, own=0, reused=0, lookups=0, bands_reuse=0, bands_full=0, term_reused=0,
               scan_entries=0, adj_reused=0, gap_reused=0, cache_new=0, cache_shift=0, word_bytes=0,
               reuse_r_hist={}, fresh_lane=0)
    pb = [] if per_band else None
    cP, cMU, cBY = [], [], []
    c_last = None          # last row xl of the cached band
    c_w = 0                # cached band's word length
    c_term = None          # (terminal margin rel. to xl, byte, successor I-start of xl)
    segs = list(seg_starts) if seg_starts else []
    si = 0
    for (cs, ce) in col.comps:
        x = cs
        while x <= ce:
            while si < len(segs) and x >= segs[si]:
                cP, cMU, cBY, c_last, c_w, c_term = [], [], [], None, 0, None
                si += 1
                ctr['fresh_lane'] += 1
            lk0 = ctr['lookups']
            word = []
            margins = []               # margins at steps i = 1.. (relative to this band's first row x)
            path = [x]
            dmin = ce - x
            r = 0
            done = False
            tmargin = None
            I = None
            a = None
            if reuse and c_last is not None:
                g = x - c_last
                jstar = c_w
                scanned = 0
                for i in range(1, c_w):
                    scanned += 1
                    if cMU[i - 1] < g:
                        jstar = i
                        break
                r = jstar - 1
                ctr['scan_entries'] += scanned
                h = ctr['reuse_r_hist']
                key = 'full' if (r == c_w - 1 and c_w > 1) else ('0' if r == 0 else 'part')
                h[key] = h.get(key, 0) + 1
                if r > 0:
                    ctr['bands_reuse'] += 1
                    ctr['reused'] += r
                    ctr['adj_reused' if g == 1 else 'gap_reused'] += r
                    word = list(cBY[:r])
                    for i in range(1, r + 1):
                        margins.append(cMU[i - 1] - g)
                        path.append(cP[i - 1] + g)
                        dmin = min(dmin, cMU[i - 1] - g)
                    if r == c_w - 1:
                        ctr['bands_full'] += 1
                if term_reuse and r == c_w - 1 and c_term is not None:
                    ctr['scan_entries'] += 1
                    if c_term[0] - g >= 0:
                        ctr['term_reused'] += 1
                        tmargin = c_term[0] - g
                        dmin = min(dmin, tmargin)
                        a = c_term[1]
                        word.append(a)
                        I = c_term[2] + g
                        done = True
            y = path[-1]
            if not done:
                while True:
                    ctr['lookups'] += 1
                    k = bisect.bisect_right(pstart, y) - 1
                    f0, f1, kind, d = pieces[k]
                    if kind == 1:
                        a, ib = d
                        word.append(a)
                        I = ib + (y - f0)
                        tmargin = f1 - y
                        dmin = min(dmin, tmargin)
                        break
                    s, c = d
                    word.append(c)
                    mg = f1 - y
                    dmin = min(dmin, mg)
                    margins.append(mg)
                    y = s + (y - f0)
                    path.append(y)
                    ctr['own'] += 1
            w = len(word)
            ctr['steps'] += w - 1
            ctr['bands'] += 1
            ctr['word_bytes'] += w
            bands.append((x, dmin, bytes(word), a, I))
            if pb is not None:
                pb.append((x, w, r, ctr['lookups'] - lk0, int(done)))
            xl = x + dmin
            if reuse:
                cP = [path[i] + dmin for i in range(1, w)]
                cMU = [margins[i - 1] - dmin for i in range(1, w)]
                cBY = list(word[:w - 1])
                ctr['cache_new'] += (w - 1) - r
                ctr['cache_shift'] += r
                c_last = xl
                c_w = w
                c_term = (tmargin - dmin, a, I + dmin)
            x = xl + 1
    if pb is not None:
        ctr['per_band'] = pb
    return bands, ctr


def chase_output(col: Col, bands, nbytes=None):
    """Open-shaped downstream: per retained row its word and successor (Q_a[I + k]); chase from p."""
    n = col.n
    nb = n if nbytes is None else nbytes
    word_of = {}
    succ_of = {}
    for (x, dr, word, a, I) in bands:
        q = col.Q[a]
        for k in range(dr + 1):
            word_of[x + k] = word
            succ_of[x + k] = q[I + k]
    out = bytearray()
    x = col.p
    while len(out) < nb:
        out += word_of[x]
        x = succ_of[x]
    return bytes(out[:nb])


def brute_bands(L, p, limit):
    """Oracle reference: bands as maximal row-adjacent retained pairs with equal word and Q-consecutive successors
    whose paths co-travel rigidly (psi^i(x+1) = psi^i(x) + 1 for i < w); built from psi directly."""
    L = np.asarray(L, np.int64)
    n = len(L)
    psi = np.argsort(L, kind='stable')
    F = np.sort(L, kind='stable')
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    R = np.repeat(ln <= limit, ln)
    R[p] = True
    info = {}
    for x in np.flatnonzero(R).tolist():
        y = x
        path = [x]
        word = [int(F[x])]
        y = int(psi[y])
        while not R[y]:
            path.append(y)
            word.append(int(F[y]))
            y = int(psi[y])
        info[x] = (path, bytes(word), y)
    # Q-order successor ranks
    Qrank = {}
    for c in range(256):
        rows = [i for i in np.flatnonzero(R).tolist() if L[i] == c]
        for k, i in enumerate(rows):
            Qrank[i] = (c, k)
    bands = []
    rows = np.flatnonzero(R).tolist()
    cur = None
    for x in rows:
        if cur is not None and x == cur[-1] + 1:
            pa, wa, sa_ = info[cur[-1]]
            pb, wb, sb = info[x]
            ok = (wa == wb and Qrank[sb][0] == Qrank[sa_][0] and Qrank[sb][1] == Qrank[sa_][1] + 1 and
                  all(pb[i] == pa[i] + 1 for i in range(len(pa))))
            if ok:
                cur.append(x)
                continue
        if cur is not None:
            bands.append(cur)
        cur = [x]
    if cur is not None:
        bands.append(cur)
    out = []
    for b in bands:
        path, word, s = info[b[0]]
        c, k = Qrank[s]
        out.append((b[0], len(b) - 1, word, c, k))
    return out
