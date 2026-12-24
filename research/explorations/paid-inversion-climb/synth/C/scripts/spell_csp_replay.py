#!/usr/bin/env python3
"""spell_csp_replay.py: byte-level reference of class-split page spelling (CSP) and its exactness check.

Build-free (Python 3 + numpy). It replays, at byte level, exactly the writes CSP issues and checks the final
output against the true spelling:

  * on the 16 shared captures (../../../captures/load.py): words in tour order, pages of 256 codes inside the
    96 retained-rank segments (as in spell_csp_census.py), the block's output buffer of length n, with the
    production rule that each 32 KiB CRC tile must be final when it is folded;
  * on a bounded exhaustive domain: every sequence of K <= 4 codes over 17 lengths (0, 1, 2, 15, 16, 17, 31,
    32, 33, 48, 63, 64, 65, 127, 128, 129, 300) at four start offsets, each followed by a second page so the
    page-end overshoot is exercised, and at every limit from the tight end (the per-group bound check and the
    exact fallback path);
  * on 20,000 random multi-page programs (lengths drawn from the captures' mix, zero-length count-only codes
    included) with random limits.

CSP, as replayed (k = 4 checkpoint groups, LONG = length > 16, the LONG slot holds the word's first 16 bytes):
  pass 1, per group of four codes: positions p0..p4 by true lengths (adv); if p4 + 16 > limit the rest of the
          page takes the shipped exact path (word bytes only); else store cp[g] = p0 and one 16-byte slot store
          per code at p_j (garbage beyond the word for inline codes; the head for LONG codes);
  pass 2, per LONG code j of the batch (after pass 1 of every page of the batch, before the next CRC fold):
          p = cp[j >> 2] + sum of adv over codes 4*(j >> 2) .. j - 1; class A (17..64 B) writes three 16-byte
          pieces at min(16, L - 16), min(32, L - 16), L - 16; class B (> 64 B) writes the shipped bl64 > 64 shape
          (64-byte steps from 0, then [L - 64, L)). Every piece is asserted to lie inside [p, p + L).
A variant without the head trick (garbage LONG slot, full bl64 fill) is replayed too.

    python3 spell_csp_replay.py [--json OUT] [--batch 4] [--quick]
"""
import itertools
import json
import random
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve()
INV = HERE.parents[3]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

PAGE = 256
ANCHORS = 96
TILE = 32 << 10
INLINE = 16


class Stats:
    def __init__(self):
        self.k = dict(codes=0, groups=0, ckpt_stores=0, slot_stores=0, long=0, long_a=0, long_b=0,
                      b_iters=0, fill_pieces=0, exact_codes=0, pages=0, batches=0, tiles=0,
                      mask_words=0, mask_words_nonzero=0, prefix_adv_loads=0)
        self.maxw = 0

    def add(self, key, v=1):
        self.k[key] += v


def garbage(rng, k):
    return bytes(rng.getrandbits(8) for _ in range(k))


def slot_of(word, head, rng):
    """16-byte slot: inline words padded with garbage; LONG words: head (first 16 bytes) or garbage."""
    if len(word) <= INLINE:
        return bytes(word) + garbage(rng, INLINE - len(word))
    return bytes(word[:INLINE]) if head else garbage(rng, INLINE)


def fill_pieces(L, head):
    """Byte ranges (relative to the word start) that pass 2 writes for a LONG word of length L."""
    if L <= 64:
        if head:
            return [(min(16, L - 16), 16), (min(32, L - 16), 16), (L - 16, 16)]
        a = min(L - 16, 16)                     # shipped bl64 16..64 shape (four overlapping 16 B pieces)
        return [(0, 16), (a, 16), (L - 16 - a, 16), (L - 16, 16)]
    out, i = [], 0
    while i + 64 <= L:
        out.append((i, 64))
        i += 64
    out.append((L - 64, 64))
    return out


def pass1_page(out, d, words, limit, head, rng, st, pend):
    """Pass 1 over one page starting at output offset d. Returns the page's end offset.
    Appends (page-local LONG list entries) to pend: (position, word)."""
    K = len(words)
    lens = [len(w) for w in words]
    cp = []
    p = d
    i = 0
    st.add("pages")
    st.add("mask_words", (K + 63) // 64)
    for q in range(0, K, 64):
        if any(lens[j] > INLINE for j in range(q, min(q + 64, K))):
            st.add("mask_words_nonzero")
    while i < K:
        ge = min(i + 4, K)
        ps = [p]
        for j in range(i, ge):
            ps.append(ps[-1] + lens[j])
        if ps[-1] + INLINE > limit:
            break                                 # bound check failed: exact path from code i
        st.add("groups")
        st.add("ckpt_stores")
        cp.append(p)
        for j in range(i, ge):
            s = slot_of(words[j], head, rng)
            out[ps[j - i]:ps[j - i] + INLINE] = s
            st.maxw = max(st.maxw, ps[j - i] + INLINE)
            st.add("slot_stores")
            st.add("codes")
            if lens[j] > INLINE:
                g, r = j >> 2, j & 3
                pos = cp[g] + sum(lens[4 * g + t] for t in range(r))   # pass 2's recovery, done here for audit
                st.add("prefix_adv_loads", 3)
                assert pos == ps[j - i]
                pend.append((pos, words[j]))
        p = ps[-1]
        i = ge
    # shipped exact path for the tail of the page (block end or failed bound check)
    for j in range(i, K):
        L = lens[j]
        if p + L > limit:
            raise ValueError("malformed: word beyond buffer")
        out[p:p + L] = bytes(words[j])
        st.maxw = max(st.maxw, p + L)
        p += L
        st.add("exact_codes")
        st.add("codes")
    return p


def pass2(out, pend, head, st):
    for pos, w in pend:
        L = len(w)
        st.add("long")
        if L <= 64:
            st.add("long_a")
        else:
            st.add("long_b")
            st.add("b_iters", L // 64)
        for (o, k) in fill_pieces(L, head):
            assert 0 <= o and o + k <= L, (L, o, k)
            out[pos + o:pos + o + k] = bytes(w[o:o + k])
            st.maxw = max(st.maxw, pos + o + k)
            st.add("fill_pieces")
    pend.clear()


def csp_emit(pages, n, head, rng, st, batch, limit=None, truth=None):
    """Spell a list of pages (each a list of words) into an n-byte buffer; check tiles at fold time."""
    limit = n if limit is None else limit
    out = bytearray(garbage(rng, 64)) * ((n + 63) // 64)
    out = out[:n]
    d, at, pend, inbatch = 0, 0, [], 0
    for words in pages:
        d = pass1_page(out, d, words, limit, head, rng, st, pend)
        inbatch += 1
        if inbatch == batch or d - at >= TILE:
            pass2(out, pend, head, st)
            st.add("batches")
            inbatch = 0
        if d - at >= TILE:
            if truth is not None:
                assert out[at:d] == truth[at:d], "tile folded before final"
            st.add("tiles")
            at = d
    pass2(out, pend, head, st)
    st.add("batches")
    if truth is not None:
        assert out[at:d] == truth[at:d]
    st.add("tiles")
    return bytes(out[:d]), d


def capture_pages(B):
    wl = np.asarray(B.wlen, dtype=np.int64)
    m = len(wl)
    thin = np.asarray(B.thin)
    rank = np.cumsum(thin) - 1
    dd = rank[np.asarray(B.S)]
    root = int(dd[0])
    anchors = {(root + (k * m) // ANCHORS) % m for k in range(ANCHORS)}
    starts = np.flatnonzero(np.isin(dd, np.fromiter(anchors, dtype=np.int64)))
    if starts[0] != 0:
        starts = np.concatenate([[0], starts])
    ends = np.concatenate([starts[1:], [m]])
    text = np.asarray(B.text)
    n = len(text)
    off = np.asarray(B.off, dtype=np.int64)
    assert int(wl.sum()) == n
    truth = bytes(np.roll(text, -int(off[0])))
    words, q = [], 0
    for i in range(m):
        words.append(truth[q:q + int(wl[i])])
        q += int(wl[i])
    pages = []
    for s, e in zip(starts.tolist(), ends.tolist()):
        for p in range(s, e, PAGE):
            pages.append(words[p:min(p + PAGE, e)])
    return pages, n, truth


def run_captures(batch, st_by_tag):
    res = []
    for b in blocks():
        B = load(b)
        pages, n, truth = capture_pages(B)
        ok = {}
        for head in (True, False):
            st = Stats()
            rng = random.Random(B.meta["idx"] * 2 + head)
            got, d = csp_emit(pages, n, head, rng, st, batch, truth=truth)
            ok["head" if head else "nohead"] = (d == n and got == truth and st.maxw <= n)
            if head:
                acc = st_by_tag[B.meta["tag"]]
                for key, v in st.k.items():
                    acc.add(key, v)
        res.append(dict(tag=B.meta["tag"], idx=B.meta["idx"], n=n, pages=len(pages), **ok))
        print(json.dumps(res[-1]), flush=True)
    return res


LSET = [0, 1, 2, 15, 16, 17, 31, 32, 33, 48, 63, 64, 65, 127, 128, 129, 300]


def run_exhaustive(kmax=4):
    rng = random.Random(7)
    cases = fails = 0
    tail = [bytes([0x41 + (t % 26)]) for t in range(5)]           # a second page of five 1-byte codes
    for K in range(1, kmax + 1):
        for lens in itertools.product(LSET, repeat=K):
            words = [bytes(rng.getrandbits(8) for _ in range(L)) for L in lens]
            truth_p = b"".join(words)
            for d0 in (0, 1, 7, 15):
                pre = bytes(rng.getrandbits(8) for _ in range(d0))
                truth = pre + truth_p + b"".join(tail)
                n = len(truth)
                for slack in (0, 1, 15, 16, 17, 64):
                    limit = n + slack if slack < 64 else n + 64
                    for head in (True, False):
                        st = Stats()
                        out = bytearray(garbage(rng, n + 64))
                        out[:d0] = pre
                        pend = []
                        d = pass1_page(out, d0, words, limit, head, rng, st, pend)
                        d = pass1_page(out, d, tail, limit, head, rng, st, pend)
                        pass2(out, pend, head, st)
                        cases += 1
                        if bytes(out[:n]) != truth or d != n or st.maxw > limit:
                            fails += 1
    return cases, fails


def run_random(trials=20000):
    rng = random.Random(11)
    mix = [1] * 80 + [2, 3, 5, 8, 11, 16] * 2 + [0] + [17, 20, 31, 40, 64, 65, 99, 128, 200, 257, 700]
    fails = 0
    for _ in range(trials):
        npg = rng.randint(1, 6)
        pages = []
        for _ in range(npg):
            K = rng.randint(1, PAGE)
            pages.append([bytes(rng.getrandbits(8) for _ in range(rng.choice(mix))) for _ in range(K)])
        truth = b"".join(b"".join(p) for p in pages)
        n = len(truth)
        if n == 0:
            continue
        st = Stats()
        got, d = csp_emit(pages, n, rng.random() < 0.5, rng, st, rng.choice([1, 2, 4, 8]),
                          limit=n, truth=truth)
        if got != truth or d != n or st.maxw > n:
            fails += 1
    return trials, fails


def main():
    batch = int(sys.argv[sys.argv.index("--batch") + 1]) if "--batch" in sys.argv else 4
    quick = "--quick" in sys.argv
    st_by_tag = {"x1": Stats(), "dev": Stats()}
    res = run_captures(batch, st_by_tag)
    allok = all(r["head"] and r["nohead"] for r in res)
    print(f"captures: {len(res)} blocks, exact (head and no-head variants): {allok}")
    ex = run_exhaustive(3 if quick else 4)
    print(f"bounded exhaustive: {ex[0]} cases, {ex[1]} failures")
    rd = run_random(2000 if quick else 20000)
    print(f"random multi-page: {rd[0]} programs, {rd[1]} failures")
    for tag, st in st_by_tag.items():
        k = st.k
        print(f"== {tag} (head variant) counts: " + json.dumps(k))
        print(f"   per code: ckpt stores {k['ckpt_stores'] / k['codes']:.4f}, slot stores "
              f"{k['slot_stores'] / k['codes']:.4f}, exact-path codes {k['exact_codes'] / k['codes']:.5f}; "
              f"per LONG: fill pieces {k['fill_pieces'] / k['long']:.3f}, B iters {k['b_iters'] / k['long']:.3f}; "
              f"mask words nonzero {k['mask_words_nonzero'] / k['mask_words']:.4f}; LONG per batch "
              f"{k['long'] / k['batches']:.2f}")
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(dict(
            batch=batch, captures=res, captures_exact=allok, exhaustive=ex, random=rd,
            counts={t: s.k for t, s in st_by_tag.items()}), indent=1) + "\n")


if __name__ == "__main__":
    main()
