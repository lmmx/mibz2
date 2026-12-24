#!/usr/bin/env python3
"""spell_s2_check_replay.py: independent exactness check of S2 `classtape-shipped-loop` (checker, cell-spelling 2).

Build-free (Python 3 + numpy). S2 keeps the shipped single-pass loop and changes only the code alphabet: the chase
writes pi(c) = 2i (i16; inline codes i >= 0, LONG codes i = -1, -2, ...), the LONG test is the sign of the tape value,
the slot is read at slot'[i] (scale-8 address on 2i), the advance is adv[i] (u16) and a LONG word's bytes come from
pre-validated src[i] / adv[i]. This script replays, byte for byte, the shipped Program::emit -> spell_program_page ->
spell_inline_long_body semantics (out_tail_tour.rs:465-521, 818-879; program.rs:140-181) and the S2 renamed loop with
the same control decisions, and compares them:

  A. the 16 shared captures: tour words in output order, a production-like dictionary (literal codes 0..255, short
     words <= 16 B inline with garbage padding, LONG words > 16 B as (start, end) into a deduplicated slab), pages of
     256 codes inside the 96 retained-rank segments (as spell_csp_census.py), dst = the block's exact slice;
  B. a bounded exhaustive domain: every sequence of K <= 4 codes over 15 codes (14 dictionary words and one literal):
     inline words of 0 (count-only), 1, 2, 15 and 16 B; LONG-flagged words of 0, 1, 15 and 16 B (a LONG flag that does
     not mean > 16 B; production never builds one, endpoint/compact_flat.rs:540-569, interval_rle.rs:683-696); LONG
     words of 17, 33, 64, 65 and 300 B; against up to 13 dst limits from below the true length (both must refuse)
     through the tight end (the ChunkHit::Long exit, the 16 B reservation, the exact tail) to slack, at page level,
     and the same sequences as two-page programs (the sequence, then its reverse) at emit level;
  C. the chase side: pi must be injective on codes plus the stop sentinel (stop = min(u32::MAX >> bits, 65535)),
     the sentinel must map to an odd value, all codes of all 233 x1 blocks must fit the i16 tape, and the LONG
     advances the u16 adv table.

Two S2 class rules are replayed: `flag` (class = shipped widths[c] == 255, the faithful rule) and `len` (class =
length > 16, the rule of spell_csp_possible.py; a LONG-flagged word of <= 16 B is then spelled inline from a slot
built out of its slab bytes). Every write is asserted to lie inside the page's dst slice.

    python3 spell_s2_check_replay.py [--json OUT] [--quick]
"""
import csv
import itertools
import json
import random
import struct
import sys
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve()
INV = HERE.parents[3]
REPO = HERE.parents[6]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

INLINE, LONG, PAGE, ANCHORS = 16, 255, 256, 96


EDGE = dict(long_exit=0, tail_codes=0, slow_page=0)   # shipped edge paths exercised (ChunkHit::Long, exact tail)


class Refuse(Exception):
    """Shipped `?` / None: a get_mut range outside dst."""


class Dst:
    """The block's output slice; every write must lie inside [lo, hi) of the current page slice."""

    def __init__(self, n_alloc, fill):
        self.b = bytearray([fill]) * n_alloc
        self.writes = 0

    def write(self, lo, hi, at, data):
        if at < lo or at + len(data) > hi:
            raise AssertionError(f"write [{at}, {at + len(data)}) outside [{lo}, {hi})")
        self.b[at:at + len(data)] = data
        self.writes += 1


# ---------------------------------------------------------------- shipped (out_tail_tour.rs, program.rs)
def long_word(slot, long):
    st, en = struct.unpack_from("<II", slot, 0)
    if not (st <= en <= len(long)):
        raise AssertionError("long_word slice panic")
    return long[st:en]


def ship_body(codes, start_wi, cnt, W, base, hi, d, slots, widths, long, end_max, limit):
    assert d + (cnt - start_wi) * INLINE <= limit
    p, dp = start_wi, d
    while p < cnt:
        w = codes[p]
        ln = widths[w]
        if ln != LONG:
            W.write(base, hi, base + dp, slots[w])          # unconditional 16 B
            dp += ln
            p += 1
            continue
        value = long_word(slots[w], long)
        end = dp + len(value)
        if end > end_max or end + (cnt - p - 1) * INLINE > limit:
            return ("long", p, w, dp)
        W.write(base, hi, base + dp, value)                # bl64 / small copy: exactly [dp, end)
        dp = end
        p += 1
    return ("done", dp)


def ship_page(codes, W, base, hi, slots, widths, long):
    cnt, dst_len = len(codes), hi - base
    d = wi = 0
    if cnt * INLINE <= dst_len:
        while wi < cnt:
            hit = ship_body(codes, wi, cnt, W, base, hi, d, slots, widths, long, dst_len, dst_len)
            if hit[0] == "done":
                return hit[1]
            _, lwi, w, ld = hit
            EDGE["long_exit"] += 1
            b = long_word(slots[w], long)
            if ld + len(b) > dst_len:
                raise Refuse()
            W.write(base, hi, base + ld, b)
            d, wi = ld + len(b), lwi + 1
            if d + (cnt - wi) * INLINE > dst_len:
                break
    if cnt * INLINE > dst_len:
        EDGE["slow_page"] += 1
    EDGE["tail_codes"] += cnt - wi
    for k in range(wi, cnt):
        w = codes[k]
        b = long_word(slots[w], long) if widths[w] == LONG else slots[w][:widths[w]]
        if d + len(b) > dst_len:
            raise Refuse()
        W.write(base, hi, base + d, b)
        d += len(b)
    return d


# ---------------------------------------------------------------- S2 (ClassTape + ClassDict)
def s2_tables(slots, widths, long, rule, rng):
    """pi (code -> i16 tape value), slot'/adv/src keyed by i; None = capture falls back to the shipped path."""
    pi, slotp, adv, src = {}, {}, {}, {}
    ni = nl = 0
    for c in range(len(widths)):
        if widths[c] == LONG:
            st, en = struct.unpack_from("<II", slots[c], 0)
            if not (st <= en <= len(long)):
                return None                                 # validated once at capture
            ln = en - st
            is_long = True if rule == "flag" else ln > INLINE
        else:
            ln, is_long = widths[c], False
        if is_long:
            nl += 1
            i = -nl
            if ln > 0xFFFF:
                return None                                 # u16 adv: fallback
            adv[i], src[i] = ln, st
        else:
            i = ni
            ni += 1
            if widths[c] == LONG:                           # `len` rule: LONG flag with <= 16 B spelled inline
                slotp[i] = bytes(long[st:en]) + bytes(rng.getrandbits(8) for _ in range(INLINE - ln))
            else:
                slotp[i] = slots[c]
            adv[i] = ln
        pi[c] = 2 * i
    if 2 * (ni - 1) > 32767 or -2 * nl < -32768:
        return None                                         # i16 tape: fallback
    return pi, slotp, adv, src


def s2_body(tape, start_wi, cnt, W, base, hi, d, slotp, adv, src, long, end_max, limit):
    assert d + (cnt - start_wi) * INLINE <= limit
    p, dp = start_wi, d
    while p < cnt:
        v = tape[p]
        assert v % 2 == 0
        i = v >> 1
        if v >= 0:                                          # test/js on the code itself
            W.write(base, hi, base + dp, slotp[i])
            dp += adv[i]
            p += 1
            continue
        ln = adv[i]
        end = dp + ln
        if end > end_max or end + (cnt - p - 1) * INLINE > limit:
            return ("long", p, i, dp)
        W.write(base, hi, base + dp, long[src[i]:src[i] + ln])
        dp = end
        p += 1
    return ("done", dp)


def s2_page(tape, W, base, hi, slotp, adv, src, long):
    cnt, dst_len = len(tape), hi - base
    d = wi = 0
    if cnt * INLINE <= dst_len:
        while wi < cnt:
            hit = s2_body(tape, wi, cnt, W, base, hi, d, slotp, adv, src, long, dst_len, dst_len)
            if hit[0] == "done":
                return hit[1]
            _, lwi, i, ld = hit
            b = long[src[i]:src[i] + adv[i]]
            if ld + len(b) > dst_len:
                raise Refuse()
            W.write(base, hi, base + ld, b)
            d, wi = ld + len(b), lwi + 1
            if d + (cnt - wi) * INLINE > dst_len:
                break
    for k in range(wi, cnt):
        v = tape[k]
        i = v >> 1
        b = slotp[i][:adv[i]] if v >= 0 else long[src[i]:src[i] + adv[i]]
        if d + len(b) > dst_len:
            raise Refuse()
        W.write(base, hi, base + d, b)
        d += len(b)
    return d


# ---------------------------------------------------------------- emit (program.rs:140-181)
def emit(pages, total, page_fn, fill):
    """pages: code (or tape) lists in final order; dst = exact slice of `total` bytes. Returns (dst bytes, d) or
    ('refuse', None)."""
    W = Dst(total, fill)
    d = 0
    try:
        for pg in pages:
            d += page_fn(pg, W, d, total)
    except Refuse:
        return "refuse", None, W.writes
    return bytes(W.b), d, W.writes


def build_dict(words, rng):
    """Production-like dictionary: literals 0..255, other words interned by content, LONG > 16 B into a slab."""
    slots = [bytes([c]) + bytes(15) for c in range(256)]
    widths = [1] * 256
    long, index, lpos, codes = bytearray(), {}, {}, []
    for w in words:
        if len(w) == 1:
            codes.append(w[0])
            continue
        c = index.get(w)
        if c is None:
            c = len(slots)
            index[w] = c
            if len(w) <= INLINE:
                slots.append(w + bytes(rng.getrandbits(8) for _ in range(INLINE - len(w))))
                widths.append(len(w))
            else:
                st = lpos.get(w)
                if st is None:
                    st = len(long)
                    long += w
                    lpos[w] = st
                slots.append(struct.pack("<II", st, st + len(w)) + bytes(rng.getrandbits(8) for _ in range(8)))
                widths.append(LONG)
        codes.append(c)
    return slots, widths, bytes(long), codes


def pages_of(B):
    """Pages of 256 codes inside the 96 retained-rank segments (spell_csp_census.py's model)."""
    m = len(B.wlen)
    thin = np.asarray(B.thin)
    rank = np.cumsum(thin) - 1
    d = rank[np.asarray(B.S)]
    root = int(d[0])
    anchors = {(root + (k * m) // ANCHORS) % m for k in range(ANCHORS)}
    starts = np.flatnonzero(np.isin(d, np.fromiter(anchors, dtype=np.int64)))
    if starts[0] != 0:
        starts = np.concatenate([[0], starts])
    ends = np.concatenate([starts[1:], [m]])
    out = []
    for s, e in zip(starts.tolist(), ends.tolist()):
        for p in range(s, e, PAGE):
            out.append((p, min(p + PAGE, e)))
    return out


def run_captures(quick, rng):
    res = []
    for b in blocks():
        B = load(b)
        text = bytes(np.asarray(B.text))
        tt = text + text
        off = np.asarray(B.off).tolist()
        wl = np.asarray(B.wlen).tolist()
        words = [tt[o:o + w] for o, w in zip(off, wl)]
        slots, widths, long, codes = build_dict(words, rng)
        ranges = pages_of(B)
        if quick:
            ranges = ranges[:40]
        assert ranges[0][0] == 0 and all(a[1] == z[0] for a, z in zip(ranges, ranges[1:]))
        pg = [codes[a:z] for a, z in ranges]
        total = sum(wl[:ranges[-1][1]])
        ship = emit(pg, total, lambda p, W, d, hi: ship_page(p, W, d, hi, slots, widths, long), 0xA5)
        row = dict(block=f"{b[0]}-b{b[1]}", m=sum(len(p) for p in pg), n=total, codes=len(widths),
                   long_codes=sum(1 for x in widths if x == LONG), max_word=max(wl))
        want = tt[off[0]:off[0] + total]                    # tour words are contiguous in output order
        row["ship_exact"] = ship[0] != "refuse" and ship[1] == total and ship[0] == want
        for rule in ("flag", "len"):
            t = s2_tables(slots, widths, long, rule, rng)
            assert t is not None
            pi, slotp, adv, src = t
            tape = [[pi[c] for c in p] for p in pg]
            s2 = emit(tape, total, lambda p, W, d, hi: s2_page(p, W, d, hi, slotp, adv, src, long), 0xA5)
            row[f"s2_{rule}_same_bytes"] = s2[0] == ship[0] and s2[1] == ship[1]
            row[f"s2_{rule}_same_writes"] = s2[2] == ship[2]
            row[f"tape_range_{rule}"] = [min(min(p) for p in tape), max(max(p) for p in tape)]
        res.append(row)
        print(json.dumps(row), flush=True)
    print("capture edge paths (shipped):", json.dumps(EDGE), flush=True)
    return res


def exhaustive(rng, K):
    """Every sequence of K <= 4 codes over a 14-word dictionary with RLE1-edit cases, against 13 limits."""
    # (length, LONG flag): inline 0 (count-only), 1, 2, 15, 16; LONG-flagged 0, 1, 15, 16 (edited); LONG 17..300
    spec = [(0, False), (1, False), (2, False), (15, False), (16, False), (0, True), (1, True), (15, True), (16, True),
            (17, True), (33, True), (64, True), (65, True), (300, True)]
    slots = [bytes([c]) + bytes(15) for c in range(256)]
    widths = [1] * 256
    long = bytearray()
    word = {}
    for ln, fl in spec:
        c = len(slots)
        body = bytes(rng.getrandbits(8) for _ in range(ln))
        word[c] = body
        if fl:
            st = len(long)
            long += body
            slots.append(struct.pack("<II", st, st + ln) + bytes(rng.getrandbits(8) for _ in range(8)))
            widths.append(LONG)
        else:
            slots.append(body + bytes(rng.getrandbits(8) for _ in range(INLINE - ln)))
            widths.append(ln)
    long = bytes(long)
    codes_used = list(range(256, len(slots))) + [65]              # + one literal
    for c in range(256):
        word[c] = bytes([c])
    tabs = {r: s2_tables(slots, widths, long, r, rng) for r in ("flag", "len")}
    st = dict(cases=0, ship_refuse=0, ship_ok=0, mismatch_flag=0, mismatch_len=0, writes_differ_flag=0,
              emit_cases=0, emit_mismatch=0)
    e0 = dict(EDGE)
    first_bad = None
    for k in range(1, K + 1):
        for seq in itertools.product(codes_used, repeat=k):
            seq = list(seq)
            T = sum(len(word[c]) for c in seq)
            limits = sorted({max(0, T - 1), T, T + 1, T + 15, T + 16, T + 17, T + 31, T + 48,
                             max(T, 16 * k) - 1, max(T, 16 * k), max(T, 16 * k) + 15, 16 * k + 64, T + 400})
            for lim in limits:
                st["cases"] += 1
                Ws = Dst(lim + 8, 0x5A)
                try:
                    ds = ship_page(seq, Ws, 0, lim, slots, widths, long)
                    rs = ("ok", ds, bytes(Ws.b[:ds]))
                    st["ship_ok"] += 1
                except Refuse:
                    rs = ("refuse",)
                    st["ship_refuse"] += 1
                if rs[0] == "ok" and rs[2] != b"".join(word[c] for c in seq):
                    raise AssertionError(("shipped wrong", seq, lim))
                for rule in ("flag", "len"):
                    pi, slotp, adv, src = tabs[rule]
                    W2 = Dst(lim + 8, 0x5A)
                    try:
                        d2 = s2_page([pi[c] for c in seq], W2, 0, lim, slotp, adv, src, long)
                        r2 = ("ok", d2, bytes(W2.b[:d2]))
                    except Refuse:
                        r2 = ("refuse",)
                    if r2 != rs:
                        st[f"mismatch_{rule}"] += 1
                        first_bad = first_bad or (rule, seq, lim, rs[:2], r2[:2])
                    if rule == "flag" and rs[0] == "ok" and (W2.writes != Ws.writes or W2.b != Ws.b):
                        st["writes_differ_flag"] += 1
                        first_bad = first_bad or ("flag-writes", seq, lim)
            # emit level: the sequence as page 1 and its reverse as page 2 of one exact block slice
            pages = [seq, seq[::-1]]
            total = 2 * T
            a = emit(pages, total, lambda p, W, d, hi: ship_page(p, W, d, hi, slots, widths, long), 0x33)
            for rule in ("flag", "len"):
                pi, slotp, adv, src = tabs[rule]
                b2 = emit([[pi[c] for c in p] for p in pages], total,
                          lambda p, W, d, hi: s2_page(p, W, d, hi, slotp, adv, src, long), 0x33)
                st["emit_cases"] += 1
                if a[:2] != b2[:2]:
                    st["emit_mismatch"] += 1
                    first_bad = first_bad or ("emit", rule, seq)
            if a[0] != "refuse" and a[0] != b"".join(word[c] for c in pages[0] + pages[1]):
                raise AssertionError(("shipped emit wrong", seq))
    st["first_bad"] = first_bad
    st.update({f"shipped_{k}": EDGE[k] - e0[k] for k in EDGE})
    return st


def chase_side():
    """pi injective on codes + stop, odd sentinel, i16 tape and code space on all 233 x1 blocks (block-costs)."""
    rows = [r for r in csv.DictReader(open(REPO / "research/cost-map/results/block-costs.tsv"), delimiter="\t")
            if r["is_open"] == "1"]
    worst = dict(codes=0, longc=0, ratio_signed_field=0.0, tape_max=0, tape_min=0)
    for r in rows:
        m = int(r["m"])
        bits = (m - 1).bit_length()
        stop = min((2 ** 32 - 1) >> bits, 65535)
        codes = 256 + int(r["bands_short"]) + int(r["bands_long"])
        nl = int(r["bands_long"])
        ni = codes - nl
        assert codes <= stop                                # capture's own refusal bound
        pis = [2 * i for i in range(ni)] + [-2 * (j + 1) for j in range(nl)]
        pi_stop = 1                                         # odd: never a code
        assert len(set(pis)) == len(pis) and pi_stop not in pis and all(v % 2 == 0 for v in pis)
        worst["codes"] = max(worst["codes"], codes)
        worst["longc"] = max(worst["longc"], nl)
        worst["tape_max"] = max(worst["tape_max"], 2 * (ni - 1))
        worst["tape_min"] = min(worst["tape_min"], -2 * nl)
        worst["ratio_signed_field"] = max(worst["ratio_signed_field"], codes / 2 ** (31 - bits))
    worst["blocks"] = len(rows)
    worst["i16_ok"] = worst["tape_max"] <= 32767 and worst["tape_min"] >= -32768
    return worst


def main():
    quick = "--quick" in sys.argv
    rng = random.Random(20261224)
    t0 = time.time()
    out = dict(chase_side=chase_side())
    print("chase side:", json.dumps(out["chase_side"]), flush=True)
    out["exhaustive"] = exhaustive(rng, 3 if quick else 4)
    print("exhaustive:", json.dumps(out["exhaustive"]), f"({time.time() - t0:.0f} s)", flush=True)
    out["captures"] = run_captures(quick, rng)
    ok = all(r["ship_exact"] and r["s2_flag_same_bytes"] and r["s2_flag_same_writes"] and r["s2_len_same_bytes"]
             for r in out["captures"])
    out["captures_all_identical"] = ok
    print(f"captures: {sum(1 for r in out['captures'] if r['s2_flag_same_bytes'])}/{len(out['captures'])} flag rule "
          f"identical (bytes and write count), {sum(1 for r in out['captures'] if r['s2_len_same_bytes'])}/"
          f"{len(out['captures'])} len rule identical bytes; shipped exact {sum(r['ship_exact'] for r in out['captures'])}"
          f"; all {ok} ({time.time() - t0:.0f} s)")
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
