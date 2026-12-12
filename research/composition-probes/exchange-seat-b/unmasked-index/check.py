"""Verify the index coefficients, adaptive reader, affine case and mask erasure."""

from itertools import permutations, product
from random import Random
import sys

from coefficients import Coefficients, SEAT, crc, mul, power
from affine import Affine, AffineSamples, free_bits, zero_checksum as affine_checksum
from planes import PlaneBank, zero_checksum as plane_checksum
from family import Family, inverse
sys.path.insert(0, str(SEAT / "prepared-transport"))
from physical import Tapes


def private_maps(perms, owner=None):
    data = {}
    for j, perm in enumerate(perms):
        if owner is None or owner == ("B" if j % 2 else "A"):
            data["f", j] = perm
            data["b", j] = inverse(perm)
    return data


def check_coefficients():
    cases = 0
    rng = Random(572)
    for b, p in product(range(1, 7), (1, 2, 3)):
        f = Family(1 << b, p)
        model = Coefficients(b, p)
        assert f.stride == model.stride and f.n == model.n
        constant = f.base
        for depth, g in enumerate(f.g):
            constant ^= mul(model.total_weight, g[0])
            for i in range(f.m):
                assert model.linear(depth, i) == g[i] ^ g[0]
        assert constant == model.constant
        perms = [rng.sample(range(f.m), f.m) for _ in range(f.length)]
        as_functions = [perm.__getitem__ for perm in perms]
        assert plane_checksum(model, as_functions) == f.folded(perms, 0, 0)
        cases += 1
    print(f"field coefficients vs every generated index: {cases} (b, family) pairs")


def check_affine():
    cases = 0
    for b in (1, 2, 3):
        m = 1 << b
        for columns in permutations(range(1, m), b):
            if free_bits(columns, b):
                continue
            for offset in range(m):
                a = Affine(offset, columns)
                sampler = AffineSamples(b)
                bank = PlaneBank(b, 1)
                # Levels may cross. Within one level the tape visits residues in order.
                for r in reversed(range(b)):
                    for low in range(1 << r):
                        row = [(a(y) >> r) & 1 for y in range(m)
                               if a(y) % (1 << r) == low]
                        sampler.absorb(r, low, iter(row))
                        bank.absorb(r, low, iter(row))
                learned = sampler.decode()
                assert all(learned(x) == a(x) == bank(x) for x in range(m))
                assert all(row.raw is None for row in bank.planes)
                cases += 1
    print(f"all affine maps through three bits recovered and certified: {cases}")


def quadratic_permutation(b, salt, one_plane=False):
    # Construct balanced split words directly. Each slice flips on the ordinal's low bit.
    def group_bit(r, a, k):
        point = (a << (b - r)) | k
        high = point >> 1
        nonlinear = 0 if one_plane and r else ((high >> 1) & (high >> 2))
        return (k ^ salt ^ (high >> ((salt + r) % (b - 1))) ^ nonlinear) & 1
    out = []
    for y in range(1 << b):
        k, a = y, 0
        for r in range(b):
            bit = group_bit(r, a, k)
            k = sum(group_bit(r, a, j) == bit for j in range(k))
            a |= bit << r
        out.append(a)
    assert sorted(out) == list(range(1 << b))
    return out


def random_affine(b, rng):
    cols = [1 << j for j in range(b)]
    if b > 1:
        for _ in range(8 * b):
            x, y = rng.sample(range(b), 2)
            cols[x] ^= cols[y]
    return Affine(rng.randrange(1 << b), cols)


def physical(b, p, kind):
    m = 1 << b
    rng = Random(779 + b + p)
    f, model = Family(m, p), Coefficients(b, p)
    if kind == "affine":
        funcs = [random_affine(b, rng) for _ in range(f.length)]
        perms = [[mapping(i) for i in range(m)] for mapping in funcs]
    elif kind in ("quadratic", "one-plane"):
        perms = [quadratic_permutation(b, h, kind == "one-plane") for h in range(f.length)]
    else:
        perms = [rng.sample(range(m), m) for _ in range(f.length)]
    masks = {"v": 0, "u": 0}
    a = f.owned("A", private_maps(perms, "A"), {})
    y = a + f.owned("B", private_maps(perms, "B"), masks)
    xs = bytes([1]) * len(a)
    want = crc(f.spelling(private_maps(perms), masks))
    for degree in (1, 2):
        tapes = Tapes(f, lambda: (iter(xs), iter(y)))
        banks = [PlaneBank(b, degree) for _ in perms]
        requests = {("b", j): bank for j, bank in enumerate(banks)}
        head = tapes.pass_heads()
        tapes.sweep(head, "A", requests)
        tapes.sweep(head, "B", requests)
        tapes.finish(head)
        assert tapes.passes == 1 and all(bank.complete() for bank in banks)
        assert plane_checksum(model, banks) == want
        used = sum(row.payload_bits() for bank in banks for row in bank.planes)
        plain = sum(row.raw is not None for bank in banks for row in bank.planes)
        if kind == "affine" or (kind in ("quadratic", "one-plane") and degree == 2):
            assert plain == 0
        if kind == "quadratic" and degree == 1:
            assert plain > 0
        if kind == "one-plane" and degree == 1:
            assert plain == f.length
        print(f"physical {kind} b={b} L={f.length} n={f.n} degree={degree} "
              f"explicit planes={plain}/{b*f.length} payload={used} checksum={want:08x}")
    if kind == "affine":
        tapes = Tapes(f, lambda: (iter(xs), iter(y)))
        samplers = [AffineSamples(b) for _ in perms]
        head = tapes.pass_heads()
        requests = {("b", j): s for j, s in enumerate(samplers)}
        tapes.sweep(head, "A", requests)
        tapes.sweep(head, "B", requests)
        tapes.finish(head)
        learned = [s.decode() for s in samplers]
        assert affine_checksum(model, learned) == want and tapes.passes == 1
        assert all(g.offset == f.offset and g.columns == f.columns
                   for f, g in zip(funcs, learned))


def gadget(model, middle, v, u):
    m = model.m
    def switches(mask, first):
        out = []
        for x in range(m):
            i, lane = divmod(x, 4)
            if (mask >> i) & 1 and lane in (first, first + 1):
                lane = 2 * first + 1 - lane
            out.append(4*i + lane)
        return out
    delta, coefficient = model.terminal_change()
    # The two low columns must send direction 1 xor 2 to delta.
    first = 2 if delta == 1 else 1
    end = Affine(0, [first, first ^ delta] + [1 << r for r in range(2, model.bits)])
    maps = [list(range(m)), switches(v, 0)]
    maps.extend([[4 * perm[i // 4] + i % 4 for i in range(m)] for perm in middle])
    maps.extend([switches(u, 1), [end(i) for i in range(m)]])
    assert len(maps) == model.length
    return maps, coefficient


def check_gadget(b, p, exhaustive=False):
    model, f = Coefficients(b, p + 1), Family(1 << b, p + 1)
    size = model.m // 4
    length = model.length - 4
    rng = Random(897 + b + p)
    if exhaustive:
        worlds = product(permutations(range(size)), repeat=length)
        queries = list(product(range(1 << size), repeat=2))
    else:
        worlds = [[rng.sample(range(size), size) for _ in range(length)] for _ in range(3)]
        queries = [(rng.randrange(1 << size), rng.randrange(1 << size)) for _ in range(4)]
    checked = 0
    for middle in worlds:
        cache = {}
        for v, u in queries:
            result = 0
            for vx, ux in ((v, u), (v, 0), (0, u), (0, 0)):
                if (vx, ux) not in cache:
                    maps, change = gadget(model, middle, vx, ux)
                    # No lane mask is ever switched in any of these four spellings.
                    text = f.spelling(private_maps(maps), {"v": 0, "u": 0})
                    cache[vx, ux] = crc(text)
                result ^= cache[vx, ux]
            want = 0
            for i in range(size):
                j = i
                for perm in middle:
                    j = perm[j]
                if (v >> i) & (u >> j) & 1:
                    want ^= mul(change, model.weight(4*i) ^ model.weight(4*i+1))
            assert result == want
            checked += 1
    print(f"zero-lane CRC four-way erasure b={b} L={model.length} interior={length} cases={checked}")


def symbolic():
    # No 2**b-sized array. Include sizes beyond the CRC field dimension.
    cases = 0
    for b,p in product((7, 17, 32, 48, 65, 100), (2,3,4)):
        model = Coefficients(b,p)
        _, change = model.terminal_change()
        coeff = mul(change, model.weight(0) ^ model.weight(1))
        step = power(256, (-4 * model.stride) % ((1 << 32) - 1))
        pivots = {}
        for _ in range(32):
            x = coeff
            while x:
                lead = x.bit_length() - 1
                if lead not in pivots:
                    pivots[lead] = x
                    break
                x ^= pivots[lead]
            coeff = mul(step, coeff)
        assert len(pivots) == 32
        cases += 1
    print(f"consecutive fibre coefficients span all 32 CRC bits: {cases} layouts through b=100")


if __name__ == "__main__":
    check_coefficients()
    symbolic()
    check_affine()
    for kind in ("affine", "quadratic", "one-plane", "unrestricted"):
        physical(5, 2, kind)
    physical(6, 3, "affine")
    physical(7, 2, "affine")
    check_gadget(3, 1, True)
    check_gadget(3, 2, True)
    check_gadget(5, 1)
    check_gadget(5, 2)
