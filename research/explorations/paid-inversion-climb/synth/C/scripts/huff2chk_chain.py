#!/usr/bin/env python3
"""huff2chk_chain.py: independent exactness check of C-huff-2 (SparseStarts, end-of-block chaining).

Checker's own code (does not import the inventor's huff_headers.py / huff_model.py). For each .bz2 file:

1. FULL SCAN (the shipped pre-scan's output, by definition): every bit offset b with the 48 bits at b equal
   to the block magic 0x314159265359 (and, separately, the end-of-stream magic 0x177245385090). numpy,
   chunked, all eight bit phases.
2. CHAIN (the candidate's discovery rule): from bit 0, read 'BZh<level>', then repeatedly parse the item at
   the current bit. A block is parsed in full (header, used map, MTF selectors, delta lengths) and its
   Huffman data decoded symbol by symbol (canonical codes, 50-symbol groups, real selectors) up to EOB; the
   next item starts at the bit after EOB. An end-of-stream item is followed by its 32-bit combined CRC,
   padding to a byte and the next stream header. Per stream, the block CRCs read along the chain are
   folded (rotate-left-1 xor) and compared with the stored combined CRC.
3. Compares the chained block starts with the full scan list (equal sets, equal order; no false magic;
   no block the chain misses), and records per-block geometry for the window and scheduling scripts:
   start/end bit, level, stream, symbols (EOB included), BWT length n, origPtr, nGroups, nSelectors.

    python3 huff2chk_chain.py [x1|dev|heldout|x4scan ...]     # default: x1 dev
    -> out/huff2chk_chain_<tag>.json

x4scan runs only the full scan of corpora/wikidata-x4.bz2 and compares it with four shifted copies of the
x1 chain (x4 is byte-identical to four concatenated copies of x1: checked here too).

synth builds a mixed-level input with Python's bz2 module (three streams at levels 1, 5 and 9, each of
several blocks, deterministic pseudo-text), checks chain == full scan and the combined CRCs, and counts the
window seeds (W 64 KiB, D 256 KiB) that sit in a stream whose level is not 9: the seeds whose level the
sparse scan cannot know without the stream header behind them.
"""
import hashlib
import json
import pathlib
import sys
import time

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[5]
CORPORA = REPO / "corpora"
OUT = HERE / "out"
FILES = {"x1": "wikidata.bz2", "dev": "pic-distinct-dev.bz2", "heldout": "pic-distinct-heldout.bz2",
         "x4": "wikidata-x4.bz2"}
BLOCK_MAGIC = 0x314159265359
END_MAGIC = 0x177245385090
K = 12  # primary LUT width (bits)


def full_scan(data, chunk=1 << 23):
    """All bit offsets of the 48-bit block and end magics (any alignment), ascending."""
    a = np.frombuffer(data, dtype=np.uint8)
    n = len(a)
    blocks, ends = [], []
    for lo in range(0, n, chunk):
        hi = min(n, lo + chunk + 8)
        seg = np.zeros(hi - lo + 8, dtype=np.uint64)
        seg[:hi - lo] = a[lo:hi]
        # 64-bit big-endian word at every byte offset of the segment
        w = np.zeros(hi - lo, dtype=np.uint64)
        for k in range(8):
            w |= seg[k:k + hi - lo] << np.uint64(56 - 8 * k)
        lim = min(chunk, n - lo)  # byte offsets owned by this chunk
        w = w[:lim]
        mask = np.uint64((1 << 48) - 1)
        for s in range(8):
            v = (w << np.uint64(s)) >> np.uint64(16) & mask
            for magic, out in ((BLOCK_MAGIC, blocks), (END_MAGIC, ends)):
                idx = np.nonzero(v == np.uint64(magic))[0]
                for i in idx:
                    bit = 8 * (lo + int(i)) + s
                    if bit + 48 <= 8 * n:
                        out.append(bit)
    return sorted(blocks), sorted(ends)


class Bits:
    """Big-endian bit reader over a byte range, via 32-bit words at each byte offset."""

    def __init__(self, data, lo, hi):
        a = np.zeros(hi - lo + 4, dtype=np.uint32)
        a[:hi - lo] = np.frombuffer(data, dtype=np.uint8, count=hi - lo, offset=lo)
        w = (a[:-3] << 24) | (a[1:-2] << 16) | (a[2:-1] << 8) | a[3:]
        self.w = w.tolist()
        self.base = 8 * lo
        self.limit = 8 * hi

    def get(self, p, k):  # k <= 25 bits at absolute bit p
        q = p - self.base
        return ((self.w[q >> 3] << (q & 7)) & 0xFFFFFFFF) >> (32 - k)


def read_bits(data, p, k):
    """k bits at absolute bit p, big-endian (any k), straight from bytes (header use only)."""
    lo, hi = p >> 3, (p + k + 7) >> 3
    v = int.from_bytes(data[lo:hi], "big")
    return (v >> (8 * (hi - lo) - (p & 7) - k)) & ((1 << k) - 1)


def tables(lens_row, alpha):
    """Canonical bzip2 codes (BZ2_hbAssignCodes): K-bit LUT entries (sym << 5 | len, or -1 = long) and a
    dict of long codes {(len, code): sym}."""
    mn, mx = min(lens_row), max(lens_row)
    code, codes = 0, {}
    for ln in range(mn, mx + 1):
        for s in range(alpha):
            if lens_row[s] == ln:
                codes[s] = (ln, code)
                code += 1
        code <<= 1
    lut = [-1] * (1 << K)
    longc = {}
    for s, (ln, c) in codes.items():
        if ln <= K:
            lo = c << (K - ln)
            e = (s << 5) | ln
            for j in range(lo, lo + (1 << (K - ln))):
                lut[j] = e
        else:
            longc[(ln, c)] = s
    return lut, longc, mx


def decode_block(data, bits, p0, level):
    """Parse the block whose magic is at bit p0; return its record and the bit after EOB."""
    p = p0 + 48
    crc = read_bits(data, p, 32); p += 32
    rand = read_bits(data, p, 1); p += 1
    orig = read_bits(data, p, 24); p += 24
    used16 = read_bits(data, p, 16); p += 16
    n_in_use = 0
    for i in range(16):
        if (used16 >> (15 - i)) & 1:
            n_in_use += bin(read_bits(data, p, 16)).count("1"); p += 16
    alpha = n_in_use + 2
    ng = read_bits(data, p, 3); p += 3
    ns = read_bits(data, p, 15); p += 15
    if not (2 <= ng <= 6) or ns < 1:
        raise ValueError("bad groups/selectors at %d" % p0)
    order, sel = list(range(ng)), []
    for _ in range(ns):
        j = 0
        while read_bits(data, p, 1):
            p += 1
            j += 1
        p += 1
        t = order.pop(j)
        order.insert(0, t)
        sel.append(t)
    sel = sel[:18002]
    lens = []
    for _t in range(ng):
        cur = read_bits(data, p, 5); p += 5
        row = []
        for _i in range(alpha):
            while read_bits(data, p, 1):
                p += 1
                cur += -1 if read_bits(data, p, 1) else 1
                p += 1
            p += 1
            row.append(cur)
        lens.append(row)
    header_end = p
    tabs = [tables(r, alpha) for r in lens]
    eob = alpha - 1
    get = bits.get
    nsym = 0
    n = 0
    run_v = run_k = 0
    gi = 0
    kmask = (1 << K) - 1
    while True:
        if gi >= len(sel):
            raise ValueError("selectors exhausted at %d" % p0)
        lut, longc, mx = tabs[sel[gi]]
        gi += 1
        for _ in range(50):
            e = lut[get(p, K) & kmask]
            if e >= 0:
                s = e >> 5
                p += e & 31
            else:
                v = get(p, 20)
                for ln in range(K + 1, mx + 1):
                    c = v >> (20 - ln)
                    if (ln, c) in longc:
                        s = longc[(ln, c)]
                        p += ln
                        break
                else:
                    raise ValueError("bad code at %d (block %d)" % (p, p0))
            nsym += 1
            if s <= 1:
                run_v += (s + 1) << run_k
                run_k += 1
                continue
            if run_k:
                n += run_v
                run_v = run_k = 0
            if s == eob:
                return dict(start=p0, header_end=header_end, end=p, level=level, crc=crc, rand=rand,
                            orig=orig, alpha=alpha, ngroups=ng, nsel=ns, nsym=nsym, n=n), p
            n += 1


def chain(data, tag):
    """Walk the format from bit 0; every block decoded; returns blocks, end-of-stream positions, streams."""
    nbits = 8 * len(data)
    bits = Bits(data, 0, len(data))
    p = 0
    blocks, eos, streams = [], [], []
    while p < nbits:
        if p % 8 or data[p // 8:p // 8 + 3] != b"BZh" or not (0x31 <= data[p // 8 + 3] <= 0x39):
            raise ValueError("no stream header at bit %d" % p)
        level = data[p // 8 + 3] - 0x30
        p += 32
        combined, first = 0, len(blocks)
        while True:
            m = read_bits(data, p, 48)
            if m == BLOCK_MAGIC:
                rec, p = decode_block(data, bits, p, level)
                rec["stream"] = len(streams)
                blocks.append(rec)
                combined = (((combined << 1) | (combined >> 31)) & 0xFFFFFFFF) ^ rec["crc"]
            elif m == END_MAGIC:
                eos.append(p)
                stored = read_bits(data, p + 48, 32)
                p = (p + 48 + 32 + 7) // 8 * 8
                streams.append(dict(level=level, blocks=len(blocks) - first, combined_ok=stored == combined))
                break
            else:
                raise ValueError("no magic at bit %d" % p)
    return blocks, eos, streams


def run(tag):
    path = CORPORA / FILES[tag]
    data = path.read_bytes()
    t0 = time.time()
    fb, fe = full_scan(data)
    t1 = time.time()
    blocks, eos, streams = chain(data, tag)
    t2 = time.time()
    starts = [b["start"] for b in blocks]
    res = dict(file=str(path.relative_to(REPO)), bytes=len(data), sha256=hashlib.sha256(data).hexdigest(),
               full_scan_block_magics=len(fb), full_scan_end_magics=len(fe), chained_blocks=len(blocks),
               chained_eos=len(eos), streams=len(streams), levels=sorted({s["level"] for s in streams}),
               combined_crc_ok=all(s["combined_ok"] for s in streams),
               chain_equals_full_scan=starts == fb, eos_equal=eos == fe,
               false_block_magics=sorted(set(fb) - set(starts)), missed_by_scan=sorted(set(starts) - set(fb)),
               blocks_ge48_selectors=sum(b["nsel"] >= 48 for b in blocks),
               nsym_all=sum(b["nsym"] for b in blocks), n_all=sum(b["n"] for b in blocks),
               nsym_ge48=sum(b["nsym"] for b in blocks if b["nsel"] >= 48),
               n_ge48=sum(b["n"] for b in blocks if b["nsel"] >= 48),
               end_bit=max(b["end"] for b in blocks), scan_s=round(t1 - t0, 1), chain_s=round(t2 - t1, 1),
               blocks=blocks, eos=eos, stream_rows=streams)
    OUT.mkdir(exist_ok=True)
    (OUT / ("huff2chk_chain_%s.json" % tag)).write_text(json.dumps(res))
    show = {k: v for k, v in res.items() if k not in ("blocks", "eos", "stream_rows")}
    print(tag, json.dumps(show))
    return res


def x4scan():
    x1 = json.loads((OUT / "huff2chk_chain_x1.json").read_text())
    d1 = (CORPORA / FILES["x1"]).read_bytes()
    d4 = (CORPORA / FILES["x4"]).read_bytes()
    fb, fe = full_scan(d4)
    L = 8 * len(d1)
    starts = [c * L + b["start"] for c in range(4) for b in x1["blocks"]]
    eos = [c * L + e for c in range(4) for e in x1["eos"]]
    res = dict(x4_is_four_x1=d4 == d1 * 4, full_scan_block_magics=len(fb), full_scan_end_magics=len(fe),
               chained_blocks=len(starts), chain_equals_full_scan=fb == starts, eos_equal=fe == eos)
    (OUT / "huff2chk_chain_x4scan.json").write_text(json.dumps(res))
    print("x4scan", json.dumps(res))


def synth():
    import bz2
    import random
    rng = random.Random(4242)
    words = [bytes(rng.choice(b"abcdefghijklmnopqrstuvwxyz") for _ in range(rng.randint(2, 9))) for _ in range(5000)]

    def text(nbytes):
        out = bytearray()
        while len(out) < nbytes:
            out += rng.choice(words) + b" "
        return bytes(out[:nbytes])
    parts = [(1, text(450_000)), (5, text(1_400_000)), (9, text(2_500_000))]
    data = b"".join(bz2.compress(t, lv) for lv, t in parts)
    fb, fe = full_scan(data)
    blocks, eos, streams = chain(data, "synth")
    starts = [b["start"] for b in blocks]
    W, D = 64 << 10, 256 << 10
    seeds = [b for b in blocks if (b["start"] // 8) % D < W]
    res = dict(bytes=len(data), streams=[(s["level"], s["blocks"], s["combined_ok"]) for s in streams],
               chain_equals_full_scan=starts == fb, eos_equal=eos == fe, blocks=len(blocks),
               window_seeds=len(seeds), seeds_in_level_lt9_streams=sum(b["level"] < 9 for b in seeds),
               seeds_at_stream_start=sum(b["start"] % 8 == 0 for b in seeds),
               level9_decode_differs=sum(b["orig"] > 10 + 100_000 * b["level"] or b["n"] > 100_000 * b["level"]
                                         for b in blocks),
               decoded_equals_input=bz2.decompress(data) == b"".join(t for _, t in parts))
    (OUT / "huff2chk_chain_synth.json").write_text(json.dumps(res))
    print("synth", json.dumps(res))


if __name__ == "__main__":
    for t in (sys.argv[1:] or ["x1", "dev"]):
        {"x4scan": x4scan, "synth": synth}.get(t, lambda: run(t))()
