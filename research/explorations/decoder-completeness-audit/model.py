"""Compare open-complement induction, retained edges and direct stable walks."""

from itertools import accumulate, groupby, permutations, product
from cases import psi, walk, crc


def retained(L, o, limit=16):
    """Keep thin rows and the marked singleton."""
    keep = []
    pos = 0
    for _, g in groupby(L):
        w = len(list(g))
        keep.extend(i for i in range(pos, pos + w) if w <= limit or i == o)
        pos += w
    return keep


def reference(L, S):
    """Step forward to the next retained row."""
    # Follow Ψ first, down to and including the destination's letter.
    p = psi(L)
    edges = {}
    for i, x in enumerate(S):
        t = bytearray()
        while True:
            x = p[x]
            t.append(L[x])
            if x in S:
                edges[i] = (S.index(x), bytes(t))
                break
    return edges


def auxiliary(L, S, reverse=False, lifo=False, raw_flip=False, swap_gaps=False):
    """Induce on terminal gaps then wire with queues."""
    # Top prefix = gaps in image order. Bottom prefix = gaps in domain order.
    # Distinct identities even for identical widths and letters.
    kept = set(S)
    w, words = {}, {}
    strips = {}
    for i, c in enumerate(L):
        if i not in kept:
            u = strips[i - 1] if i - 1 in strips and L[i - 1] == c else i
            strips[i] = u
            w[u] = w.get(u, 0) + 1
            words[u] = bytes([c])

    def axis(order, side):
        gaps, all_nodes = [], []
        for thin, g in groupby(order, key=lambda i: i in kept):
            if thin:
                u = side, len(gaps)
                w[u] = len(list(g))
                words[u] = b""
                gaps.append(u)
                all_nodes.append(u)
            else:
                all_nodes.extend(k for k, _ in groupby(g, key=strips.get))
        return gaps, all_nodes

    dg, dom = axis(range(len(L)), 0)
    ig, img = axis(psi(L), 1)
    if swap_gaps:
        # Keep both Node lists unchanged after erasure of occurrence IDs.
        assert len(dg) == 2 and w[dg[0]] == w[dg[1]]
        dg.reverse()
    top, bot = ig + dom, dg + img
    left = len(L)
    while left:
        x, y = top[-1], bot[-1]
        a, b = w[x], w[y]
        left -= min(a, b)
        assert left >= 0
        if x == y:
            top.pop()
            bot.pop()
            continue
        join = words[y] + words[x] if reverse else words[x] + words[y]
        if a <= b:
            top.pop()
            j = top.index(y)
            if a == b:
                top[j] = x
                bot.pop()
            else:
                top.insert(j + 1, x)
                w[y] -= a
            words[x] = join
        else:
            bot.pop()
            bot.insert(bot.index(x) + 1, y)
            w[x] -= b
            words[y] = join
    assert set(top) == set(bot)
    bottom = [(u, i) for u in bot for i in range(w[u])]
    queue = sorted(range(len(S)), key=lambda j: (L[S[j]], -j if lifo else j))
    result = {}
    for u in top:
        for i in range(w[u]):
            r = queue[len(result)]
            result[bottom.index((u, i))] = (
                len(result) if raw_flip else r,
                words[u] + bytes([L[S[r]]]),
            )
    assert len(result) == len(S)
    return result


def read(edges, r, n):
    """Read across as many laps as needed."""
    out = b""
    while len(out) < n:
        r, t = edges[r]
        assert t
        out += t
    return out[:n]


def bwt(t):
    """Compute a cyclic last column by explicit rotations."""
    return bytes(r[-1] for r in sorted(t[i:] + t[:i] for i in range(len(t))))


def unrle(t):
    """Expand counts, returning None for a final quartet."""
    out = bytearray()
    i = 0
    while i < len(t):
        if t[i : i + 4] == t[i : i + 1] * 4:
            if i + 4 == len(t):
                return None
            out.extend(t[i : i + 1] * (4 + t[i + 4]))
            i += 5
        else:
            out.append(t[i])
            i += 1
    return bytes(out)


def placement():
    """Check complete buffers, including overwritten and untouched addresses."""

    def write(parts, starts, order):
        total = sum(map(len, parts))
        out = bytearray([0xCC] * (total + 1))
        touches = [0] * len(out)
        for i in order:
            for j, x in enumerate(parts[i], starts[i]):
                out[j] = x
                touches[j] += 1
        return bytes(out), touches

    pair = [b"A", b"B"]
    for order in permutations(range(2)):
        assert write(pair, [0, 1], order) == (b"AB\xcc", [1, 1, 0])
        assert write(pair, [1, 0], order) == (b"BA\xcc", [1, 1, 0])

    raw = [b"A", b"AAAAA", b"B"]
    parts = list(map(unrle, raw))
    offsets = list(accumulate(map(len, parts), initial=0))[:-1]
    wrong = list(accumulate(map(len, raw), initial=0))[:-1]
    assert offsets == [0, 1, 70] and wrong == [0, 1, 6]
    corrupt = set()
    for order in permutations(range(3)):
        assert write(parts, offsets, order) == (b"A" * 70 + b"B\xcc", [1] * 71 + [0])
        out, touches = write(parts, wrong, order)
        assert touches[6] == 2 and touches[70:] == [0, 0]
        corrupt.add(out)
    assert corrupt == {b"A" * 70 + b"\xcc\xcc", b"A" * 6 + b"B" + b"A" * 63 + b"\xcc\xcc"}


def checks():
    """Check all small binary columns and retained masks."""
    # All masks, including sets meeting just one of several cycles.
    totals = [0, 0]
    first = {}
    for n in range(1, 8):
        cols = [bytes(t) for t in product(b"AB", repeat=n)]
        images = set(map(bwt, cols))
        for L in cols:
            if L not in images:
                first.setdefault("nonimage", L)
            for mask in range(1, 1 << n):
                S = [i for i in range(n) if mask >> i & 1]
                edges = reference(L, S)
                assert auxiliary(L, S) == edges, (L, S)
                totals[0] += 1
                for j, o in enumerate(S):
                    expected = walk(L, o)
                    assert read(edges, j, n) == expected
                    totals[1] += 1
                    for name in ["reverse", "lifo"]:
                        if name not in first:
                            bad = read(auxiliary(L, S, **{name: True}), j, n)
                            if bad != expected:
                                first[name] = (L, S, o, expected, bad)
    print("binary n=1..7, nonempty retained sets, marked reads", *totals)
    print("first in length/column/mask/origin order", first)
    assert first["nonimage"] == b"AB"
    assert read(auxiliary(b"BA", [0, 1], raw_flip=True), 0, 2) == b"AA"
    assert walk(b"BA", 0) == b"AB"
    assert read(reference(b"AB", [0]), 0, 2) == b"AA" != walk(b"AB", 1)
    assert read(reference(b"BA", [0]), 0, 2) == b"AB" != walk(b"BA", 1)
    assert walk(b"BA", 1) == b"BA"
    assert read(auxiliary(b"ABA", [0, 1, 2], lifo=True), 0, 3) == b"ABA"
    L = b"B" * 17 + b"A"
    assert retained(L, 0) == [0, 17]
    honest = auxiliary(L, [0, 17])
    changed = auxiliary(L, [0, 17], swap_gaps=True)
    assert honest == {0: (1, b"A"), 1: (0, b"B" * 17)}
    assert changed == {0: (0, b"B" * 17), 1: (1, b"A")}
    raw = read(honest, 0, 18)
    other = read(changed, 0, 18)
    assert raw == walk(L, 0) == b"A" + b"B" * 17 and other == b"B" * 18
    assert bwt(raw) == L and all(raw < raw[i:] + raw[:i] for i in range(1, len(raw)))
    assert unrle(raw) == b"A" + b"B" * 212 and unrle(other) == b"B" * 213
    assert crc(unrle(raw)) == 0x6AA96892 and crc(unrle(other)) == 0x82EB5958
    column = b"B" * 17 + b"A" * 18
    assert retained(column, 0) == [0] and walk(column, 0) == b"A" + b"AB" * 17
    assert read(auxiliary(column, [0], reverse=True), 0, 35) != walk(column, 0)
    assert len(first["reverse"][0]) == 3 and len(first["lifo"][0]) == 3
    assert psi(b"AA") == [0, 1] and bwt(b"AA") == b"AA"
    assert walk(b"ABA", 1) == b"ABA" and psi(b"ABA") == [0, 2, 1]
    assert retained(b"A" * 17, 8) == [8] and retained(b"A" * 16, 8) == list(range(16))
    # mark 8 sits inside a thick run, neither width-8 fragment becomes thin
    assert auxiliary(b"A" * 17, [8]) == {0: (0, b"A")}
    # Sparse queue with no entry in epoch 1. Looking for a low-half decrease fails.
    q = [0, 131073]
    cuts = [sum(x < e * 65536 for x in q) for e in range(4)]
    assert cuts == [0, 1, 1, 2] and [x % 65536 for x in q] == [0, 1]
    assert [
        max(e for e, c in enumerate(cuts) if c <= i) * 65536 + x % 65536 for i, x in enumerate(q)
    ] == q
    assert unrle(b"AAAA") is None and unrle(b"AA") + unrle(b"AA") == b"AAAA"
    assert unrle(b"AAAA\0") == b"AAAA" and unrle(b"AAAA\xff") == b"A" * 259
    placement()
    assert crc(b"ABCDE") == crc(bytes.fromhex("40468259f2")) == 0xC9421A8C


def cross(exe):
    """Compare valid streams and check unfinished blocks separately."""
    import bz2, subprocess
    from cases import block, stream, lib, rust, first_stream

    blocks = []
    out = bytearray()
    unfinished = 0
    for n in range(1, 7):
        for t in product(b"AB", repeat=n):
            L = bytes(t)
            for o in range(n):
                raw = unrle(walk(L, o))
                if raw is None:
                    unfinished += 1
                    data = stream(block(L, o, b""))
                    assert first_stream(data) == "BZ(-4)"
                    for mode in ("serial", "parallel", "open"):
                        assert rust(exe, mode, data) == "RunUnfinished", (L, o, mode)
                    continue
                blocks.append(block(L, o, raw))
                out.extend(raw)

    def compare(data, plain):
        assert lib(data) == plain
        assert subprocess.check_output(["bzip2", "-dc"], input=data, timeout=30) == plain
        for mode in ("serial", "parallel", "plain", "cells", "segmented", "open"):
            assert rust(exe, mode, data) == plain, mode

    good = b"A" + b"B" * 212
    example = stream(block(b"B" * 17 + b"A", 0, good))
    assert first_stream(example) == good
    compare(example, good)
    print("equal gaps", example.hex())
    compare(stream(*blocks), out)
    print(
        "binary n=1..6 valid RLE blocks, unfinished checked separately, bytes",
        len(blocks),
        unfinished,
        len(out),
    )
    # Periodic walks and RLE at a real multi-block size.
    for t in [b"AB" * 100001, bytes(range(256)) * 1024, b"A" * 300000 + b"B"]:
        compare(bz2.compress(t, compresslevel=1), t)
    print("three large compressor round trips OK")


if __name__ == "__main__":
    import sys

    checks()
    if len(sys.argv) > 1:
        cross(sys.argv[1])
