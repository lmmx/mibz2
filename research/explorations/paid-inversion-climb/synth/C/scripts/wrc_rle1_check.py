#!/usr/bin/env python3
"""wrc_rle1_check.py (climb b, seed-sys-wire-run-contract): end-to-end RLE1 exactness of the contracted links.

A Python port of the shipped `interval_rle::edited_length` (src/open/interval_rle.rs:154-710 at 10ffe9de12b6:
single-hop J(a,1) -> J(a,2) -> J(a,3) searches, AA-band, suffix-band and interior-band hit emission, guards A
and B, count-only dictionary edits) is run twice on every capture block:

  * on the shipped links (bands_census.shipped bands, AA bands collected as wire_fwd_flatq / wire_fwd_edges_aa
    do, from edges[dst] and edges[dst+span-1] after the fill);
  * on the K=1 contracted links of wrc_census.contract(..., excl="refined"), with the two record changes the
    body makes in wiring: an AA record and a max_j 2-3 suffix record cover only the band's J(a,1)-target
    sub-range (whose targets are never pulled), quartet-ending (max_j = 4) suffix bands are not contracted.

After the edits the tour is chased from the mark and the edited words are concatenated; the result must equal
the block's true output (RLE1-decoded text, CRC-checked by derive.py). It also checks that both runs make the
same accept/decline decision and the same count-byte text positions.

    python3 wrc_rle1_check.py          # 16 blocks, K = 1
    python3 wrc_rle1_check.py 3        # K = 3 chains
"""
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from wrc_census import decoder_rows, rank_table, blocks, load, shipped  # noqa: E402
import wrc_census as W  # noqa: E402
from derive import unrle1  # noqa: E402

sys.path.insert(0, str(HERE.parents[2] / "captures"))


class Links:
    """edges[d] = (code, next); dictionary code -> word."""

    def __init__(self, m, n, mark):
        self.m, self.n, self.mark = m, n, mark
        self.code = np.zeros(m, np.int64)
        self.nxt = np.zeros(m, np.int64)
        self.words = {i: bytes([i]) for i in range(256)}
        self.by_word = {}

    def code_for(self, w):
        if len(w) == 1:
            return w[0]
        c = self.by_word.get(w)
        if c is None:
            c = 256 + len(self.by_word)
            self.by_word[w] = c
            self.words[c] = w
        return c

    def word(self, c):
        return self.words[c]


def build(R, bands, contracted, cur_w=None, cur_n=None):
    L = Links(R["m"], R["n"], R["mark"])
    for d in range(R["m"]):
        if contracted:
            L.code[d] = L.code_for(cur_w[d])
            L.nxt[d] = cur_n[d]
        else:
            L.code[d] = L.code_for(R["word"][d])
            L.nxt[d] = R["tgt"][d]
    return L


def meta(R, bands, L, contracted):
    """ret_start, AA records (per byte, band order), suffix and interior records."""
    F, tgt = R["F"], R["tgt"]
    lo1 = np.searchsorted(F, np.arange(257), "left")
    ret_start = lo1  # ret_start[a] = first d with F >= a
    aa = [[] for _ in range(256)]
    suffix, interior = [], []
    k0 = 0
    for (kend, dst, wd) in bands:
        span = kend - k0
        wd = bytes(wd)
        a = wd[-1]
        r0, r1 = ret_start[a], ret_start[a + 1]
        ts = tgt[dst:dst + span]
        if span and r0 < r1:
            if not contracted:
                yf, yl = int(L.nxt[dst]), int(L.nxt[dst + span - 1])
                if yl >= r0 and yf < r1:
                    aa[a].append((dst, span, yf, yl))
            else:
                inj = np.flatnonzero((ts >= r0) & (ts < r1))
                if len(inj):
                    i0, i1 = int(inj[0]), int(inj[-1]) + 1
                    assert (L.nxt[dst + i0:dst + i1] == ts[i0:i1]).all(), "AA sub-range must stay unpulled"
                    aa[a].append((dst + i0, i1 - i0, int(ts[i0]), int(ts[i1 - 1])))
        # seal-time records (out_scratch_flat.rs:741-859)
        wlen = len(wd) - 1
        if wlen >= 1 and wd[-2] == a:
            mj = 2
            if wlen >= 2 and wd[-3] == a:
                mj = 3
                if wlen >= 3 and wd[-4] == a:
                    mj = 4
            if len(wd) > 16:   # LONG: scan_long_word_flags suff (trailing run, capped at 4)
                run = 1
                while run < 4 and wd[-1 - run] == a:
                    run += 1
                mj = run
            if mj >= 2:
                if contracted and mj <= 3:
                    inj = np.flatnonzero((ts >= ret_start[a]) & (ts < ret_start[a + 1]))
                    if len(inj):
                        i0, i1 = int(inj[0]), int(inj[-1]) + 1
                        assert (L.nxt[dst + i0:dst + i1] == ts[i0:i1]).all()
                        suffix.append((dst + i0, i1 - i0, a, mj))
                else:
                    if contracted:
                        assert (L.nxt[dst:dst + span] == ts).all(), "max_j 4 suffix bands stay unpulled"
                    suffix.append((dst, span, a, mj))
        if len(wd) >= 5:
            w = wd
            has = any(w[i] == w[i + 1] == w[i + 2] == w[i + 3] for i in range(len(w) - 4))
            if has:
                interior.append((dst, span, L.code_for(wd)))
        k0 = kend
    return ret_start, aa, suffix, interior


def edited_length(R, L, ret_start, aa, suffix, interior):
    m, n, mark = L.m, L.n, L.mark
    code, nxt = L.code, L.nxt

    def cmp2(r, a, lo1, hi1):
        c = int(code[r])
        if c < 256:
            y = int(nxt[r])
            return -1 if y < lo1 else (1 if y >= hi1 else 0)
        return L.word(c)[1] - a

    def cmp3(r, a, lo1, hi1, lo2, hi2):
        c = int(code[r])
        if c < 256:
            y = int(nxt[r])
            return -1 if y < lo2 else (1 if y >= hi2 else 0)
        w = L.word(c)
        if len(w) == 2:
            y = int(nxt[r])
            return -1 if y < lo1 else (1 if y >= hi1 else 0)
        return w[2] - a

    def locate(x, off, letter):
        while True:
            ln = len(L.word(int(code[x])))
            if off < ln:
                return (x, off, letter)
            off -= ln
            x = int(nxt[x])

    def next_eq(x, off, target, cnt):
        while cnt > 0:
            w = L.word(int(code[x]))
            if off >= len(w):
                off -= len(w)
                x = int(nxt[x])
                continue
            take = min(cnt, len(w) - off)
            if any(b != target for b in w[off:off + take]):
                return False
            cnt -= take
            off = 0
            x = int(nxt[x])
        return True

    hits = []

    def emit(dst, span, lo, hi, rem, a):
        if span == 0:
            return
        sl = nxt[dst:dst + span]
        if int(sl[-1]) < lo or int(sl[0]) >= hi:
            return
        if int(sl[0]) >= lo:
            i = 0
        else:
            lo_i, hi_i = 1, span
            while lo_i < hi_i:
                mid = (lo_i + hi_i) >> 1
                if int(sl[mid]) < lo:
                    lo_i = mid + 1
                else:
                    hi_i = mid
            i = lo_i
        while i < span and len(hits) < 4096:
            y = int(sl[i])
            if y >= hi:
                break
            hits.append(locate(y, rem, a))
            i += 1

    j2 = [(0, 0)] * 256
    for a in range(256):
        if not aa[a]:
            continue
        lo1, hi1 = int(ret_start[a]), int(ret_start[a + 1])
        l, h = lo1, hi1
        while l < h:
            mid = (l + h) >> 1
            if cmp2(mid, a, lo1, hi1) < 0:
                l = mid + 1
            else:
                h = mid
        lo2 = l
        h = hi1
        while l < h:
            mid = (l + h) >> 1
            if cmp2(mid, a, lo1, hi1) <= 0:
                l = mid + 1
            else:
                h = mid
        hi2 = l
        j2[a] = (lo2, hi2)
        if lo2 == hi2:
            continue
        if aa[a][-1][3] < lo2 or aa[a][0][2] >= hi2:
            continue
        l, h = lo2, hi2
        while l < h:
            mid = (l + h) >> 1
            if cmp3(mid, a, lo1, hi1, lo2, hi2) < 0:
                l = mid + 1
            else:
                h = mid
        lo3 = l
        h = hi2
        while l < h:
            mid = (l + h) >> 1
            if cmp3(mid, a, lo1, hi1, lo2, hi2) <= 0:
                l = mid + 1
            else:
                h = mid
        hi3 = l
        if lo3 == hi3:
            continue
        bl, bh = 0, len(aa[a])
        while bl < bh:
            mid = (bl + bh) >> 1
            if aa[a][mid][3] < lo3:
                bl = mid + 1
            else:
                bh = mid
        while bl < len(aa[a]) and aa[a][bl][2] < hi3:
            dst, span, _yf, _yl = aa[a][bl]
            emit(dst, span, lo3, hi3, 3, a)
            bl += 1
    for (dst, span, a, mj) in suffix:
        lo2, hi2 = j2[a]
        if lo2 < hi2:
            emit(dst, span, lo2, hi2, 2, a)
        if mj >= 3:
            lo1, hi1 = int(ret_start[a]), int(ret_start[a + 1])
            if lo1 < hi1:
                emit(dst, span, lo1, hi1, 1, a)
            if mj >= 4:
                for row in range(dst, dst + span):
                    if len(hits) >= 4096:
                        return None, "4096"
                    hits.append(locate(int(nxt[row]), 0, a))
    for (dst, span, c) in interior:
        w = L.word(c)
        i, end = 0, len(w) - 4
        while i < end:
            ch = w[i]
            if w[i + 1] == ch and w[i + 2] == ch and w[i + 3] == ch:
                for row in range(dst, dst + span):
                    if len(hits) >= 4096:
                        return None, "4096"
                    hits.append((row, i + 4, ch))
                i += 5
            else:
                i += 1
    if len(hits) >= 4096:
        return None, "4096"
    hits.sort()
    keys = {(h[0], h[1]) for h in hits}
    if hits:
        for j in range(4):
            p = locate(mark, j, 0)
            if (p[0], p[1]) in keys:
                return None, "guardA"
    prev = None
    for h in hits:
        if (h[0], h[1]) == prev:
            return None, "guardB-dup"
        prev = (h[0], h[1])
        w = L.word(int(code[h[0]]))
        c = w[h[1]]
        if c == h[2]:
            return None, "guardB-letter"
        if next_eq(h[0], h[1] + 1, c, 3):
            return None, "guardB-nextdoor"
    # edits
    edits = {}
    i = 0
    while i < len(hits):
        x = hits[i][0]
        w = L.word(int(code[x]))
        buf = bytearray()
        prevp = 0
        while i < len(hits) and hits[i][0] == x:
            _row, p, letter = hits[i]
            buf += w[prevp:p]
            buf += bytes([letter]) * w[p]
            prevp = p + 1
            i += 1
        buf += w[prevp:]
        edits[x] = bytes(buf)
    return (hits, edits), None


def tour_positions(L):
    pos = {}
    x, at = L.mark, 0
    while True:
        pos[x] = at
        at += len(L.word(int(L.code[x])))
        x = int(L.nxt[x])
        if x == L.mark:
            break
    return pos


def spell(L, edits):
    out = []
    x = L.mark
    while True:
        out.append(edits.get(x, L.word(int(L.code[x]))))
        x = int(L.nxt[x])
        if x == L.mark:
            break
    return b"".join(out)


def main():
    K = int(sys.argv[1]) if len(sys.argv) > 1 else 1
    rk = rank_table()
    allok = True
    tot = dict(blocks=0, hits_orig=0, hits_contr=0, same=0, decl=0)
    for b in blocks():
        B = load(b)
        R = decoder_rows(B)
        bands = shipped(B)["bands"]
        truth = unrle1(R["text"])
        res = {}
        for contracted in (False, True):
            if contracted:
                cur_w, cur_n, dead, _c, _mw = W.contract(R, bands, rk, K, excl="refined")
                L = build(R, bands, True, cur_w, cur_n)
            else:
                L = build(R, bands, False)
            rs, aa, suffix, interior = meta(R, bands, L, contracted)
            out, why = edited_length(R, L, rs, aa, suffix, interior)
            if out is None:
                res[contracted] = (why, None, None)
                continue
            hits, edits = out
            pos = tour_positions(L)
            hp = sorted(pos[h[0]] + h[1] for h in hits)
            s = spell(L, edits)
            res[contracted] = (None, hp, s == truth)
        (w0, hp0, ok0), (w1, hp1, ok1) = res[False], res[True]
        same = (w0 == w1) and (hp0 == hp1)
        ok = same and (w0 is not None or (ok0 and ok1))
        allok &= ok
        tot["blocks"] += 1
        tot["same"] += int(same)
        tot["decl"] += int(w0 is not None)
        tot["hits_orig"] += len(hp0 or [])
        tot["hits_contr"] += len(hp1 or [])
        print(f"{b[0]}-b{b[1]} decline_orig={w0} decline_contr={w1} hits={len(hp0 or [])}/{len(hp1 or [])} "
              f"same_positions={same} output_orig_ok={ok0} output_contr_ok={ok1}", flush=True)
    print(f"TOTAL K={K}", " ".join(f"{k}={v}" for k, v in tot.items()), f"all_ok={allok}")


if __name__ == "__main__":
    main()
