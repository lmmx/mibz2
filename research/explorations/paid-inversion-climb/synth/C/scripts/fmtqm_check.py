"""fmtqm_check.py: independent adversarial check of candidate `fmt-quartet-mask` (feed-w-format, check 3).

Build-free: Python 3 + numpy on the shared captures (pin 10ffe9de12b6) and the shared callgrind outputs
(/home/user/scratch/pic/calib/cg-b{1,51,379}.out, captures/callgrind.md). Callgrind is a per-unit work
ratio only; every time below is a count x a cited price, labelled PRICED, SCREEN or UNKNOWN.

    python3 fmtqm_check.py            # all sections, writes out/fmtqm_check.json

Sections
  A  predicate exactness (exhaustive): shipped SWAR-u128 inline test and 13-stride LONG scan versus the
     definition, versus the candidate's in-lane-shift lane test and its contiguous 32-byte spelling scan.
  B  the shipped seal re-run on all 16 capture blocks (bands from bands_census.shipped, the validated
     re-implementation of out_scratch_flat.rs:487-870), with the exact RleMeta collection of :738-853
     (long_hash dedup in the 1,024-slot table) and the candidate's QuartetMask state (one u32 band
     index per new code). Validated against the callgrind branch counts of b1/b51/b379.
  C  per-unit callgrind work of the replaced lines, scaled to x1 by per-band unit counts of the 8 x1
     capture blocks (and the dev blocks for the held-out regime), and the charged saving.
"""
import itertools
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "..", "captures"))
from load import blocks, load  # noqa: E402
import bands_census as BC  # noqa: E402
import fmt_cg_lines as F  # noqa: E402

M64 = (1 << 64) - 1
M128 = (1 << 128) - 1
INLINE = 16
LONG = 255
LO128 = int("01" * 16, 16)
HI128 = int("80" * 16, 16)
MASK13 = (M128 << (13 * 8)) & M128

# x1 aggregates (task statement; map/code.md 5.8) and prices (vocab/prices.md)
X1 = dict(bands=827_858, m=26_567_581, n=209_697_662, blocks=233)
GHZ = 4.881                 # Skylake-class i9 clock used by the climb's Ir->ms conversions (fmt_bound.py)
BRANCH_MISS_NS = 3.65       # vocab/prices.md branch_miss (10t)
SEAL_STAGE_MS = 10.766      # stage table (stale, VM share)
SEAL_BAND_NS = 9.3          # vocab/prices.md elim_seal_band
SEQ_L1L2_NS_B = 0.006       # vocab/prices.md seq_read_l1l2_byte
BAR = 10.58


# ------------------------------------------------------------------ A. predicates
def swar_inline(arr16, ln):
    """interval_rle.rs:97-108 literally (u128 arithmetic)."""
    u = int.from_bytes(bytes(arr16), "little")
    d = u ^ (u >> 8)
    q = d | (d >> 8) | (d >> 16)
    mask_unused = (M128 << ((ln - 4) * 8)) & M128
    qm = q | mask_unused
    z = ((qm - LO128) & M128) & (~qm & M128) & HI128
    return z != 0


def scan_long_flags(b):
    """interval_rle.rs:114-151 literally; returns (has_int, suff, check16 calls, loop iterations)."""
    ln = len(b)
    last = b[ln - 1]
    suff = 1
    if b[ln - 2] == last:
        suff = 2
        if b[ln - 3] == last:
            suff = 3
            if b[ln - 4] == last:
                suff = 4

    def check16(s):
        u = int.from_bytes(bytes(s), "little")
        d = u ^ (u >> 8)
        q = d | (d >> 8) | (d >> 16) | MASK13
        return (((q - LO128) & M128) & (~q & M128) & HI128) != 0

    has_int = 0
    i = 0
    limit = ln - 17
    calls = iters = 0
    while i < limit:
        iters += 1
        calls += 1
        if check16(b[i:i + 16]):
            has_int = 1
            break
        i += 13
    if has_int == 0:
        calls += 1
        if check16(b[limit:limit + 16]):
            has_int = 1
    return has_int, suff, calls, iters


def interior_def(w):
    """Definition: four equal bytes at i..i+3 whose count byte i+4 lies inside the word."""
    return any(w[i] == w[i + 1] == w[i + 2] == w[i + 3] for i in range(len(w) - 4))


def quartets_consumer(w):
    """interval_rle.rs:568-591: the quartets edited_length's step 4 turns into hits (i += 5 skip)."""
    out, i, end = [], 0, len(w) - 4
    while i < end:
        c = w[i]
        if w[i + 1] == c and w[i + 2] == c and w[i + 3] == c:
            out.append(i + 4)
            i += 5
        else:
            i += 1
    return out


def lane_test(arr, lens, signed_len=True):
    """Candidate inline lane test, vectorised over rows: x == vpsrldq(x,1/2/3) (zero fill, per 128-bit
    lane), AND, length mask i < len-4. signed_len=True models vpcmpgtb on (len-4) as a signed byte
    (LONG = 255 becomes -5: lane excluded for free); False models an unsigned length compare."""
    x = arr.astype(np.int16)
    z = np.zeros((x.shape[0], 3), np.int16)
    xs = np.concatenate([x, z], axis=1)
    eq = (x == xs[:, 1:17]) & (x == xs[:, 2:18]) & (x == xs[:, 3:19])
    lim = lens.astype(np.int16) - 4
    if signed_len:
        lim = np.where(lens.astype(np.int16) > 127, lens.astype(np.int16) - 256 - 4, lim)
    pos = np.arange(16, dtype=np.int16)[None, :]
    return (eq & (pos < lim[:, None])).any(axis=1)


def contiguous_long_scan(words):
    """Candidate LONG scan: one pass over the contiguous new-LONG spelling (32-byte chunks with the
    3-byte overlap), a quartet-start bitmap, then per word 'any start bit in [start, end-5]'."""
    buf = np.frombuffer(b"".join(words), np.uint8).astype(np.int16)
    pad = np.concatenate([buf, np.full(3, -1, np.int16)])
    st = (pad[:-3] == pad[1:-2]) & (pad[:-3] == pad[2:-1]) & (pad[:-3] == pad[3:])
    pref = np.concatenate([[0], np.cumsum(st)])
    out, s = [], 0
    for w in words:
        e = s + len(w)
        out.append(bool(pref[e - 4] - pref[s] > 0))   # starts s..e-5 inclusive
        s = e
    return out, len(buf)


def section_a():
    res = {}
    # A1: every 16-byte binary array, every len 5..16 (bytes past len act as tape garbage)
    arrs = np.array(list(itertools.product((0, 1), repeat=16)), np.uint8)
    pos_eq = (arrs[:, :13] == arrs[:, 1:14]) & (arrs[:, :13] == arrs[:, 2:15]) & (arrs[:, :13] == arrs[:, 3:16])
    bad_lane = bad_swar = cases = 0
    for ln in range(5, 17):
        dfn = pos_eq[:, :ln - 4].any(axis=1)
        lt = lane_test(arrs, np.full(len(arrs), ln, np.uint8))
        bad_lane += int((lt != dfn).sum())
        sw = np.fromiter((swar_inline(a, ln) for a in arrs.tolist()), bool, len(arrs))
        bad_swar += int((sw != dfn).sum())
        cases += len(arrs)
    # random full-byte arrays with a small alphabet (so quartets occur) and lens 5..16
    rng = np.random.default_rng(20261224)
    R = rng.integers(0, 3, size=(200_000, 16), dtype=np.uint8) + 97
    RL = rng.integers(5, 17, size=200_000).astype(np.uint8)
    lt = lane_test(R, RL)
    rnd_bad = 0
    for a, ln, t in zip(R.tolist(), RL.tolist(), lt.tolist()):
        d = interior_def(a[:ln])
        rnd_bad += (d != t) + (swar_inline(a, ln) != d)
    res["A1_inline"] = dict(binary_cases=cases, lane_vs_def_mismatch=bad_lane, swar_vs_def_mismatch=bad_swar,
                            random_cases=200_000, random_mismatch=int(rnd_bad))
    # A2: LONG slots (long_slot(start, end): bytes 8..15 are zero) under the lane test
    slots = np.zeros((1000, 16), np.uint8)
    for i in range(1000):
        st, en = 37 * i, 37 * i + 17 + (i % 50)
        slots[i, :4] = np.frombuffer(st.to_bytes(4, "little"), np.uint8)
        slots[i, 4:8] = np.frombuffer(en.to_bytes(4, "little"), np.uint8)
    lens = np.full(1000, LONG, np.uint8)
    res["A2_long_slot_false_flags"] = dict(signed_len_compare=int(lane_test(slots, lens, True).sum()),
                                           unsigned_len_compare=int(lane_test(slots, lens, False).sum()),
                                           of=1000)
    # A3: LONG scan, every binary word of length 17..20, plus random lengths 21..300
    bad = cases = 0
    for ln in (17, 18, 19):
        A = np.array(list(itertools.product((0, 1), repeat=ln)), np.uint8)
        e = (A[:, :-3] == A[:, 1:-2]) & (A[:, :-3] == A[:, 2:-1]) & (A[:, :-3] == A[:, 3:])
        dfn = e[:, :ln - 4].any(axis=1)
        ws = [r.tobytes() for r in A]
        cont, _ = contiguous_long_scan(ws)
        bad += int((np.asarray(cont) != dfn).sum())
        if ln <= 18:   # the shipped u128 scan, literally, in Python (slow): lengths 17 and 18
            shp = np.fromiter((scan_long_flags(w)[0] == 1 for w in ws), bool, len(ws))
            bad += int((shp != dfn).sum())
        cases += len(ws)
    rw = [bytes(rng.integers(0, 2, size=int(rng.integers(21, 301)), dtype=np.uint8) + 120) for _ in range(20_000)]
    cont, _ = contiguous_long_scan(rw)
    rbad = sum((interior_def(w) != c) + (interior_def(w) != (scan_long_flags(w)[0] == 1)) for w, c in zip(rw, cont))
    res["A3_long"] = dict(binary_cases=cases, mismatch=int(bad), random_cases=len(rw), random_mismatch=int(rbad))
    return res


# ------------------------------------------------------------------ B. the seal, shipped and candidate
def long_hash(b):
    part = lambda i: int.from_bytes(b[i:i + 8], "little")  # noqa: E731
    low, high, mid = part(0), part(len(b) - 8), part(len(b) // 2 - 4)
    rot = ((high << 29) | (high >> 35)) & M64
    h = ((low * 0xBF58476D1CE4E5B9) ^ (rot * 0x94D049BB133111EB) ^ (mid * 0xD6E8FEB86659FD93)
         ^ (len(b) * 0x9E3779B97F4A7C15)) & M64
    return h ^ (h >> 30)


def seal_block(B):
    sh = BC.shipped(B)
    bands = sh["bands"]
    lens = [1] * 256
    long_words = {}            # code -> bytes (LONG)
    inline_words = {}          # code -> bytes (inline, code length 2..16)
    table = [0] * 1024         # header >= 1,024 u32 on every capture block (4 ns >= 1,024)
    assert 4 * sh["ns"] >= 1024
    shipped_int = []           # (band index, dst, span, code): rle_meta.interior_bands as pushed
    first_band = {}            # candidate state: u32 band index per NEW code
    long_band_codes = []       # every LONG band (band index, code)
    c = dict(bands=len(bands), lit=0, inline=0, inline_tested=0, long_bands=0, long_new=0, long_hit=0,
             long_old_nz=0, long_old_is_long=0, long_eqlen_cmp=0, long_new_bytes=0, scan_calls=0, scan_iters=0,
             inline_flag=0, long_new_flag=0, long_hit_flag=0, line766_true=0)
    prev = 0
    for bi, (kend, dst, word) in enumerate(bands):
        span = kend - prev
        prev = kend
        L = len(word)
        wlen = L - 1
        if wlen == 0:
            c["lit"] += 1
            continue
        if wlen < INLINE:
            c["inline"] += 1
            code = len(lens)
            lens.append(L)
            w = bytes(word)
            inline_words[code] = w
            first_band[code] = bi
            if wlen >= 4:
                c["inline_tested"] += 1
                arr = list(w) + [0xA5] * (16 - L)      # tape garbage past the word
                if swar_inline(arr, L):
                    c["inline_flag"] += 1
                    shipped_int.append((bi, dst, span, code))
            continue
        c["long_bands"] += 1
        b = bytes(word)
        idx = long_hash(b) & 1023
        old_raw = table[idx]
        old = old_raw & 0xFFFF
        hit = False
        if old != 0:
            c["long_old_nz"] += 1
            if lens[old] == LONG:
                c["long_old_is_long"] += 1
                if len(long_words[old]) == len(b):
                    c["long_eqlen_cmp"] += 1
                if long_words[old] == b:
                    hit = True
        if hit:
            code, flags = old, (old_raw >> 16) & 0xFF
            c["long_hit"] += 1
        else:
            hi, suff, calls, iters = scan_long_flags(b)
            flags = (hi << 3) | suff
            c["scan_calls"] += calls
            c["scan_iters"] += iters
            code = len(lens)
            lens.append(LONG)
            long_words[code] = b
            first_band[code] = bi
            c["long_new"] += 1
            c["long_new_bytes"] += L
            if code < 65536:
                table[idx] = (flags << 16) | code
        long_band_codes.append((bi, code))
        if flags >> 3:
            shipped_int.append((bi, dst, span, code))
            c["long_hit_flag" if hit else "long_new_flag"] += 1
    # candidate: QuartetMask over new codes (inline lane test; contiguous LONG scan), one band per code
    new_inline = sorted(inline_words)
    arr = np.zeros((len(new_inline), 16), np.uint8)
    ll = np.zeros(len(new_inline), np.uint8)
    for r, code in enumerate(new_inline):
        w = inline_words[code]
        arr[r, :len(w)] = np.frombuffer(w, np.uint8)
        arr[r, len(w):] = 0xA5
        ll[r] = len(w)
    mask = set(np.asarray(new_inline)[lane_test(arr, ll)].tolist()) if new_inline else set()
    new_long = sorted(long_words)
    cont, _ = contiguous_long_scan([long_words[k] for k in new_long]) if new_long else ([], 0)
    mask |= {k for k, f in zip(new_long, cont) if f}
    bstart = [0] + [kend for kend, _d, _w in bands[:-1]]
    cand_int = []
    for code in sorted(mask):
        bi = first_band[code]
        cand_int.append((bi, bands[bi][1], bands[bi][0] - bstart[bi], code))
    # fixed candidate: also every LONG band whose (old) code is flagged
    fixed = sorted(set(cand_int) | {(bi, bands[bi][1], bands[bi][0] - bstart[bi], code)
                                    for bi, code in long_band_codes if code in mask})
    sset, cset = sorted(shipped_int), sorted(cand_int)
    missing = sorted(set(sset) - set(cset))
    extra = sorted(set(cset) - set(sset))

    def hits(lst):
        tot = 0
        for _bi, _dst, span, code in lst:
            w = inline_words.get(code) or long_words[code]
            tot += span * len(quartets_consumer(w))
        return tot
    c.update(shipped_interior_bands=len(sset), cand_interior_bands=len(cset), missing_bands=len(missing),
             extra_bands=len(extra), shipped_hits_interior=hits(sset), cand_hits_interior=hits(cset),
             missing_hits=hits(missing), fixed_equal=(fixed == sset), new_codes=len(lens) - 256,
             flagged_codes=len(mask))
    ex = []
    for bi, dst, span, code in missing[:3]:
        w = long_words[code]
        ex.append(dict(band=bi, dst=dst, span=span, code=code, first_band=first_band[code],
                       first_band_dst=bands[first_band[code]][1], word_len=len(w),
                       quartet_count_pos=quartets_consumer(w), word_hex=w.hex()))
    c["missing_examples"] = ex
    per_code = {}
    for bi, code in long_band_codes:
        per_code.setdefault(code, []).append(bi)
    c["_long_per_code"] = per_code
    c["_long_words"] = long_words
    return c


CG_LINES = {  # (file suffix, lo, hi)
    "swar": [("open/interval_rle.rs", 97, 111)],
    "scan_all": [("open/interval_rle.rs", 114, 153)],
    "scan_suffix": [("open/interval_rle.rs", 117, 127)],
    "scan_interior": [("open/interval_rle.rs", 128, 149)],
    "scan_frame": [("open/interval_rle.rs", 114, 114), ("open/interval_rle.rs", 150, 153)],
    "line766": [("open/endpoint/out_scratch_flat.rs", 766, 766)],
    "line767": [("open/endpoint/out_scratch_flat.rs", 767, 771)],
    "push_inline_int": [("open/endpoint/out_scratch_flat.rs", 772, 779)],
    "call805": [("open/endpoint/out_scratch_flat.rs", 804, 805)],
    "flags_store": [("open/endpoint/out_scratch_flat.rs", 815, 816)],
    "line844": [("open/endpoint/out_scratch_flat.rs", 844, 852)],
    "seal_loop": [("open/endpoint/out_scratch_flat.rs", 722, 866)],
    "branch741": [("open/endpoint/out_scratch_flat.rs", 741, 741)],
    "branch743": [("open/endpoint/out_scratch_flat.rs", 743, 743)],
    "line741_745": [("open/endpoint/out_scratch_flat.rs", 745, 745)],
    "line786": [("open/endpoint/out_scratch_flat.rs", 786, 786)],
    "line797": [("open/endpoint/out_scratch_flat.rs", 797, 797)],
    "line798": [("open/endpoint/out_scratch_flat.rs", 798, 798)],
    "line799": [("open/endpoint/out_scratch_flat.rs", 799, 799)],
    "line140": [("open/interval_rle.rs", 140, 140)],
    "line141": [("open/interval_rle.rs", 141, 141)],
}


def cg_counts():
    out = {}
    for b in (1, 51, 379):
        cost = F.parse(F.CG.format(b))
        out[b] = {k: F.total(cost, rs)[:3] for k, rs in CG_LINES.items()}
    return out


# ------------------------------------------------------------------ D. a constructed counterexample
def cyclic_sa(T):
    """Suffix array of the n cyclic rotations (prefix doubling); checked: reproduces a capture's L and p."""
    n = len(T)
    rank = T.astype(np.int64)
    idx = np.arange(n)
    k = 1
    while True:
        key = rank * (n + 1) + rank[(idx + k) % n]
        sa = np.argsort(key, kind="stable")
        sk = key[sa]
        nr = np.empty(n, np.int64)
        nr[sa] = np.concatenate([[0], np.cumsum(sk[1:] != sk[:-1])])
        rank = nr
        if nr.max() == n - 1 or k >= n:
            return sa
        k *= 2


def derive_from_text(T):
    """The captures' derived arrays (captures/derive.py) for a pre-RLE1 text T, through its own BWT."""
    from types import SimpleNamespace
    import derive as D
    T = np.asarray(T, np.uint8)
    n = len(T)
    sa = cyclic_sa(T)
    L = T[(sa - 1) % n]
    p = int(np.flatnonzero(sa == 0)[0])
    psi = np.argsort(L, kind="stable").astype(np.uint32)
    o = psi.tolist(); r = o[p]; wl = [0] * n
    for k in range(n):
        wl[k] = r; r = o[r]
    walk = np.asarray(wl, np.uint32)
    text = L[walk]
    assert np.array_equal(text, T)
    st = D.strips(L, p)
    thin = np.ones(n, bool)
    for a, _, w, _ in st.tolist():
        thin[a:a + w] = False
    Sw = np.flatnonzero(thin[walk]).astype(np.uint32)
    S = walk[Sw]
    wlen = np.diff(np.concatenate([Sw, [Sw[0] + n]])).astype(np.uint32)
    return SimpleNamespace(L=L, p=p, n=n, psi=psi, walk=walk, text=text, thin=thin, S=S, off=Sw, wlen=wlen,
                           strips=st, meta={})


def rle1_encode(data):
    out, i, n = bytearray(), 0, len(data)
    while i < n:
        c, j = data[i], i
        while j < n and data[j] == c and j - i < 255:
            j += 1
        k = j - i
        if k >= 4:
            out += bytes([c]) * 4 + bytes([k - 4])
        else:
            out += bytes([c]) * k
        i = j
    return bytes(out)


def reference_exact(B, bands):
    """bands_census's exactness test: every band's (dst, word) equals the tour's reference rows."""
    korder, d, words, _ = BC.reference_rows(B)
    dk = d[korder]
    wk = [words[i] for i in korder.tolist()]
    k0 = 0
    for (kend, dst, wd) in bands:
        for j in range(k0, kend):
            if dk[j] != dst + (j - k0) or wk[j] != bytes(wd):
                return False
        k0 = kend
    return True


def section_d(tag="x1", idx=270, tries=12):
    """Plant one RLE1 quartet (c c c c count) inside the most-shared LONG dictionary words of a real
    block, at every occurrence, recompute the block's BWT, and re-run the shipped seal and the
    candidate's QuartetMask state on it."""
    import derive as D
    B0 = load((tag, idx))
    base = seal_block(B0)
    per_code, words = base["_long_per_code"], base["_long_words"]
    top = sorted((c for c in per_code if len(per_code[c]) >= 2), key=lambda c: -len(per_code[c]))
    T0 = bytes(np.asarray(B0.text))
    out = dict(block=f"{tag}-b{idx}", tried=[])
    for code in top[:tries]:
        w = words[code]
        if len(w) < 24:
            continue
        j = len(w) // 2 - 2
        used = set(w[max(0, j - 2):j + 7])
        cbyte = next(v for v in range(0x21, 0x7F) if v not in used)
        cnt = 3
        T = bytearray(T0)
        pos, hits = T0.find(w), 0
        while pos >= 0:
            T[pos + j:pos + j + 5] = bytes([cbyte] * 4 + [cnt])
            hits += 1
            pos = T0.find(w, pos + len(w))
        T = bytes(T)
        natural = rle1_encode(D.unrle1(T)) == T
        B = derive_from_text(np.frombuffer(T, np.uint8))
        r = seal_block(B)
        sh = BC.shipped(B)
        exact = reference_exact(B, sh["bands"])
        row = dict(code=code, word_len=len(w), bands_in_base=len(per_code[code]), occurrences=hits,
                   natural_rle1=natural, sim_exact_vs_tour=exact,
                   shipped_interior_bands=r["shipped_interior_bands"], cand_interior_bands=r["cand_interior_bands"],
                   missing_bands=r["missing_bands"], missing_hits=r["missing_hits"],
                   long_hit_flag=r["long_hit_flag"], fixed_equal=r["fixed_equal"],
                   examples=r["missing_examples"][:2])
        out["tried"].append(row)
        if r["missing_bands"] > 0 and natural and exact:
            out["counterexample"] = row
            out["text_sha256"] = __import__("hashlib").sha256(T).hexdigest()
            out["plant"] = dict(offset_in_word=j, byte=cbyte, count=cnt, word_hex=w.hex())
            break
    return out


def main():
    res = {"A": section_a()}
    print("A", json.dumps(res["A"]))
    per = {}
    for b in blocks():
        B = load(b)
        r = seal_block(B)
        r["m"] = len(B.S)
        per[f"{b[0]}-b{b[1]}"] = r
        print(f"B {b[0]}-b{b[1]}", json.dumps({k: v for k, v in r.items() if k != "missing_examples" and not k.startswith("_")}), flush=True)
    res["B"] = {k: {kk: vv for kk, vv in v.items() if not kk.startswith("_")} for k, v in per.items()}
    cg = cg_counts()
    res["cg"] = {str(k): v for k, v in cg.items()}
    # validation of the simulation against callgrind branch counts
    val = {}
    for b in (1, 51, 379):
        s, g = per[f"x1-b{b}"], cg[b]
        val[b] = dict(
            bands=(s["bands"], None),
            inline=(s["inline"], g["line741_745"][0]),                 # line 745: one Ir per inline band
            nonlit=(s["inline"] + s["long_bands"], g["branch743"][1]),  # Bc at 743
            long_bands=(s["long_bands"], g["line786"][0] // 2),
            inline_tested=(s["inline_tested"], g["line767"][1]),       # Bc at 767
            long_old_nz=(s["long_old_nz"], g["line798"][1]),
            long_eqlen_cmp=(s["long_eqlen_cmp"], g["line799"][1]),        # Bc at 799: bcmp result test
            long_new=(s["long_new"], g["call805"][1]),                 # Bc at 804 (collect_meta test)
            scan_iters=(s["scan_iters"], g["line141"][1]),
            scan_iters_plus_exits=(s["scan_iters"] + s["long_new"], g["line140"][1]),
        )
    res["validation"] = {str(k): v for k, v in val.items()}
    print("validation (sim, callgrind):", json.dumps(res["validation"]))
    sys.path.insert(0, os.path.join(HERE, "..", "..", "..", "captures"))
    res["D"] = section_d()
    print("D", json.dumps({k: v for k, v in res["D"].items() if k != "tried"}))
    for t in res["D"]["tried"]:
        print("D try", json.dumps({k: v for k, v in t.items() if k != "examples"}))
    os.makedirs(os.path.join(HERE, "out"), exist_ok=True)
    with open(os.path.join(HERE, "out", "fmtqm_check.json"), "w") as f:
        json.dump(res, f, indent=1, default=str)


if __name__ == "__main__":
    main()
