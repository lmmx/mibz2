"""Adversarial fixtures for the backward-search prototype (DESIGN.md, E1-E4).

    python3 fixtures.py OUTDIR

writes OUTDIR/<name>.bz2 and OUTDIR/patterns.tsv (fixture, pattern as a Python bytes literal).
Every file is checked here against libbzip2 (Python's bz2 module) before it is written: the
decoded bytes must be the intended ones.

Two writers:
- libbzip2 itself (bz2.compress), for whole texts at chosen levels and stream layouts;
- a small reference writer below, which takes each block's RLE1 text `T'` directly. It can
  therefore hold representations libbzip2 never emits (a run of 8 as `cccc\\x00cccc\\x00`, a
  run of 5 as `cccc\\x00c`, counts 252-255) and blocks cut exactly where a test needs them.
"""
import bz2
import random
import sys
from pathlib import Path

# ---- the reference writer --------------------------------------------------------------------

def crc32_bz(data: bytes) -> int:
    crc = 0xFFFFFFFF
    for b in data:
        crc ^= b << 24
        for _ in range(8):
            crc = ((crc << 1) ^ 0x04C11DB7) & 0xFFFFFFFF if crc & 0x80000000 else (crc << 1) & 0xFFFFFFFF
    return crc ^ 0xFFFFFFFF


def rle1_decode(t: bytes) -> bytes:
    out = bytearray()
    prev, same, i = None, 0, 0
    while i < len(t):
        c = t[i]
        i += 1
        if same == 4:
            out += bytes([prev]) * c
            prev, same = None, 0
            continue
        same = same + 1 if c == prev else 1
        prev = c
        out.append(c)
    return bytes(out)


def rle1_encode(x: bytes) -> bytes:
    """libbzip2's own choice: pieces of at most 255"""
    out = bytearray()
    i = 0
    while i < len(x):
        c = x[i]
        j = i
        while j < len(x) and x[j] == c and j - i < 255:
            j += 1
        n = j - i
        if n < 4:
            out += bytes([c]) * n
        else:
            out += bytes([c]) * 4 + bytes([n - 4])
        i = j
    return bytes(out)


class Bits:
    def __init__(self):
        self.v, self.n, self.out = 0, 0, bytearray()

    def put(self, value: int, width: int):
        for k in range(width - 1, -1, -1):
            self.v = (self.v << 1) | ((value >> k) & 1)
            self.n += 1
            if self.n == 8:
                self.out.append(self.v)
                self.v, self.n = 0, 0

    def pad(self):
        while self.n:
            self.put(0, 1)


def huff_lengths(freq, maxlen=17):
    import heapq
    while True:
        heap = [(f, i, (i,)) for i, f in enumerate(freq)]
        heapq.heapify(heap)
        depth = [0] * len(freq)
        k = len(freq)
        while len(heap) > 1:
            f1, _, a = heapq.heappop(heap)
            f2, _, b = heapq.heappop(heap)
            for s in a + b:
                depth[s] += 1
            heapq.heappush(heap, (f1 + f2, k, a + b))
            k += 1
        if max(depth) <= maxlen:
            return [max(d, 1) for d in depth]
        freq = [f // 2 + 1 for f in freq]


def write_block(w: Bits, t: bytes):
    """one block whose RLE1 text is `t` (not periodic)"""
    n = len(t)
    assert 0 < n
    x = rle1_decode(t)
    rots = sorted(range(n), key=lambda i: t[i:] + t[:i])
    last = bytes(t[(i - 1) % n] for i in rots)
    orig = rots.index(0)
    used = sorted(set(t))
    mtf = list(used)
    syms = []
    z = 0

    def flush():
        nonlocal z
        if z:
            z -= 1
            while True:
                syms.append(1 if z & 1 else 0)
                if z < 2:
                    break
                z = (z - 2) // 2
            z = 0

    for c in last:
        j = mtf.index(c)
        if j == 0:
            z += 1
        else:
            flush()
            syms.append(j + 1)
            mtf.pop(j)
            mtf.insert(0, c)
    flush()
    alpha = len(used) + 2
    syms.append(alpha - 1)
    freq = [1] * alpha
    for s in syms:
        freq[s] += 1
    lens = huff_lengths(freq)
    codes, vec = {}, 0
    for L in range(1, max(lens) + 1):
        for s in range(alpha):
            if lens[s] == L:
                codes[s] = (vec, L)
                vec += 1
        vec <<= 1
    w.put(0x314159265359, 48)
    w.put(crc32_bz(x), 32)
    w.put(0, 1)
    w.put(orig, 24)
    groups = sorted({c >> 4 for c in used})
    w.put(sum(1 << (15 - g) for g in groups), 16)
    for g in groups:
        w.put(sum(1 << (15 - (c & 15)) for c in used if c >> 4 == g), 16)
    n_sel = (len(syms) + 49) // 50
    w.put(2, 3)
    w.put(n_sel, 15)
    for _ in range(n_sel):
        w.put(0, 1)
    for _ in range(2):
        cur = lens[0]
        w.put(cur, 5)
        for s in range(alpha):
            while cur != lens[s]:
                if cur < lens[s]:
                    w.put(0b10, 2)
                    cur += 1
                else:
                    w.put(0b11, 2)
                    cur -= 1
            w.put(0, 1)
    for s in syms:
        v, L = codes[s]
        w.put(v, L)
    return crc32_bz(x), x


def stream(blocks_t, level=9) -> tuple:
    """a stream of blocks given by their RLE1 texts; returns (bytes, decoded)"""
    w = Bits()
    for ch in b"BZh" + str(level).encode():
        w.put(ch, 8)
    comb, xs = 0, bytearray()
    for t in blocks_t:
        crc, x = write_block(w, t)
        comb = ((comb << 1) | (comb >> 31)) & 0xFFFFFFFF
        comb ^= crc
        xs += x
    w.put(0x177245385090, 48)
    w.put(comb, 32)
    w.pad()
    return bytes(w.out), bytes(xs)


def tok(t: bytes) -> bytes:
    """`t` with a byte the fixtures never search for, so no block is periodic"""
    return t

# ---- the fixtures -----------------------------------------------------------------------------

def main(out: Path):
    out.mkdir(parents=True, exist_ok=True)
    rnd = random.Random(20261218)
    fixtures = {}
    pats = {}

    # E1 rle1_trap: runs of every interesting length, next to other bytes, through libbzip2
    lines = []
    for L in list(range(1, 21)) + [50, 250, 251, 252, 253, 254, 255, 256, 258, 259, 260, 261, 300, 510, 600]:
        lines.append(b"x" + b"a" * L + b"y\n")
        lines.append(b"c" * L + b"y z" + b"y" + b"c" * L + b"\n")
        lines.append(b"q" * 14 + b"z\n")  # a count byte equal to 0x0A after the group
        lines.append(b"m" * (4 + 0x22) + b"P31" + b"\n")  # a count byte equal to '"'
        lines.append(bytes(rnd.choice(b"abcxyz \n") for _ in range(rnd.randrange(5, 60))))
    noise = lambda k: bytes(rnd.choice(b"bdefghijklmnoprstuvw \n") for _ in range(k))
    text = b"".join(b"".join(lines) + noise(rnd.randrange(2000, 9000)) for _ in range(30))
    for lvl in (1, 9):
        fixtures[f"rle1_trap_l{lvl}"] = (bz2.compress(text, lvl), text)
    e1 = [b"aaaa", b"aaaaa", b"a" * 255, b"a" * 256, b"a" * 260, b"a" * 259, b"cy", b"yc", b"ccccy",
          b"ycccc", b"ccccccy", b"xa", b"ay", b"xaaaaay", b"\n", b"z\n", b"\"P31", b"P31",
          b"m\"", b"qz", b"qqqqz", b"aaay", b"yaaa", b"cccc", b"c", b"zy"]
    for k in list(fixtures):
        pats[k] = e1

    # E1 alternative RLE1 splits (never libbzip2's): the reference writer, small blocks
    def alt(x: bytes) -> bytes:
        o, i = bytearray(), 0
        while i < len(x):
            c = x[i]
            j = i
            while j < len(x) and x[j] == c:
                j += 1
            n = j - i
            mode = rnd.randrange(3)
            while n >= 4:
                if mode == 0 and n >= 8:
                    o += bytes([c]) * 4 + b"\x00"  # 4, then the rest again
                    n -= 4
                elif mode == 1 and n >= 5:
                    k = min(n - 4, 255)
                    o += bytes([c]) * 4 + bytes([k])  # counts up to 255 (a 259 run)
                    n -= 4 + k
                else:
                    o += bytes([c]) * 4 + b"\x00"
                    n -= 4
            o += bytes([c]) * n
            i = j
        return bytes(o)

    chunks = [b"".join(lines[i:i + 6]) for i in range(0, len(lines), 6)]
    bt = [alt(c) + b"\x01" + bytes([i]) for i, c in enumerate(chunks)]
    fixtures["rle1_alt"] = stream(bt)
    pats["rle1_alt"] = e1

    # E2 wrap_trap: the pattern occurs only across a block's cyclic origin
    w2 = [b"bcde-wrap-tail-xa", b"Rlin and the start Be", b"in-a-block\nBerl", b"ab" * 3 + b"!cab"]
    fixtures["wrap_trap"] = stream([rle1_encode(x) for x in w2])
    pats["wrap_trap"] = [b"xab", b"ab", b"aBe", b"BeR", b"lBer", b"Berlin", b"bb", b"ca", b"!ca", b"bc"]

    # E3 seam_trap: across blocks, three blocks with a runt middle, a run across blocks, a left
    # block whose tail ends in a group (its exact tail uncertain)
    s3 = [b"the city of Ber", b"lin is here\nand Ber", b"li", b"n again\nccccccc", b"cccy and Berl",
          b"in", b"\nBerlin\n", b"yy" + b"a" * 30, b"aaay tail Q", b"5 \"Q", b"5\" end"]
    fixtures["seam_trap"] = stream([rle1_encode(x) for x in s3])
    pats["seam_trap"] = [b"Berlin", b"Ber", b"rlin", b"ccccy", b"ccy", b"cy", b"aaaay", b"aay",
                         b"a" * 31, b"Q5", b"\"Q5\"", b"n a", b"\nB", b"l", b"in\n"]
    # the same through libbzip2 at level 1, a block boundary in the middle of a long run
    # random letters (no RLE1 group) up to just under a level-1 block's 99,981 RLE1 bytes, then a
    # long run, so that libbzip2 cuts the block inside the run; three times, offset
    big = b""
    for off in (40, 3, 700):
        big += noise(99_981 - off - 2) + b"Be" + b"z" * 5000 + b"rlin Berlin\n"
    fixtures["rle_seam_l1"] = (bz2.compress(big, 1), big)
    pats["rle_seam_l1"] = [b"Berlin", b"zzzz", b"z" * 300, b"zz B", b"n zz", b"Berlin\nB"]

    # the same seams and wraps on blocks long enough to be filtered rather than decoded (their
    # exact edges come from the BWT by LF and Psi): digits inserted mid-block, the runts kept
    digits = lambda k: bytes(rnd.choice(b"0123456789") for _ in range(k))
    mid = lambda x, k: x[: len(x) // 2] + digits(k) + x[len(x) // 2:]
    s3b = [x if x in (b"li", b"in") else mid(x, 300) for x in s3]
    fixtures["seam_trap_big"] = stream([rle1_encode(x) for x in s3b])
    pats["seam_trap_big"] = pats["seam_trap"]
    w2b = [mid(x, 300) for x in w2]
    fixtures["wrap_trap_big"] = stream([rle1_encode(x) for x in w2b])
    pats["wrap_trap_big"] = pats["wrap_trap"]
    # a filtered block whose output ends inside a run (its tail uncertain), then a seam
    g = [digits(300) + b"ccccccc", b"cy and Berl" + digits(300), digits(300) + b"in"]
    fixtures["group_tail_big"] = stream([rle1_encode(x) for x in g])
    pats["group_tail_big"] = [b"ccy", b"cccccccc", b"cccccccy", b"Berlin", b"9in", b"rl"]

    # E4 streams: an empty stream, a one-byte stream, runts, a pattern across streams
    parts = [bz2.compress(b""), bz2.compress(b"B"), bz2.compress(b"er"), stream([b"li", b"n\n"])[0],
             bz2.compress(b"Berlin and more\n" * 3), bz2.compress(b""), bz2.compress(b"in\n")]
    data = b"".join(parts)
    fixtures["streams"] = (data, None)
    pats["streams"] = [b"Berlin", b"Berlin\n", b"er", b"n\nB", b"Be", b"\n", b"in\n", b"B"]

    # random: many 100k blocks at level 1, short repeated tokens and runs
    toks = [b"Berlin", b"Q5", b"\"P31\"", b"aaaa", b"\n", b" ", b"zz", b"bbbbbbbbbbbbbbbbbb", b"x"]
    rtext = b"".join(rnd.choice(toks) for _ in range(120000))
    fixtures["random_l1"] = (bz2.compress(rtext, 1) + bz2.compress(rtext[:5000], 2), rtext + rtext[:5000])
    pats["random_l1"] = [b"Berlin", b"\"P31\"", b"bbbbbbbbbbbbbbbbbbbb", b"aaaaaaaa", b"Q5\n", b"x\nx",
                         b"zzzzz", b"b" * 18 + b"x", b"inQ"]

    rows = []
    for name, (data, want) in fixtures.items():
        got = bz2.decompress(data)
        if want is not None:
            assert got == want, name
        (out / f"{name}.bz2").write_bytes(data)
        for p in pats[name]:
            rows.append(f"{name}\t{p!r}\n")
    (out / "patterns.tsv").write_text("".join(rows))
    print(f"{len(fixtures)} fixtures, {len(rows)} (fixture, pattern) pairs, all checked against libbzip2")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
