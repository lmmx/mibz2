#!/usr/bin/env python3
"""Exact coarse-cache witnesses; standard library only, no timing claims."""

import hashlib
import itertools
import json
from pathlib import Path


def validate_word(word):
    if any(type(x) is not int or not 0 <= x < 3 for x in word):
        raise ValueError("expected symbols 0, 1 or 2")


def family(k, arm):
    """Return a cyclic slab word, whose first element is the marked source."""
    if type(k) is not int or k < 1:
        raise ValueError("k must be a positive integer")
    if arm == "high":
        return [0, 1, 2, 0, 2, 1] * k
    if arm == "low":
        closed = [0, 1] + [2, 1] * k + [0] + [1, 0] * (k - 1) + [2, 0] * k
        return closed[:-1]
    raise ValueError("unknown arm")


def lift(word):
    """Wire a word into one cycle in contiguous, occurrence-ranked slab rows.

    Returns (p, slab_of_row, marked_row). Construction uses O(n) time/space.
    The auxiliary cycle-order row list is construction scratch, not a product.
    """
    validate_word(word)
    if not word:
        raise ValueError("cannot lift an empty cycle")
    counts = [word.count(s) for s in range(3)]
    next_row = [0, counts[0], counts[0] + counts[1]]
    rows = []
    for s in word:
        rows.append(next_row[s])
        next_row[s] += 1
    p = [0] * len(word)
    for x, y in zip(rows, rows[1:] + rows[:1]):
        p[x] = y
    return p, [s for s in range(3) for _ in range(counts[s])], rows[0]


def orbit(p, marked):
    """Validate a dense bijection and return only its marked cycle in order."""
    n = len(p)
    if not n or type(marked) is not int or not 0 <= marked < n:
        raise ValueError("invalid marked row")
    if any(type(x) is not int for x in p) or sorted(p) != list(range(n)):
        raise ValueError("not a permutation")
    rows = []
    x = marked
    while not rows or x != marked:
        rows.append(x)
        x = p[x]
    return rows


def matrix(p, slabs):
    result = [[0] * 3 for _ in range(3)]
    for x, y in enumerate(p):
        result[slabs[x]][slabs[y]] += 1
    return result


def lru_laps(word, capacity=2):
    """Independent timestamp-based LRU simulator; return cold and warm misses."""
    validate_word(word)
    if type(capacity) is not int or capacity < 1:
        raise ValueError("capacity must be positive")
    resident = {}
    tick = 0
    counts = []
    for _ in range(2):
        misses = 0
        for page in word:
            if page not in resident:
                misses += 1
                if len(resident) == capacity:
                    del resident[min(resident, key=resident.get)]
            resident[page] = tick
            tick += 1
        counts.append(misses)
    return tuple(counts)


def cyclic_two_slot_misses(word):
    """Exact warm LRU2 misses using cyclic run collapse and distinct trigrams.

    Applies to finite traces over <=3 page names, including self repeats.
    O(n) time, O(number of runs) scratch in this reference. Not a hardware model.
    """
    validate_word(word)
    runs = [x for i, x in enumerate(word) if i == 0 or x != word[i - 1]]
    if len(runs) > 1 and runs[0] == runs[-1]:
        runs.pop()
    if len(set(runs)) <= 2:
        return 0
    return sum(x != runs[i - 2] for i, x in enumerate(runs))


def no_self_row_misses(p, slabs):
    """Exact sum over separately warmed cycles when every step changes slab.

    Uses p(x), p(p(x)); does not materialize an orbit transcript. Requires a
    prevalidated bijection and a slab value per row, and checks those premises.
    """
    n = len(p)
    if len(slabs) != n or any(type(x) is not int for x in p) or sorted(p) != list(range(n)):
        raise ValueError("invalid dense permutation or slab length")
    validate_word(slabs)
    if any(slabs[x] == slabs[y] for x, y in enumerate(p)):
        raise ValueError("adjacent equal slabs require run collapse")
    return sum(slabs[x] != slabs[p[y]] for x, y in enumerate(p))


def band_count(p):
    return 1 + sum(y != p[i - 1] + 1 for i, y in enumerate(p) if i)


def check():
    witness_rows = []
    checks = 0
    rotation_checks = 0
    for k in list(range(1, 129)) + [256, 1024, 4096]:
        pair = []
        for arm in ("low", "high"):
            word = family(k, arm)
            p, slabs, marked = lift(word)
            rows = orbit(p, marked)
            assert len(rows) == len(p) == 6 * k
            assert marked == 0
            assert [slabs[x] for x in rows] == word
            assert [slabs.count(s) for s in range(3)] == [2 * k] * 3
            assert bytes([120] * len(rows)) == b"x" * (6 * k)
            w = matrix(p, slabs)
            assert w == [[0 if a == b else k for b in range(3)] for a in range(3)]
            for mask in range(8):
                direct = sum(bool(mask & (1 << slabs[x])) and bool(mask & (1 << slabs[y]))
                             for x, y in enumerate(p))
                chosen = mask.bit_count()
                assert direct == k * chosen * (chosen - 1)
            cold, warm = lru_laps(word)
            assert (cold, warm) == ((5, 4) if arm == "low" else (4 * k + 1, 4 * k))
            assert cyclic_two_slot_misses(word) == warm == no_self_row_misses(p, slabs)
            assert lru_laps(word, 1) == (6 * k, 6 * k)
            assert lru_laps(word, 3) == (3, 0)
            inverse = [0] * len(p)
            for x, y in enumerate(p):
                inverse[y] = x
            back = [slabs[x] for x in orbit(inverse, marked)]
            assert lru_laps(back)[1] == warm == no_self_row_misses(inverse, slabs)
            if k <= 12:
                for start in range(len(p)):
                    trace = [slabs[x] for x in orbit(p, start)]
                    assert lru_laps(trace)[1] == cyclic_two_slot_misses(trace) == warm
                    rotation_checks += 1
            payload = json.dumps(p, separators=(",", ":")).encode()
            pair.append({"arm": arm, "cold": cold, "warm": warm,
                         "bands_unmatched": band_count(p), "p_sha256": hashlib.sha256(payload).hexdigest()})
            checks += 1
        assert pair[1]["warm"] == k * pair[0]["warm"]
        witness_rows.append({"k": k, "n": 6 * k, "dense_u32_and_u8_bytes": 30 * k,
                             "arms": pair})

    words = 0
    for length in range(1, 10):
        for word in itertools.product(range(3), repeat=length):
            assert cyclic_two_slot_misses(word) == lru_laps(word)[1]
            p, slabs, mark = lift(word)
            trace = [slabs[x] for x in orbit(p, mark)]
            assert trace == list(word)
            if all(slabs[x] != slabs[y] for x, y in enumerate(p)):
                assert no_self_row_misses(p, slabs) == lru_laps(word)[1]
            words += 1
    assert cyclic_two_slot_misses([]) == 0
    assert orbit([1, 0, 3, 2], 0) == [0, 1]
    assert no_self_row_misses([1, 0, 3, 2], [0, 1, 1, 2]) == 0

    invalid = [lambda: family(0, "low"), lambda: family(-1, "low"),
               lambda: family(True, "high"), lambda: family(1, "unknown"),
               lambda: lift([]), lambda: lift([3]), lambda: lift([True]),
               lambda: orbit([], 0), lambda: orbit([0, 0], 0),
               lambda: orbit([1], 0), lambda: orbit([0], 1),
               lambda: no_self_row_misses([0], [0]),
               lambda: no_self_row_misses([1, 0], [0]),
               lambda: lru_laps([0], 0), lambda: cyclic_two_slot_misses([-1])]
    for reject in invalid:
        try:
            reject()
        except ValueError:
            pass
        else:
            raise AssertionError("invalid input accepted")
    return {"family_instances": checks, "marked_rotation_checks": rotation_checks,
            "exhaustive_ternary_words": words, "invalid_rejections": len(invalid),
            "failures": 0, "witnesses": witness_rows}


if __name__ == "__main__":
    result = check()
    path = Path(__file__).parent / "data" / "finite.json"
    data = json.dumps(result, indent=2, sort_keys=True) + "\n"
    path.write_text(data)
    print(json.dumps({k: v for k, v in result.items() if k != "witnesses"}, sort_keys=True))
    print("finite.json sha256", hashlib.sha256(data.encode()).hexdigest())
