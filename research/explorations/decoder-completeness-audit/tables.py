"""Exercise short canonical Huffman tables, including unreachable codes."""

from collections import Counter
from itertools import product
import sys

from cases import bits, block, first_stream, lib, pack, stream
from compare import lean, observe


def delta(seq):
    """Write delta-coded lengths, starting at the first length."""
    v = seq[0]
    res = bits(v, 5)
    for x in seq:
        res += ("10" if x > v else "11") * abs(x - v) + "0"
        v = x
    return res


def code(lens, i):
    """Compute the integer code by occupied prefix intervals. Discard overflow."""
    n = lens[i]
    start = sum(1 << (n - k) for k in lens if k < n)
    c = start + lens[:i].count(n)
    return bits(c, n) if c < 2**n else None


def examples():
    """Vary every length in 1..3 for one selected three-symbol table."""
    base, _ = block(b"A", 0, b"A")
    for ls in product(range(1, 4), repeat=3):
        mass = sum(2 ** (3 - k) for k in ls)
        kind = "over" if mass > 8 else "full" if mass == 8 else "under"
        tables = delta(ls) + delta([2] * 3)
        for x in range(16):
            data = pack(bits(0x425A6831, 32) + base[:156] + tables + bits(x, 4))
            yield ("tail", kind, ls, x, None), data
        for s in (0, 1):
            if (run := code(ls, s)) is not None and (end := code(ls, 2)) is not None:
                plain = b"A" * (s + 1)
                b, c = block(plain, 0, plain)
                yield ("framed", kind, ls, s, plain), stream((b[:156] + tables + run + end, c))


def check(exe):
    """Compare complete outcomes before producing the condensed report."""
    rows = list(examples())
    assert len(rows) == len(set(d for _, d in rows)) == 476
    counts = Counter()
    for ((mode, kind, ls, x, plain), data), reference in zip(rows, lean(rows), strict=True):
        actual = observe(exe, data)
        assert reference == actual, (data.hex(), ls, x, reference, actual)
        bz = first_stream(data)
        if plain is not None:
            assert actual == ("ok", plain) and lib(data) == bz == plain
            outcome = "ok"
            bz = plain.hex()
        else:
            outcome = actual[0].split()[2]
            if actual[1]:
                assert actual[1] == b"A" and outcome == "Truncated"
                assert actual[0].startswith("1 ")
            else:
                assert actual[0].startswith("0 32 ")
            if ls == (2, 2, 2) and x == 3:
                assert outcome == "BadHuffmanCode" and bz == "BZ(-7)"
                assert first_stream(data + bytes(3)) == "BZ(-4)"
        counts[mode, kind, outcome, actual[1].hex() or "-", bz] += 1
    print("input\tKraft\tLean-and-Rust\tprefix-hex\tlib-first\tcount")
    for key, n in sorted(counts.items()):
        print(*key, n, sep="\t")


if __name__ == "__main__":
    check(sys.argv[1])
