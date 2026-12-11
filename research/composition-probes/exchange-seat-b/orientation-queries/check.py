"""Arbitrary-rank run queries on the promised paired de Bruijn columns."""
from collections import defaultdict
from fractions import Fraction
from functools import cache
from itertools import product
from pathlib import Path
from runpy import run_path

family = run_path(str(Path(__file__).resolve().parents[1] / "debruijn-bridges/check.py"))


def bits_read(m, rank, record):
    """Recover the orientations fixed by a raw record; 1 means ba (ca at the end)."""
    if rank == 2 * m - 1:
        return {m - 1: 1}
    j = rank % m
    low, high, target = record
    position = target + rank - low
    right = position % 2
    bit = right if rank < m else 1 - right
    result = {j: bit}
    neighbor = j + (1 if right else -1)
    if 0 <= neighbor < m:
        if neighbor == m - 1:
            result[neighbor] = 1
        else:
            # A double run crosses a pair boundary when the orientations differ.
            result[neighbor] = 1 - bit if high - low == 2 else bit
    return result


def validate_sweep(last, records):
    """Check both random choices at every possible boundary, including cleanup."""
    m = len(last) // 2
    bits = tuple(int(last[2 * j] != "a") for j in range(m))
    for rank, record in enumerate(records):
        out = bits_read(m, rank, record)
        assert all(bits[j] == b for j, b in out.items())
    for s in range(1, m - 1):
        j = s + 1
        if j + 1 >= m - 1:
            assert bits_read(m, s, records[s])[s] == bits[s]
            continue
        recipients = []
        for rank in (j, m + j):
            out = bits_read(m, rank, records[rank])
            assert out[j] == bits[j]
            recipients.append(next(i for i in out if i != j))
        assert sorted(recipients) == [s, s + 2]
        assert bits_read(m, s, records[s])[s] == bits[s]


def arbitrary_tapes(max_pairs):
    """Check the reply/observed-bits equivalence even on inputs with multiple cycles."""
    total = 0
    for m in range(2, max_pairs + 1):
        observations = {}
        first = "a" * m + "b" * (m - 1) + "c"
        for interior in product(("ab", "ba"), repeat=m - 2):
            last = "ba" + "".join(interior) + "ca"
            psi = sorted(range(2 * m), key=last.__getitem__)
            records = []
            for x, target in enumerate(psi):
                lo, hi = x, x + 1
                while lo and first[lo - 1] == first[x] and psi[lo - 1] == psi[lo] - 1:
                    lo -= 1
                while hi < len(psi) and first[hi] == first[x] and psi[hi] == psi[hi - 1] + 1:
                    hi += 1
                record = (lo, hi, target - x + lo)
                records.append(record)
                key = (x, tuple(sorted(bits_read(m, x, record).items())))
                assert observations.setdefault(key, record) == record
            validate_sweep(last, records)
            total += 1
    return total


def exact_cost(tables):
    """Small fixed-public-vector deterministic minimax, with every address callable."""
    addresses = len(tables[0])
    partitions = []
    for x in range(addresses):
        groups = defaultdict(int)
        for i, records in enumerate(tables):
            groups[records[x]] |= 1 << i
        if len(groups) > 1:
            partitions.append(tuple(groups.values()))

    @cache
    def fits(pool, depth):
        size = pool.bit_count()
        if size <= 1:
            return True
        if size > 4 ** depth:
            return False
        options = set()
        for groups in partitions:
            children = tuple(sorted((pool & group for group in groups if pool & group),
                                    key=int.bit_count, reverse=True))
            if len(children) > 1 and children[0].bit_count() <= 4 ** (depth - 1):
                options.add(children)
        for children in sorted(options, key=lambda v: v[0].bit_count()):
            if all(fits(child, depth - 1) for child in children):
                return True
        return False

    all_inputs = (1 << len(tables)) - 1
    return next(d for d in range(addresses + 1) if fits(all_inputs, d))


def potential5(length):
    if length == 0:
        return 0
    return 5 if length == 1 else 3 * length + 1


def local_drops(a, b):
    initial = potential5(a + b + 1)
    return (initial - potential5(max(0, a - 1)) - potential5(b),
            initial - potential5(a) - potential5(max(0, b - 1)))


def final_b_bound(n):
    """All last columns ending in b with one c, even those with multiple cycles."""
    checked = 0
    largest = 0
    for binary in product("ab", repeat=n - 2):
        if "a" not in binary:
            continue
        for c_pos in range(n - 1):
            last = binary[:c_pos] + ("c",) + binary[c_pos:] + ("b",)
            runs = [c for i, c in enumerate(last) if i == 0 or c != last[i - 1]]
            difference = runs.count("a") - runs.count("b")
            largest = max(largest, difference)
            assert difference <= 1
            checked += 1
    return checked, largest


def verify_potential():
    for a, b in product(range(65), repeat=2):
        drops = local_drops(a, b)
        assert sum(drops) <= 10
        assert min(drops) >= 0 and max(drops) <= 10
        assert sum(drops) == sum(local_drops(min(a, 3), min(b, 3)))
    print("ten times conditional expected potential decrease (last cell means >=3)")
    for a in range(4):
        print([sum(local_drops(a, b)) for b in range(4)])


if __name__ == "__main__":
    print("paired tapes checked without assuming one cycle", arbitrary_tapes(12))
    print("one c, final b, columns and greatest k_a-k_b", [(n, *final_b_bound(n)) for n in (8, 12, 16)])
    verify_potential()
    # The recurrence computes a rational expectation without sampling reader coins.
    expected = [Fraction(0), Fraction(1), Fraction(2)]
    for t in range(3, 257):
        expected.append((3 + expected[t - 2] + expected[t - 3]) / 2)
    assert all(c <= Fraction(3 * t + 4, 5) for t, c in enumerate(expected))
    for order in range(2, 6):
        groups = defaultdict(list)
        for word in family["cycles"](order):
            last = family["column"](word, order)
            counts, records, _ = family["records_for"](last)
            validate_sweep(last, records)
            groups[counts].append(records)
        results = [(counts, len(tables), exact_cost(tables)) for counts, tables in sorted(groups.items())]
        m = 1 << (order - 1)
        print("order", order, "rows", 2 * m, "sweep expected", expected[m - 2],
              "public class / columns / exact deterministic calls:", results, flush=True)
