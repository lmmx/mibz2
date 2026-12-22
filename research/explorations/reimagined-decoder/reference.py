"""Executable reference for the three reimagined decoders, on tiny bzip2-shaped blocks.

Each decoder starts from what a bzip2 block actually gives the decoder: the BWT column L,
the primary row p and the expected block CRC (here produced by a toy encoder: RLE1, then
the rotation BWT bzip2 uses). Huffman and MTF/RLE2 are lossless relabellings of L and are
charged identically to every arm, so they are not repeated here.

    python3 -I research/explorations/reimagined-decoder/reference.py

prints, for each block and each algorithm, what is computed in which order and the
operation counts the kill tests charge, and asserts byte-exact output and CRC.

Algorithms:
  today        Open: contract thick runs (w > LIMIT), wire Psi_R, chase the tour writing
               one code per visit, spell words in tour order, settle RLE1 + CRC in order.
  places       P: learn every retained row's text offset first (a length-only chase), then
               emit words in row (dictionary) order straight to their final offsets.
  phrases      Q: describe the output as a copy program (literals + back-references)
               derived from the BWT, then execute the program; no word dictionary.
  settled      S: inverse, RLE1 and CRC as one computation: each distinct word carries its
               RLE1 transfer and its CRC; output and block CRC are assembled per piece.
"""

from __future__ import annotations

import sys
from collections import Counter

LIMIT = 1  # toy blocks: runs wider than LIMIT are eliminated (production uses 16)
LONG = 4  # toy LONG word threshold (production: > 16 B)

# --- format pieces -------------------------------------------------------------------

_T = []
for i in range(256):
    c = i << 24
    for _ in range(8):
        c = ((c << 1) ^ 0x04C11DB7) & 0xFFFFFFFF if c & 0x80000000 else (c << 1) & 0xFFFFFFFF
    _T.append(c)


def crc_update(crc: int, data: bytes) -> int:
    """Running (uncomplemented) CRC-32/BZIP2 register."""
    for b in data:
        crc = ((crc << 8) & 0xFFFFFFFF) ^ _T[((crc >> 24) ^ b) & 0xFF]
    return crc


def bzip_crc(data: bytes) -> int:
    return crc_update(0xFFFFFFFF, data) ^ 0xFFFFFFFF


def rle1_encode(src: bytes) -> bytes:
    out, i = bytearray(), 0
    while i < len(src):
        j = i
        while j < len(src) and src[j] == src[i] and j - i < 255 + 4:
            j += 1
        w = j - i
        if w >= 4:
            out += bytes([src[i]]) * 4 + bytes([w - 4])
        else:
            out += src[i:j]
        i = j
    return bytes(out)


class Rle1:
    """bzip2's RLE1 decoder as an explicit state machine (byte phase, streak, pending)."""

    def __init__(self):
        self.last, self.streak, self.pending = -1, 0, False

    def feed(self, data: bytes, out: bytearray) -> None:
        for b in data:
            if self.pending:
                out += bytes([self.last]) * b
                self.pending, self.streak, self.last = False, 0, -1
                continue
            out.append(b)
            if b == self.last:
                self.streak += 1
            else:
                self.last, self.streak = b, 1
            if self.streak == 4:
                self.pending = True

    def state(self):
        return (self.last, self.streak, self.pending)


def bwt(t: bytes):
    n = len(t)
    rows = sorted(range(n), key=lambda i: t[i:] + t[:i])
    return bytes(t[(i - 1) % n] for i in rows), rows.index(0)


# --- shared structure: what the decoder must discover from (L, p) --------------------


def psi_of(L: bytes):
    """psi[F row] = L position (stable counting). One pass over L, one scatter per row."""
    counts = Counter(L)
    base, acc = {}, 0
    for c in range(256):
        base[c] = acc
        acc += counts.get(c, 0)
    cur = dict(base)
    psi = [0] * len(L)
    F = bytes(sorted(L))
    for pos, c in enumerate(L):
        psi[cur[c]] = pos
        cur[c] += 1
    return psi, F


def contract(L: bytes, p: int):
    """Open's constructor, as a specification: keep rows of thin runs (w <= LIMIT) and p,
    and give each kept row its first return under Psi and its return word."""
    n = len(L)
    psi, F = psi_of(L)
    kept = [False] * n
    i = 0
    while i < n:
        j = i + 1
        while j < n and L[j] == L[i]:
            j += 1
        if j - i <= LIMIT:
            for r in range(i, j):
                kept[r] = True
        i = j
    kept[p] = True
    rows = [r for r in range(n) if kept[r]]
    idx = {r: k for k, r in enumerate(rows)}
    nxt, words, eliminated_visits = [], [], 0
    for r in rows:
        w = bytearray([F[r]])
        x = psi[r]
        while not kept[x]:
            w.append(F[x])
            x = psi[x]
            eliminated_visits += 1
        nxt.append(idx[x])
        words.append(bytes(w))
    return {"psi": psi, "F": F, "rows": rows, "next": nxt, "words": words, "s": idx[p],
            "n": n, "m": len(rows), "elim": eliminated_visits}


def tour(st):
    """The chase: visits from s until n pre-RLE1 bytes are spelled (a periodic block repeats
    its cycle: the visit count can exceed m)."""
    k, spelled, visits = st["s"], 0, []
    while spelled < st["n"]:
        visits.append(k)
        spelled += len(st["words"][k])
        k = st["next"][k]
    return visits


# --- the four decoders ----------------------------------------------------------------


def today(L, p):
    st = contract(L, p)
    codes = tour(st)  # one u16 code per visit, written in tour order
    pre = bytearray()
    for k in codes:  # spelling: gather words, sequential writes
        pre += st["words"][k]
    pre = pre[: st["n"]]
    out = bytearray()
    r = Rle1()
    r.feed(pre, out)  # settle in text order, fused with CRC
    ops = {"hops": len(codes), "codes": len(codes), "seq_writes": len(codes),
           "scatter_writes": 0, "settle_bytes": len(out), "crc_combines": 0}
    return bytes(out), ops, st


def places(L, p):
    """P: offsets first. The chase carries a running length and stores off[k] at row k;
    emission then runs k = 0..m-1 in row order and scatters word k to off[k]."""
    st = contract(L, p)
    visits = tour(st)
    if len(visits) != st["m"]:
        # A periodic block visits some rows more than once: a row has several offsets, so
        # off[k] is not a function. P must detect the repeat and fall back (or emit one
        # period and copy it), which is a second mechanism, not P.
        return None, {"refused": f"{len(visits)} visits > m = {st['m']} (periodic)"}, st
    off, acc = [0] * st["m"], 0
    for k in visits:
        off[k] = acc  # random store into a row-indexed array
        acc += len(st["words"][k])
    pre = bytearray(acc)
    for k in range(st["m"]):  # row-order emission: sequential reads, scattered writes
        w = st["words"][k]
        pre[off[k]: off[k] + len(w)] = w
    pre = pre[: st["n"]]
    out = bytearray()
    Rle1().feed(pre, out)  # settle needs text order: a separate pass over the block
    ops = {"hops": len(visits), "codes": 0, "seq_writes": 0, "scatter_writes": st["m"],
           "offset_stores": st["m"], "settle_bytes": len(out), "settle_pass": "separate"}
    return bytes(out), ops, st


def phrases(L, p):
    """Q: a copy program. To name a copy source the decoder needs text positions; from
    (L, p) the only anchored position is p, so it must walk Psi (n hops) to label rows,
    then parse greedily (a toy LZ77 on the labelled text) and execute."""
    psi, F = psi_of(L)
    n = len(L)
    pos, r = [0] * n, p
    text = bytearray()
    for j in range(n):  # n dependent hops: the discovery cost
        pos[r] = j
        text.append(F[r])
        r = psi[r]
    prog, i = [], 0
    while i < n:  # greedy longest earlier match (quadratic: fine for toys)
        best = (0, 0)
        for s in range(i):
            l = 0
            while i + l < n and text[s + l] == text[i + l]:
                l += 1
            if l > best[0]:
                best = (l, s)
        if best[0] >= 3:
            prog.append(("copy", best[1], best[0]))
            i += best[0]
        else:
            prog.append(("lit", text[i]))
            i += 1
    pre = bytearray()
    for op in prog:
        if op[0] == "lit":
            pre.append(op[1])
        else:
            for t in range(op[2]):  # overlap-safe
                pre.append(pre[op[1] + t])
    out = bytearray()
    Rle1().feed(pre, out)
    ops = {"hops": n, "commands": len(prog),
           "copies": sum(1 for o in prog if o[0] == "copy"), "settle_bytes": len(out)}
    return bytes(out), ops, None


def gf_mulx8n(crc: int, nbytes: int) -> int:
    """Advance an uncomplemented register over nbytes zero bytes (x^(8 nbytes) mod P)."""
    return crc_update(crc, bytes(nbytes))


def settled(L, p):
    """S: per distinct (word, incoming RLE1 state) a precomputed expansion length, exit
    state and zero-seeded CRC; the block CRC is assembled piece by piece:
    reg = shift(reg, len) xor crc0(piece). Bytes are still written once."""
    st = contract(L, p)
    visits = tour(st)
    memo, combines = {}, 0
    reg, state = 0xFFFFFFFF, (-1, 0, False)
    out = bytearray()
    left = st["n"]
    for k in visits:
        w = st["words"][k][:left]
        left -= len(w)
        key = (w, state)
        if key not in memo:
            r = Rle1()
            r.last, r.streak, r.pending = state
            e = bytearray()
            r.feed(w, e)
            memo[key] = (bytes(e), r.state(), crc_update(0, e))
        e, state, c0 = memo[key]
        out += e
        reg = gf_mulx8n(reg, len(e)) ^ c0  # one combine per piece (linearity of CRC)
        combines += 1
    ops = {"hops": len(visits), "crc_combines": combines, "distinct_pieces": len(memo),
           "settle_bytes": 0}
    return bytes(out), ops, reg ^ 0xFFFFFFFF


# --- driver -----------------------------------------------------------------------------

BLOCKS = {
    "mississippi_missouri": b"mississippi_missouri",
    "json_toy": b'{"id":"Q1","x":"Q12"},{"id":"Q2","x":"Q12"}',
    "rle1_run": b"aaaaaaab_aaaaaaab",
    "periodic_abab": b"abababab",
    "periodic_x4": b'{"a":1},' * 4,
}


def main() -> int:
    ok = True
    for name, src in BLOCKS.items():
        t = rle1_encode(src)
        L, p = bwt(t)
        want_crc = bzip_crc(src)
        print(f"== {name}: n={len(t)} (pre-RLE1), out={len(src)}, L={L!r}, p={p}")
        out, ops, st = today(L, p)
        assert out == src and bzip_crc(out) == want_crc, name
        print(f"  today   m={st['m']} elim_visits={st['elim']} {ops}")
        print(f"          words in tour order: "
              f"{[st['words'][k].decode('latin1') for k in tour(st)]}")
        out, ops, _ = places(L, p)
        if out is None:
            print(f"  places  REFUSED: {ops['refused']}")
        else:
            assert out == src, name
            print(f"  places  {ops}")
        out, ops, _ = phrases(L, p)
        assert out == src, name
        print(f"  phrases {ops}")
        out, ops, crc = settled(L, p)
        assert out == src and crc == want_crc, name
        print(f"  settled {ops} crc ok")
    print("ALL EXACT" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
