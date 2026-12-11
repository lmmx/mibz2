"""Singleton-c de Bruijn columns in the primary-seeded one-step oracle."""
from collections import Counter
from itertools import groupby
from pathlib import Path
from runpy import run_path

ORACLE = Path(__file__).resolve().parents[2] / "ternary-bucket-reachability/check.py"
prepare = run_path(str(ORACLE))["prepare"]


def cycles(order):
    """Generate each binary de Bruijn cycle once, starting with the all-zero edge."""
    n = 1 << order
    bits = [0] * order

    def extend(edge, used):
        if len(bits) == n + order - 1:
            if bits[n:] == [0] * (order - 1):
                yield "".join("ab"[bit] for bit in bits[:n])
            return
        for bit in (0, 1):
            next_edge = (2 * edge + bit) % n
            if used & (1 << next_edge):
                continue
            bits.append(bit)
            yield from extend(next_edge, used | (1 << next_edge))
            bits.pop()

    yield from extend(0, 1)


def first_cycle(order):
    """Standard Lyndon-word construction for the lexicographically first cycle."""
    prefix = [0] * (order + 1)
    bits = []

    def extend(i, period):
        if i > order:
            if order % period == 0:
                bits.extend(prefix[1:period + 1])
            return
        prefix[i] = prefix[i - period]
        extend(i + 1, period)
        if prefix[i - period] == 0:
            prefix[i] = 1
            extend(i + 1, i)

    extend(1, 1)
    return "".join("ab"[bit] for bit in bits)


def column(word, order):
    n = len(word)
    cyclic = word + word
    rows = sorted(range(n), key=lambda i: cyclic[i:i + order])
    binary = "".join(word[i - 1] for i in rows)
    assert all(set(binary[i:i + 2]) == {"a", "b"} for i in range(0, n, 2))
    assert binary[0] == "b" and binary[-2:] == "ba"
    last = binary[:-2] + "ca"
    assert sorted(range(n), key=binary.__getitem__) == sorted(range(n), key=last.__getitem__)
    return last


def records_for(last):
    """Build each occurrence's record and all offers; check the cycle independently."""
    n = len(last)
    first = "".join(sorted(last))
    cursor = {c: first.index(c) for c in "abc"}
    runs = Counter()
    records = [None] * n
    offers = {}
    psi = sorted(range(n), key=last.__getitem__)
    source = 0
    for letter, group in groupby(last):
        size = sum(1 for _ in group)
        low = cursor[letter]
        high = low + size
        record = (low, high, source)
        assert size <= 2
        assert psi[low:high] == list(range(source, source + size))
        records[low:high] = [record] * size
        successor = high if high < n and first[high] == letter else first.index(letter)
        offers[record] = (successor, *range(source, source + size))
        cursor[letter] = high
        runs[letter] += 1
        source += size
    seen = set()
    x = 0
    while x not in seen:
        seen.add(x)
        x = psi[x]
    assert x == 0 and len(seen) == n
    k = tuple(runs[c] for c in "abc")
    assert k[2] == 1 and k[0] - k[1] in (0, 1)
    if n <= 32:
        expected_first, expected_records, _, _ = prepare(last)
        assert first == expected_first and records == expected_records
    return k, records, offers


def explore(starts, records, offers):
    """Layer i contains all addresses first reachable after i preceding queries."""
    layer = set(starts)
    seen = set(layer)
    while layer:
        yield tuple((x, records[x]) for x in sorted(layer))
        following = {y for x in layer for y in offers[records[x]]} - seen
        seen.update(following)
        layer = following


def delay(n, records, offers):
    layers = explore([0], records, offers)
    return next(i for i, layer in enumerate(layers) if any(x >= n // 2 for x, _ in layer))


def shared_view(order):
    n = 1 << order
    starts = (0, n // 2, n - 1)
    groups = {}
    count = 0
    best_depth = -1
    for word in cycles(order):
        count += 1
        last = column(word, order)
        k, records, offers = records_for(last)
        assert order - 1 <= delay(n, records, offers) <= order
        # Starting at c, three legal probes offer both other bucket starts.
        path = (n - 1, n - 2, n // 2, 0)
        assert all(y in offers[records[x]] for x, y in zip(path, path[1:]))
        # Restrict to pairs with identical public data, even with every bucket seeded.
        signature = (k,)
        for depth, layer in enumerate(explore(starts, records, offers), 1):
            signature += (layer,)
            previous = groups.setdefault(signature, last)
            if previous != last and depth > best_depth:
                best_depth = depth
                best = (k, previous, last)
    assert count == 2 ** (n // 2 - order)
    if best_depth >= 0:
        k, left, right = best
        print("all starts", order, count, "cycles; identical through", best_depth,
              "calls; k =", k, left, right)
    else:
        print("all starts", order, count, "cycles; no pair identical at depth one")


if __name__ == "__main__":
    print("order, rows, run counts, paid calls to another letter from rank zero")
    for order in range(2, 15):
        last = column(first_cycle(order), order)
        k, records, offers = records_for(last)
        crossing = delay(len(last), records, offers)
        assert order - 1 <= crossing <= order
        print(order, len(last), k, crossing)
    for order in range(2, 6):
        shared_view(order)
