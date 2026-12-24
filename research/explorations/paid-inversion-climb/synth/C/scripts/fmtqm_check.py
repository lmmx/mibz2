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
     capture blocks (and the dev blocks for the held-out regime), and the charged saving; also the
     dominating in-place SIMD rewrite of the same two tests.
  D  constructed counterexample: x1-b270 with one RLE1 quartet planted in its most shared LONG word,
     BWT recomputed (cyclic_sa reproduces a capture's L and p), shipped vs candidate interior bands.
  D2 natural counterexamples: x1-b1's entities as a JSON-lines dump with 1-3 entities pretty-printed
     (indent=2), RLE1-encoded; the text-side guards of edited_length all clear, under the 4,096 cap.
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


# ------------------------------------------------------------------ C. counts x prices
def section_c(per, cg):
    """Per-unit work of the replaced lines (callgrind b1/b51/b379, deterministic), unit counts per band
    from the capture blocks, scaled to x1 by bands (827,858); charged against the candidate's new work."""
    cgb = (1, 51, 379)
    S = lambda key, b: per[f"x1-b{b}"][key]  # noqa: E731
    G = lambda key, ev: sum(cg[b][key][ev] for b in cgb)  # noqa: E731  ev 0 Ir, 1 Bc, 2 Bcm
    tests = sum(S("inline_tested", b) for b in cgb)
    inl = sum(S("inline", b) for b in cgb)
    newl = sum(S("long_new", b) for b in cgb)
    calls = sum(S("scan_calls", b) for b in cgb)
    lb = sum(S("long_bands", b) for b in cgb)
    bands3 = sum(S("bands", b) for b in cgb)
    unit = dict(
        swar_ir_per_test=G("swar", 0) / tests,
        l766_ir_per_inline=G("line766", 0) / inl,
        l767_ir_per_test=G("line767", 0) / tests,
        scan_interior_ir_per_check16=G("scan_interior", 0) / calls,
        scan_suffix_ir_per_word=G("scan_suffix", 0) / newl,
        scan_frame_call_ir_per_word=(G("scan_frame", 0) + G("call805", 0)) / newl,
        l844_ir_per_long_band=G("line844", 0) / lb,
        bcm766_per_inline=G("line766", 2) / inl,
        bcm140_per_new_long=G("line140", 2) / newl,
        bcm_other_per_test=(G("line767", 2)) / tests,
        bcm141_per_new_long=G("line141", 2) / newl,
        seal_ir_total_3=G("seal_loop", 0) + G("swar", 0) + G("scan_all", 0),
        seal_bcm_total_3=G("seal_loop", 2) + G("swar", 2) + G("scan_all", 2),
        bands_3=bands3,
    )

    def removed_ir(c, frame_share):
        return (c["tests"] * (unit["swar_ir_per_test"] + unit["l767_ir_per_test"])
                + c["inline"] * unit["l766_ir_per_inline"]
                + c["calls"] * unit["scan_interior_ir_per_check16"]
                + c["new_long"] * unit["scan_frame_call_ir_per_word"] * frame_share
                + c["long_bands"] * unit["l844_ir_per_long_band"])

    def removed_bcm(c):
        return (c["inline"] * unit["bcm766_per_inline"] + c["tests"] * unit["bcm_other_per_test"]
                + c["new_long"] * (unit["bcm140_per_new_long"] + unit["bcm141_per_new_long"]))
    # SCREEN: refined removed share of the seal's instructions on the three callgrind blocks
    c3 = dict(tests=tests, inline=inl, calls=calls, new_long=newl, long_bands=lb)
    share = removed_ir(c3, 1.0) / unit["seal_ir_total_3"]
    out = dict(unit=unit, removed_share_of_seal_ir=share,
               removed_share_of_seal_bcm=removed_bcm(c3) / unit["seal_bcm_total_3"])
    for reg, tag in (("x1", "x1"), ("heldout_proxy_dev", "dev")):
        keys = [k for k in per if k.startswith(tag + "-")]
        tot = {k: sum(per[b][k] for b in keys) for k in ("bands", "inline", "inline_tested", "long_bands",
                                                          "long_new", "scan_calls", "long_new_bytes", "new_codes")}
        pb = {k: v / tot["bands"] for k, v in tot.items()}
        if tag == "x1":   # population per-band shares (map/code.md 5.8: 1,124.5 short and 458.7 long of 3,553)
            inline_x1 = 1124.5 * 233
            long_x1 = 458.7 * 233
        else:
            inline_x1 = pb["inline"] * X1["bands"]
            long_x1 = pb["long_bands"] * X1["bands"]
        c = dict(inline=inline_x1, tests=inline_x1 * tot["inline_tested"] / tot["inline"], long_bands=long_x1,
                 new_long=long_x1 * tot["long_new"] / tot["long_bands"])
        c["calls"] = c["new_long"] * tot["scan_calls"] / tot["long_new"]
        c["new_long_bytes"] = c["new_long"] * tot["long_new_bytes"] / tot["long_new"]
        c["new_codes"] = c["inline"] + c["new_long"]
        ir_real, ir_max = removed_ir(c, 0.5), removed_ir(c, 1.0)
        bcm = removed_bcm(c)
        ms = lambda ir, ipc: ir / ipc / GHZ / 1e6  # noqa: E731
        # candidate's new work, uops (floor = the inventor's own unit costs; realistic = my itemisation)
        new_floor = (c["new_codes"] - c["new_long"]) * 7.5 + c["new_long_bytes"] * 0.19
        new_real = (c["new_codes"] * 12.5                             # every new-code lane (LONG lanes masked): load, 3 vpsrldq, 3 vpcmpeqb, 2 vpand,
                    # lens broadcast + signed compare (3/code), and, movemask, bit pack (2.5/code), loop (1/code)
                    + c["new_long_bytes"] * 0.40                        # 4 loads, 3 cmp, 2 and, movemask, store a 32 B;
                    # prefix popcount 0.0625/B
                    + c["new_long"] * 12)                               # per-word range test
        state = dict(band_index_stores_uops=c["new_codes"] * 1.5,     # u32 band index per new code (in the seal loop)
                     long_band_list_uops=c["long_bands"] * 6)          # exactness fix: every LONG band (section D)
        new_floor_t = new_floor + state["band_index_stores_uops"] + state["long_band_list_uops"]
        new_real_t = new_real + state["band_index_stores_uops"] + state["long_band_list_uops"]
        reread_bytes = c["new_codes"] * 16 + c["new_long_bytes"] + c["new_codes"]
        r = dict(counts=c, per_band={k: round(v, 4) for k, v in pb.items()},
                 removed_ir_real=ir_real, removed_ir_max=ir_max, removed_bcm_callgrind=bcm,
                 removed_ms_ipc3=ms(ir_real, 3), removed_ms_ipc4=ms(ir_real, 4), removed_ms_ipc_seal=ms(ir_max, 1.56),
                 removed_bcm_ms=bcm * BRANCH_MISS_NS / 1e6,
                 removed_ms_screen_stage=share * SEAL_STAGE_MS,
                 removed_ms_screen_band_price=share * SEAL_BAND_NS * X1["bands"] / 1e6,
                 new_uops_floor=new_floor_t, new_uops_real=new_real_t, state_uops=state,
                 new_ms_floor=new_floor_t / 3.5 / GHZ / 1e6, new_ms_real=new_real_t / 3.5 / GHZ / 1e6,
                 reread_bytes=reread_bytes, reread_ms_l1l2=reread_bytes * SEQ_L1L2_NS_B / 1e6)
        if tag == "dev":
            r["removed_ms_screen_stage"] = out["x1"]["removed_ms_screen_stage"] * ir_max / out["x1"]["removed_ir_max"]
        # dominating simpler body: the same two tests rewritten in place with SIMD (no new state, no second
        # pass, exact by construction): SSE test on arr for every inline band (branchless length mask),
        # AVX2 scan of the just-written LONG bytes with one loop exit a word
        inplace_uops = c["inline"] * 13 + c["new_long_bytes"] * 0.34 + c["new_long"] * 8
        r["inplace_simd"] = dict(uops=inplace_uops, ms=inplace_uops / 3.5 / GHZ / 1e6,
                                 loop_exit_bcm_ms=c["new_long"] * BRANCH_MISS_NS / 1e6)
        r["inplace_simd"]["est_ms"] = [r["removed_ms_ipc4"] + 0.5 * r["removed_bcm_ms"] - r["inplace_simd"]["ms"]
                                       - r["inplace_simd"]["loop_exit_bcm_ms"],
                                       r["removed_ms_ipc3"] + r["removed_bcm_ms"] - r["inplace_simd"]["ms"]
                                       - 0.5 * r["inplace_simd"]["loop_exit_bcm_ms"]]
        r["ceiling_ms"] = r["removed_ms_screen_stage"] - r["new_ms_floor"]
        r["ceiling_ms_band_price"] = r["removed_ms_screen_band_price"] * (ir_max / out["x1"]["removed_ir_max"]
                                                                          if tag == "dev" else 1.0) - r["new_ms_floor"]
        r["est_ms"] = [r["removed_ms_ipc4"] + 0.5 * r["removed_bcm_ms"] - r["new_ms_real"],
                       r["removed_ms_ipc3"] + r["removed_bcm_ms"] - r["new_ms_real"]]
        out[reg] = r
    # the inventor's own figures, reproduced
    out["inventor_repro"] = dict(interior_tests_ir_x1_by_m=(G("swar", 0) + G("scan_all", 0)) / sum(
        per[f"x1-b{b}"]["m"] for b in cgb) * X1["m"], share_inventor=(G("swar", 0) + G("scan_all", 0)) / unit["seal_ir_total_3"],
        ceiling_inventor=(G("swar", 0) + G("scan_all", 0)) / unit["seal_ir_total_3"] * SEAL_STAGE_MS - 0.43 - 0.2)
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
                   natural_rle1=natural, sim_exact_vs_tour=exact, guards=guards(T),
                   shipped_hits_interior=r["shipped_hits_interior"], cand_hits_interior=r["cand_hits_interior"],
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


def guards(T):
    """RLE1 count bytes of a pre-RLE1 text (the exact decoder automaton) = the hits edited_length must find,
    and the text-side facts its guards test (interval_rle.rs:597-655): a count byte equal to its letter
    (Guard B), a next-door quartet starting at a count byte (Guard B), a count byte in the first 4 bytes
    (Guard A). The shipped edited_length accepts only with all three zero and fewer than 4,096 hits."""
    n, i = len(T), 0
    g = dict(count_bytes=0, count_eq_letter=0, next_door=0, in_first4=0)
    while i < n:
        ch, j = T[i], i
        while j < n and j - i < 4 and T[j] == ch:
            j += 1
        if j - i == 4 and j < n:
            g["count_bytes"] += 1
            g["count_eq_letter"] += T[j] == ch
            g["next_door"] += j + 3 < n and T[j + 1] == T[j] and T[j + 2] == T[j] and T[j + 3] == T[j]
            g["in_first4"] += j < 4
            j += 1
        i = j
    g["shipped_accepts_if_found"] = (g["count_bytes"] < 4096 and g["count_eq_letter"] == 0
                                     and g["next_door"] == 0 and g["in_first4"] == 0)
    return g


def count_bytes(T):
    return guards(T)["count_bytes"]


def section_d2(picks=((10,), (17, 11, 1), (6,)), indent=2):
    """Natural inputs, nothing planted: the entities of Wikidata x1-b1 re-serialised as a JSON-lines dump
    (compact, as the dump writes them) with the entities in `pick` pretty-printed (json.dumps indent=2;
    indent=4 reaches 36-space indents whose count byte equals ' ', which Guard B refuses),
    RLE1-encoded as bzip2's front end does, one block (n < 900,000)."""
    import derive as D
    import hashlib
    B = load(("x1", 1))
    raw = D.unrle1(bytes(np.asarray(B.text)))
    objs = []
    for line in raw.split(b"\n"):
        t = line.strip().rstrip(b",")
        if t.startswith(b"{"):
            try:
                objs.append(json.loads(t))
            except ValueError:
                pass
    rows = []
    for pick in picks:
        parts = [(json.dumps(o, indent=indent, ensure_ascii=False) if i in pick
                  else json.dumps(o, ensure_ascii=False, separators=(",", ":"))) + ",\n" for i, o in enumerate(objs)]
        T = rle1_encode("".join(parts).encode())[:900_000]
        Bp = derive_from_text(np.frombuffer(T, np.uint8))
        r = seal_block(Bp)
        rows.append(dict(pretty_entities=list(pick), entities=len(objs), n=len(T), sha256=hashlib.sha256(T).hexdigest(),
                         guards=guards(T),
                         sim_exact_vs_tour=reference_exact(Bp, BC.shipped(Bp)["bands"]),
                         long_hit_flag=r["long_hit_flag"], shipped_interior_bands=r["shipped_interior_bands"],
                         cand_interior_bands=r["cand_interior_bands"], missing_bands=r["missing_bands"],
                         shipped_hits_interior=r["shipped_hits_interior"], cand_hits_interior=r["cand_hits_interior"],
                         missing_hits=r["missing_hits"], fixed_equal=r["fixed_equal"]))
    return rows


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
    res["C"] = section_c(per, cg)
    print("C", json.dumps(res["C"], default=float))
    sys.path.insert(0, os.path.join(HERE, "..", "..", "..", "captures"))
    res["D"] = section_d()
    print("D", json.dumps({k: v for k, v in res["D"].items() if k != "tried"}))
    for t in res["D"]["tried"]:
        print("D try", json.dumps({k: v for k, v in t.items() if k != "examples"}))
    res["D2"] = section_d2()
    for t in res["D2"]:
        print("D2", json.dumps(t))
    os.makedirs(os.path.join(HERE, "out"), exist_ok=True)
    with open(os.path.join(HERE, "out", "fmtqm_check.json"), "w") as f:
        json.dump(res, f, indent=1, default=str)


if __name__ == "__main__":
    main()
