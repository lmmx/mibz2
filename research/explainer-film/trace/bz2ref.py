"""A deliberately plain bzip2 decoder that keeps every intermediate value.

Nothing here is shared with mibz2. It reads a stream bit by bit, exactly as the format is written
down, and returns what each stage saw, so the film can show real bits, real codebook switches and
real move-to-front lists, and so the traces can be checked against an implementation that has no
kernels to get wrong. It is far too slow to use for anything else.
"""

from __future__ import annotations

from dataclasses import dataclass, field

BLOCK_MAGIC = 0x314159265359
END_MAGIC = 0x177245385090
RUNA, RUNB = 0, 1

_CRC = []
for _i in range(256):
    _c = _i << 24
    for _ in range(8):
        _c = ((_c << 1) ^ 0x04C11DB7) & 0xFFFFFFFF if _c & 0x80000000 else (_c << 1) & 0xFFFFFFFF
    _CRC.append(_c)


def crc32(data: bytes) -> int:
    """bzip2's CRC-32: the IEEE polynomial, most significant bit first."""
    c = 0xFFFFFFFF
    for b in data:
        c = ((c << 8) & 0xFFFFFFFF) ^ _CRC[(c >> 24) ^ b]
    return c ^ 0xFFFFFFFF


class Bits:
    def __init__(self, data: bytes, at: int = 0):
        self.data, self.at = data, at

    def bit(self) -> int:
        b = self.data[self.at >> 3] >> (7 - (self.at & 7)) & 1
        self.at += 1
        return b

    def bits(self, n: int) -> int:
        v = 0
        for _ in range(n):
            v = v << 1 | self.bit()
        return v


@dataclass
class Symbol:
    """One Huffman code as it was read: which symbol, its bits, where they start, which codebook."""

    sym: int
    at: int
    code: str
    table: int


@dataclass
class Block:
    at: int
    crc: int
    primary: int
    alphabet: list[int]
    lengths: list[list[int]]
    selectors: list[int]
    symbols_at: int
    end_at: int
    symbols: list[Symbol] = field(default_factory=list)
    last: bytes = b""

    @property
    def eob(self) -> int:
        return len(self.alphabet) + 1


def canonical(lengths: list[int]) -> dict[tuple[int, int], int]:
    """(length, code) -> symbol, by the canonical rule bzip2 uses: shorter first, then by symbol."""
    out, code = {}, 0
    for n in range(1, 21):
        for s, w in enumerate(lengths):
            if w == n:
                out[n, code] = s
                code += 1
        code <<= 1
    return out


def read_block(r: Bits, keep: bool = True) -> Block:
    """One block, from its magic to its end-of-block symbol."""
    at = r.at
    assert r.bits(48) == BLOCK_MAGIC, "not a block"
    crc = r.bits(32)
    assert r.bit() == 0, "randomised blocks are not traced"
    primary = r.bits(24)
    used = r.bits(16)
    alphabet = []
    for g in range(16):
        if used >> (15 - g) & 1:
            row = r.bits(16)
            alphabet += [g * 16 + j for j in range(16) if row >> (15 - j) & 1]
    ntab, nsel = r.bits(3), r.bits(15)
    order, selectors = list(range(ntab)), []
    for _ in range(nsel):
        j = 0
        while r.bit():
            j += 1
        order.insert(0, order.pop(j))
        selectors.append(order[0])
    size, lengths = len(alphabet) + 2, []
    for _ in range(ntab):
        cur, row = r.bits(5), []
        for _ in range(size):
            while r.bit():
                cur += -1 if r.bit() else 1
            row.append(cur)
        lengths.append(row)
    books = [canonical(t) for t in lengths]
    b = Block(at, crc, primary, alphabet, lengths, selectors, r.at, 0)

    eob, mtf = size - 1, list(alphabet)
    last, run, place, k = bytearray(), 0, 1, 0
    while True:
        t = selectors[k // 50]
        start, n, code = r.at, 0, 0
        while (n, code) not in books[t]:
            code = code << 1 | r.bit()
            n += 1
            assert n <= 20, "no such code"
        s = books[t][n, code]
        k += 1
        if keep:
            b.symbols.append(Symbol(s, start, format(code, f"0{n}b"), t))
        if s <= RUNB:
            run += place * (s + 1)
            place *= 2
            continue
        if run:
            last += bytes([mtf[0]]) * run
            run, place = 0, 1
        if s == eob:
            break
        c = mtf.pop(s - 1)
        mtf.insert(0, c)
        last.append(c)
    b.end_at, b.last = r.at, bytes(last)
    return b


def counts_below(last: bytes) -> list[int]:
    """C[c]: how many bytes of the column are smaller than c, i.e. where c's bucket starts in F."""
    n = [0] * 257
    for c in last:
        n[c + 1] += 1
    for c in range(256):
        n[c + 1] += n[c]
    return n


def psi_of(last: bytes) -> list[int]:
    """psi[f] = the row whose last byte is the occurrence that stands at row f of the first column."""
    at, psi = counts_below(last), [0] * len(last)
    for row, c in enumerate(last):
        psi[at[c]] = row
        at[c] += 1
    return psi


def walk(last: bytes, primary: int) -> bytes:
    """The text, forwards: from the primary row, follow psi and write each landing row's last byte."""
    psi, row, out = psi_of(last), primary, bytearray()
    for _ in last:
        row = psi[row]
        out.append(last[row])
    return bytes(out)


def unrle1(block: bytes) -> bytes:
    """Four equal bytes are followed by a count of further copies."""
    out, i, same = bytearray(), 0, 0
    while i < len(block):
        c = block[i]
        same = same + 1 if out and same and out[-1] == c else 1
        out.append(c)
        i += 1
        if same == 4:
            if i < len(block):
                out += bytes([c]) * block[i]
                i += 1
            same = 0
    return bytes(out)


def rle1(text: bytes) -> bytes:
    """The encoder's side of `unrle1` (runs of 4 to 255)."""
    out, i = bytearray(), 0
    while i < len(text):
        j = i
        while j < len(text) and text[j] == text[i] and j - i < 255:
            j += 1
        w = j - i
        out += text[i : i + min(w, 4)]
        if w >= 4:
            out.append(w - 4)
        i = j
    return bytes(out)


def blocks(data: bytes, limit: int | None = None, keep: bool = True) -> tuple[list[Block], int | None]:
    """The blocks of a single stream, and its combined CRC if the end was reached."""
    r, out = Bits(data), []
    assert r.bits(24) == 0x425A68, "not a bzip2 stream"
    r.bits(8)
    while limit is None or len(out) < limit:
        magic = r.bits(48)
        r.at -= 48
        if magic == END_MAGIC:
            r.bits(48)
            return out, r.bits(32)
        out.append(read_block(r, keep))
    return out, None


def decode(data: bytes) -> bytes:
    out, combined, blks = bytearray(), 0, blocks(data, keep=False)
    for b in blks[0]:
        text = unrle1(walk(b.last, b.primary))
        assert crc32(text) == b.crc, "block CRC"
        combined = ((combined << 1 | combined >> 31) & 0xFFFFFFFF) ^ b.crc
        out += text
    assert combined == blks[1], "stream CRC"
    return bytes(out)
