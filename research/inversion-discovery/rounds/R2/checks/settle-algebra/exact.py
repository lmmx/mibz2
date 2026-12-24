"""Independent exactness check of R2 settle-algebra Construction W (checker; build-free, own code only).

Nothing here imports the candidate's crcalg/count/rle1_scan.  Own pieces:
  * CRC-32/BZIP2 by a byte table (MSB first, init/xorout all ones), GF(2)[x]/P arithmetic incl. x^-1;
  * RLE1 reference = a transcription of src/rle.rs::unrle_scalar (quartet test at every literal position,
    count byte 0..255, RunUnfinished when the count byte is missing);
  * Construction W as the candidate specifies it, DECODER-SIDE ONLY: per dictionary ENTRY (not per content)
    precompute (inert, C_raw, suffix state); kept = long (> LAM) and inert; the RLE1 scan treats kept words as
    black boxes (first <= 4 bytes scanned, then jump to the suffix state; demote on a count byte); tiles cut at
    visit boundaries once >= TILE written bytes; sub-tiles cut at every count byte; kept terms
    C_raw(W) x^(-8e); gap bytes in 16-B chunks ALIGNED ON THE WRITE ADDRESS with kept bytes masked to 0, hi/lo
    halves times x^(32-8e); unreduced XOR accumulation (bit-length asserted), one reduction per sub-tile, Horner
    over sub-tiles, run extensions and tiles; affine term at the end.
  * skip map exactly as specified: flips at the first and last fully covered chunk of each kept word plus the
    kept|kept seam fix, prefix-XOR; asserted equal to "chunk fully covered by kept bytes".
Inputs: (A) every origPtr of small BWT blocks (Open tour, LIMIT 1/2/4, words via the walk), (B) periodic
texts and the Q1 seam case, (C) adversarial word sequences with count bytes 0/1/255, tiny tiles, LAM 3..16.
usage: python3 exact.py [quick]
"""
from __future__ import annotations

import random
import sys
import time

POLY = 0x04C11DB7
PFULL = (1 << 32) | POLY
M32 = 0xFFFFFFFF
TAB = []
for _i in range(256):
    _c = _i << 24
    for _ in range(8):
        _c = ((_c << 1) ^ POLY) & M32 if _c & 0x80000000 else (_c << 1) & M32
    TAB.append(_c)


def crc_reg(reg: int, data: bytes) -> int:
    for b in data:
        reg = ((reg << 8) & M32) ^ TAB[((reg >> 24) ^ b) & 0xFF]
    return reg


def crc_bzip2(data: bytes) -> int:
    return crc_reg(M32, data) ^ M32


def gmul(a: int, b: int) -> int:
    r = 0
    while b:
        if b & 1:
            r ^= a
        a <<= 1
        b >>= 1
    return r


def gmod(a: int) -> int:
    while a.bit_length() > 32:
        a ^= PFULL << (a.bit_length() - 33)
    return a


def gmm(a, b):
    return gmod(gmul(a, b))


XINV = (1 << 31) | ((POLY ^ 1) >> 1)
assert gmm(2, XINV) == 1
_XP = {}


def xpow(k: int) -> int:
    v = _XP.get(k)
    if v is not None:
        return v
    base, e = (2, k) if k >= 0 else (XINV, -k)
    r = 1
    while e:
        if e & 1:
            r = gmm(r, base)
        base = gmm(base, base)
        e >>= 1
    _XP[k] = r
    return r


_KC = {}


def kconst(e: int) -> int:
    """K[e] = x^(32 - 8e) mod P via the two-level tables (x^32 * Bn[e & 255] * An[e >> 8]), cached"""
    v = _KC.get(e)
    if v is None:
        v = _KC[e] = gmm(gmm(xpow(32), xpow(-8 * (e & 255))), xpow(-2048 * (e >> 8))) if e >= 0 else xpow(32 - 8 * e)
    return v


class RunUnfinished(Exception):
    pass


def unrle_ref(T: bytes):
    """transcription of src/rle.rs::unrle_scalar; also returns frames (quartet start, extra)"""
    out = bytearray()
    frames = []
    i, n = 0, len(T)
    while i < n:
        c = T[i]
        if i + 3 < n and T[i + 1] == c and T[i + 2] == c and T[i + 3] == c:
            if i + 4 >= n:
                raise RunUnfinished
            extra = T[i + 4]
            out += bytes([c]) * (4 + extra)
            frames.append((i, extra))
            i += 5
        else:
            out.append(c)
            i += 1
    return bytes(out), frames


def inert(w: bytes) -> bool:
    return not any(w[i] == w[i + 1] == w[i + 2] == w[i + 3] for i in range(len(w) - 3))


def suffix_state(w: bytes):
    r = 1
    while r < len(w) and w[-1 - r] == w[-1]:
        r += 1
    return w[-1], r


def construction_w(visits, dic, LAM, TILE, chunk=True, stats=None):
    """visits: list of (entry id); dic: entry id -> word bytes (what seal holds).  Returns (crc, frames)
    or raises RunUnfinished.  Decoder-side only: no reference parse is consulted."""
    # ---- seal-time precompute, per ENTRY
    pre = {}
    for e, w in dic.items():
        if len(w) > LAM:
            ok = inert(w)
            pre[e] = (ok, crc_reg(0, w) if ok else None, suffix_state(w) if ok else None)
    # ---- spelling: write words, records for kept candidates
    words = [dic[e] for e in visits]
    starts = []
    pos = 0
    for w in words:
        starts.append(pos)
        pos += len(w)
    n = pos
    text = b"".join(words)
    cand = [e in pre and pre[e][0] for e in visits]
    # ---- RLE1 scan, kept words as black boxes (state: prev byte, run length, count due)
    frames, demoted = [], set()
    prev, run, pending = -1, 0, False
    scanned = 0

    def feed(j0, j1):
        nonlocal prev, run, pending, scanned
        hit = False
        for j in range(j0, j1):
            c = text[j]
            scanned += 1
            if pending:
                frames.append((j - 4, c))
                pending, prev, run = False, -1, 0
                hit = True
                continue
            run = run + 1 if c == prev else 1
            prev = c
            if run == 4:
                pending = True
        return hit

    for k, w in enumerate(words):
        a = starts[k]
        if cand[k]:
            if feed(a, a + min(4, len(w))):
                demoted.add(k)
                feed(a + min(4, len(w)), a + len(w))
            elif len(w) > 4:
                assert not pending, "pending after 4 bytes of an inert word"
                prev, run = pre[visits[k]][2]
        else:
            feed(a, a + len(w))
    if pending:
        raise RunUnfinished
    kept = [cand[k] and k not in demoted for k in range(len(words))]
    cb = {f[0] + 4: f[1] for f in frames}       # count byte position -> extra
    # ---- tiles at visit boundaries (written bytes), sub-tiles at count bytes
    block = 0
    post_total = 0
    k = 0
    nkept_terms = 0
    while k < len(words):
        k1 = k
        while k1 < len(words) and starts[k1] + len(words[k1]) - starts[k] < TILE:
            k1 += 1
        k1 = min(k1, len(words) - 1)
        ta, tb = starts[k], starts[k1] + len(words[k1])          # pre-RLE1 tile range
        addr0 = post_total                                        # write address of the tile start (post coords)
        cuts = sorted(j for j in cb if ta <= j < tb)
        bounds = [ta] + [j + 1 for j in cuts]
        ends = cuts + [tb]
        # bytes belonging to kept words in this tile
        keptmask = bytearray(tb - ta)
        kept_here = []
        for kk in range(k, k1 + 1):
            if kept[kk]:
                s, L = starts[kk], len(words[kk])
                keptmask[s - ta:s - ta + L] = b"\x01" * L
                kept_here.append(kk)
        if chunk:
            # skip map by flips (spelling time) vs ground truth, chunks aligned on write address
            def A(j):
                return addr0 + (j - ta)
            c0, c1 = A(ta) // 16, (A(tb) + 15) // 16
            flips = {}

            def flip(c):
                flips[c] = flips.get(c, 0) ^ 1
            prev_end = None
            for kk in kept_here:
                s, L = starts[kk], len(words[kk])
                f0, f1 = (A(s) + 15) // 16, A(s + L) // 16      # first full chunk, one past last full chunk
                if f0 < f1:
                    flip(f0)
                    flip(f1)
                if prev_end is not None and prev_end == s and A(s) % 16:   # kept|kept seam inside a chunk
                    sc = A(s) // 16
                    flip(sc)
                    flip(sc + 1)
                prev_end = s + L
            skip = set()
            acc = 0
            for c in range(min(flips, default=c0), max(flips, default=c0) + 1):
                acc ^= flips.get(c, 0)
                if acc:
                    skip.add(c)
            truth = set()
            for c in range(c0, c1):
                lo, hi = max(c * 16, A(ta)), min(c * 16 + 16, A(tb))
                if hi - lo == 16 and all(keptmask[x - addr0] for x in range(lo, hi)):
                    truth.add(c)
            if LAM >= 15:
                # words >= 16 B: a chunk holds bytes of at most two kept words, so flips + seam fix == truth
                assert skip == truth, ("skip map", sorted(skip ^ truth)[:5])
            else:
                # tiny test words (LAM < 15): the specified flip scheme does not apply (a chunk can hold 3+ kept
                # words or a kept|kept seam chunk need not be full); use the ground-truth skip set
                skip = truth
            if stats is not None:
                stats["skip_chunks"] = stats.get("skip_chunks", 0) + len(skip)
                stats["folded_chunks"] = stats.get("folded_chunks", 0) + (c1 - c0 - len(skip))
        tile = 0
        for si, (s0, s1) in enumerate(zip(bounds, ends)):
            # sub-tile [s0, s1): no count byte inside, post offsets == pre offsets relative to s0
            acc = 0
            for kk in kept_here:
                s, L = starts[kk], len(words[kk])
                if s0 <= s and s + L <= s1:
                    e = s + L - s0
                    C = pre[visits[kk]][1]
                    acc ^= gmul(gmul(C, xpow(-8 * (e & 255))), xpow(-2048 * (e >> 8)))   # Bn[e & 255] * An[e >> 8]
                    nkept_terms += 1
                else:
                    assert s + L <= s0 or s >= s1, "kept word straddles a sub-tile cut"
            if chunk:
                sa0 = addr0 + (s0 - ta)            # write address of s0 (bytes before any in-tile frame
                # are at their written address; after a frame the CRC uses pre coordinates: fold on the
                # pre-RLE1 bytes before the in-place expansion, addresses = written addresses)
                wa0, wa1 = addr0 + (s0 - ta), addr0 + (s1 - ta)
                for c in range(wa0 // 16, (wa1 + 15) // 16):
                    if c in skip:
                        continue
                    v = 0
                    for x in range(c * 16, c * 16 + 16):
                        j = ta + (x - addr0)
                        b = text[j] if (wa0 <= x < wa1 and not keptmask[j - ta]) else 0
                        v = (v << 8) | b
                    vh, vl = v >> 64, v & ((1 << 64) - 1)
                    eh = c * 16 + 8 - sa0
                    el = c * 16 + 16 - sa0
                    for vv, ee in ((vh, eh), (vl, el)):
                        if vv:
                            acc ^= gmul(vv, kconst(ee))
            else:
                j = s0
                while j < s1:
                    if keptmask[j - ta]:
                        j += 1
                        continue
                    j2 = j
                    while j2 < s1 and not keptmask[j2 - ta]:
                        j2 += 1
                    acc ^= gmul(crc_reg(0, text[j:j2]), xpow(-8 * (j2 - s0)))
                    j = j2
            assert acc.bit_length() <= 128
            sub = gmm(gmod(acc), xpow(8 * (s1 - s0)))
            tile = gmod(gmul(tile, xpow(8 * (s1 - s0))) ^ sub)
            if si < len(cuts):                       # run extension at the count byte
                q = cuts[si] - 4
                ext = bytes([text[q]]) * cb[cuts[si]]
                tile = gmod(gmul(tile, xpow(8 * len(ext))) ^ crc_reg(0, ext))
        Lpost = (tb - ta) - len(cuts) + sum(cb[j] for j in cuts)
        block = gmod(gmul(block, xpow(8 * Lpost)) ^ tile)
        post_total += Lpost
        k = k1 + 1
    crc = gmod(gmul(M32, xpow(8 * post_total)) ^ block) ^ M32
    if stats is not None:
        stats["kept"] = stats.get("kept", 0) + sum(kept)
        stats["demoted_count_byte"] = stats.get("demoted_count_byte", 0) + len(demoted)
        stats["terms"] = stats.get("terms", 0) + nkept_terms
        stats["scanned"] = stats.get("scanned", 0) + scanned
    return crc, frames, post_total


def compare(visits, dic, LAM, TILE, chunk, stats):
    text = b"".join(dic[e] for e in visits)
    try:
        out, fr = unrle_ref(text)
        ref = ("ok", crc_bzip2(out), fr, len(out))
    except RunUnfinished:
        ref = ("unfinished",)
    try:
        crc, fr2, N = construction_w(visits, dic, LAM, TILE, chunk, stats)
        got = ("ok", crc, fr2, N)
    except RunUnfinished:
        got = ("unfinished",)
    assert ref == got, (ref[:2], got[:2], LAM, TILE, visits[:10])
    stats["cases"] = stats.get("cases", 0) + 1
    stats[ref[0]] = stats.get(ref[0], 0) + 1


# ---------------------------------------------------------------- (A) BWT blocks, every origPtr, Open tour
def bwt_cyclic(T: bytes):
    n = len(T)
    rots = sorted(range(n), key=lambda i: T[i:] + T[:i])
    L = bytes(T[(i - 1) % n] for i in rots)
    return L


def open_tour_words(L: bytes, p: int, limit: int):
    """decoder's text from (L, p) by the walk, Open's retained rows (max L-runs <= limit, plus p), visit times
    in walk order, words between consecutive retained times; entry id = the retained row (a band-level key
    is coarser; per-row entries are the finest keying a decoder could use)."""
    n = len(L)
    order = sorted(range(n), key=lambda i: (L[i], i))       # stable: F row j <- L row order[j]
    psi = order
    F = bytes(L[i] for i in order)
    # times by walking from p (single cycle required; a short cycle is the shipped RetryFromRuns)
    time_of = [-1] * n
    x = p
    T = bytearray()
    for t in range(n):
        if time_of[x] != -1:
            return None                                       # short cycle: tour not applicable
        time_of[x] = t
        T.append(F[x])
        x = psi[x]
    if x != p:
        return None
    # maximal runs of L
    keep = [False] * n
    i = 0
    while i < n:
        j = i
        while j < n and L[j] == L[i]:
            j += 1
        if j - i <= limit:
            for q in range(i, j):
                keep[q] = True
        i = j
    keep[p] = True
    rows = sorted((time_of[r], r) for r in range(n) if keep[r])
    ts = [t for t, _ in rows] + [n]
    dic, visits = {}, []
    for k, (t, r) in enumerate(rows):
        dic[r] = bytes(T[t:ts[k + 1]])
        visits.append(r)
    assert b"".join(dic[r] for r in visits) == bytes(T)
    return visits, dic, bytes(T)


def run_A(rnd, stats, quick):
    nblocks = 60 if quick else 400
    for _ in range(nblocks):
        n = rnd.randrange(6, 26 if quick else 34)
        alpha = rnd.choice([b"ab", b"aab", b"abc", b"a\x00", b"a\xff\x01"])
        T0 = bytearray()
        while len(T0) < n:
            c = rnd.choice(alpha)
            T0 += bytes([c]) * rnd.choice([1, 1, 2, 3, 4, 4, 5, 6, 9])
        T0 = bytes(T0[:n])
        L = bwt_cyclic(T0)
        for p in range(n):
            for limit in (1, 2, 4):
                r = open_tour_words(L, p, limit)
                if r is None:
                    stats["A_short_cycle"] = stats.get("A_short_cycle", 0) + 1
                    continue
                visits, dic, T = r
                for LAM in (3, 4, 8):
                    for TILE in (1, 5, 12):
                        compare(visits, dic, LAM, TILE, True, stats)
                stats["A_pairs"] = stats.get("A_pairs", 0) + 1


# ---------------------------------------------------------------- (B) periodic texts / Q1 seam case
def run_B(rnd, stats):
    """periodic T = u^k: the Q1 contract replicates at the T level, so the settle sees u's word segmentation
    repeated k times (entries shared across copies) -- RLE1 frames may cross the u|u seams."""
    cases = [(b"aaxaa", 3), (b"aaaa", 5), (b"abaaa", 4), (b"aaaab", 6), (b"aa\x00aa", 7), (b"a" * 20 + b"b", 3)]
    for _ in range(300):
        u = bytes(rnd.choice(b"aab\x00") for _ in range(rnd.randrange(2, 24)))
        cases.append((u, rnd.randrange(2, 8)))
    for u, k in cases:
        for _ in range(3):
            cuts = sorted(set([0, len(u)] + [rnd.randrange(1, len(u)) for _ in range(rnd.randrange(0, 4))]))
            per = [u[cuts[i]:cuts[i + 1]] for i in range(len(cuts) - 1)]
            dic = {e: w for e, w in enumerate(per)}
            visits = list(range(len(per))) * k
            for LAM in (3, 4, 16):
                for TILE in (1, 4, 1000):
                    compare(visits, dic, LAM, TILE, True, stats)


# ---------------------------------------------------------------- (C) adversarial word sequences
def run_C(rnd, stats, quick):
    trials = 3000 if quick else 20000
    for _ in range(trials):
        alpha = rnd.choice([b"aab", b"ab", b"a\x00", b"a\xff", b"a\x01b"])
        dic = {}
        for e in range(rnd.randrange(2, 9)):
            L = rnd.choice([1, 2, 3, 4, 5, 6, 8, 17, 18, 20, 23, 33])
            w = bytearray()
            while len(w) < L:
                c = rnd.choice(alpha)
                w += bytes([c]) * rnd.choice([1, 1, 2, 3, 3])
            dic[e] = bytes(w[:L])
        visits = [rnd.randrange(len(dic)) for _ in range(rnd.randrange(1, 40))]
        LAM = rnd.choice([3, 4, 5, 8, 16])
        TILE = rnd.choice([1, 3, 7, 16, 40, 8192])
        compare(visits, dic, LAM, TILE, True, stats)


# ---------------------------------------------------------------- (D) LAM 16 kernel geometry: long inert words,
# kept|kept seams at every alignment, count bytes forced into kept words' first 4 bytes, tiny and 8 KiB tiles
def run_D(rnd, stats, quick):
    trials = 1500 if quick else 8000
    for _ in range(trials):
        alpha = rnd.choice([b"ab", b"a\x00", b"ab\xff", b"a\x01"])
        dic = {}
        ne = rnd.randrange(3, 10)
        for e in range(ne):
            kind = rnd.random()
            if kind < 0.55:                       # long, mostly inert: runs of <= 3
                L = rnd.randrange(17, 70)
                w = bytearray()
                while len(w) < L:
                    c = rnd.choice([x for x in alpha if not w or x != w[-1]])
                    w += bytes([c]) * rnd.choice([1, 2, 3])
                if rnd.random() < 0.15:           # sometimes non-inert
                    j = rnd.randrange(0, L - 4)
                    w[j:j + 4] = bytes([w[j]]) * 4
                w = bytes(w[:L])
            else:                                 # short words that complete quartets across seams
                w = rnd.choice([b"a", b"aa", b"aaa", b"aaaa", b"b", b"\x00", b"a\x00", bytes([rnd.choice(alpha)]) * rnd.randrange(1, 6)])
            dic[e] = w
        visits = [rnd.randrange(ne) for _ in range(rnd.randrange(1, 60))]
        TILE = rnd.choice([1, 17, 40, 64, 200, 8192])
        compare(visits, dic, 16, TILE, True, stats)


# ---------------------------------------------------------------- (E) captured blocks, LAM 16, 8 KiB tiles
def run_E(ids, stats):
    sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
    import blocks as BL
    for i in ids:
        b = BL.load(i)
        rows, t, lens = b.tour(b.open_retained(16))
        Tb = b.T.tobytes()
        dic, visits = {}, []
        for a, l in zip(t.tolist(), lens.tolist()):
            w = Tb[a:a + l]
            visits.append(dic.setdefault(w, len(dic)))
        dic = {v: k for k, v in dic.items()}
        st = {}
        crc, fr, N = construction_w(visits, dic, 16, 8192, True, st)
        assert crc == b.crc, (i, hex(crc), hex(b.crc))
        out, fr_ref = unrle_ref(Tb)
        assert fr == fr_ref and N == len(out)
        stats[i] = dict(crc=hex(crc), frames=len(fr), kept=st["kept"], skip_chunks=st["skip_chunks"])


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "blocks":
        t0 = time.time()
        st = {}
        run_E([int(x) for x in sys.argv[2:]], st)
        print(f"E captured blocks (construction W, chunk mode, LAM 16, 8 KiB tiles) == stored CRC: {st} ({time.time()-t0:.1f}s)")
        sys.exit(0)
    quick = len(sys.argv) > 1 and sys.argv[1] == "quick"
    rnd = random.Random(20261224)
    for nm, f in (("A every-origPtr BWT blocks", lambda s: run_A(rnd, s, quick)),
                  ("B periodic / Q1 seam", lambda s: run_B(rnd, s)),
                  ("C adversarial word sequences", lambda s: run_C(rnd, s, quick)),
                  ("D LAM-16 kernel geometry (flip skip map asserted)", lambda s: run_D(rnd, s, quick))):
        t0 = time.time()
        st = {}
        f(st)
        print(f"{nm}: ALL MATCH  {st}  ({time.time()-t0:.1f}s)", flush=True)
