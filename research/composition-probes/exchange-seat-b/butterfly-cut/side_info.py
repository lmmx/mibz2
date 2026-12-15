"""Check public inverse levels and exact forward-stream learning with missing inverse levels."""

from itertools import combinations, permutations, product
from random import Random

from family_test import Coefficients, Family, family_maps, private
from check import actual_words, from_words
from cut import switch_words
from routing import inverse


def destination(x, width, words):
    """Climb inverse split lists from the source leaf to its output ordinal."""
    ordinal = 0
    for depth in reversed(range(width)):
        word = words[depth, x % (1 << depth)]
        target = (x >> depth) & 1
        for position, bit in enumerate(word):
            if bit == target:
                if ordinal == 0:
                    ordinal = position
                    break
                ordinal -= 1
        else:
            raise ValueError("unbalanced inverse completion")
    return ordinal


def forward_bit(words, width, address):
    depth, residue, ordinal = address
    for x in range(1 << width):
        y = destination(x, width, words)
        if y % (1 << depth) == residue:
            if ordinal == 0:
                return (y >> depth) & 1
            ordinal -= 1
    raise ValueError("forward position outside group")


def completions(width, known):
    """Exhaustive oracle. The proof can enumerate one Mh-bit counter instead."""
    missing = [(r, a) for r in range(width) for a in range(1 << r) if (r, a) not in known]

    def choices(depth):
        size = 1 << (width - depth)
        for ones in combinations(range(size), size // 2):
            yield tuple(int(i in ones) for i in range(size))

    for fill in product(*(choices(r) for r, a in missing)):
        yield known | dict(zip(missing, fill, strict=True))


def recover(p, missing, seed):
    width = len(p).bit_length() - 1
    actual = actual_words(p)
    known = {k: w for k, w in actual_words(inverse(p)).items() if k[0] not in missing}
    order = [(r, a, j) for (r, a), word in actual.items() for j in range(len(word))]
    # Regenerable order that need not respect the level dependency.
    Random(seed).shuffle(order)
    rep = next(completions(width, known))
    replacements = 0
    for i, pos in enumerate(order):
        r, a, j = pos
        arriving = actual[r, a][j]
        if arriving == forward_bit(rep, width, pos):
            continue
        for candidate in completions(width, known):
            if forward_bit(candidate, width, pos) != arriving:
                continue
            if all(forward_bit(candidate, width, prev) == forward_bit(rep, width, prev)
                   for prev in order[:i]):
                rep = candidate
                replacements += 1
                break
        else:
            raise AssertionError("lost true completion")
    assert [destination(x, width, rep) for x in range(len(p))] == list(p)
    return replacements


def known_levels():
    rng = Random(2601)
    settings = 0
    for width in range(3, 9):
        for lo in range(width):
            for hi in range(lo+1, width+1):
                field = ((1 << (hi-lo))-1) << lo
                fibres = {}
                p = []
                for x in range(1 << width):
                    outside = x & ~field
                    if outside not in fibres:
                        band = list(range(1 << (hi-lo)))
                        rng.shuffle(band)
                        fibres[outside] = band
                    p.append(outside | (fibres[outside][(x & field) >> lo] << lo))
                for (r, a), word in actual_words(inverse(p)).items():
                    if r < lo or r >= hi:
                        assert all(bit == (t & 1) for t, bit in enumerate(word))
                settings += 1
    print(f"public inverse words outside consecutive private interval: {settings} placements, M=8..256")


def literal_inverse(rows, family, width, gap):
    central_layer = family.steps.index(("f", 2))
    index_start = len(family.prefix[central_layer]) + 1
    offset_in_tape = 0
    observable = bytearray()
    for layer, offset, group, _ in family.groups:
        size = len(group)
        if layer == central_layer:
            delta = offset - index_start
            split = 2 <= delta <= 2*(width+2) and delta % 2 == 0
            quotient_depth = width - delta//2
            if not (split and quotient_depth in gap):
                observable.extend(rows[offset_in_tape:offset_in_tape+size])
        offset_in_tape += size
    assert offset_in_tape == len(rows)
    return bytes(observable)


def raw_gap():
    width = 3
    f = Family(4 << width, 2)
    model = Coefficients(width+2, 2)
    def raw(p):
        return f.owned("A", private(family_maps(model, p, 0, 0), "A"), {})
    baseline = raw(range(1 << width))
    rng = Random(2603)
    tests = 0
    for lo in range(width):
        for hi in range(lo+1, width+1):
            gap = range(lo, hi)
            fixed = literal_inverse(baseline, f, width, gap)
            p = list(range(1 << width))
            for r in gap:
                for y in range(1 << width):
                    if y >> r & 1 == 0 and rng.randrange(2):
                        z = y ^ (1 << r)
                        p[y], p[z] = p[z], p[y]
            assert literal_inverse(raw(p), f, width, gap) == fixed
            tests += 1
    print(f"literal inverse outside missing interval: all {tests} gap placements at M=8, all lane copies")


def elimination():
    tests = replacements = 0
    for i, p in enumerate(permutations(range(4))):
        for mask in range(4):
            missing = {r for r in range(2) if mask >> r & 1}
            replacements += recover(p, missing, i+mask)
            tests += 1
    rng = Random(2612)
    for i in range(20):
        code = rng.getrandbits(12)
        p = from_words(3, switch_words(3, code))
        for r in range(3):
            replacements += recover(p, {r}, i+r)
            tests += 1
    print(f"forward elimination: {tests} exact recoveries at M=4,8; {replacements} representative changes")


if __name__ == "__main__":
    known_levels()
    raw_gap()
    elimination()
