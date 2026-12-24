"""RLE1 emission traces on common input, compared by first mismatch.

All positions below are zero-based. A count of value 1 and a literal both
emit one byte. The oracle queries individual input bytes and a next-non-1
index. The verifier compares it with full forward RLE1 on all five phases.
"""

from itertools import combinations, groupby, product
from random import Random


def consume(phase, byte):
    # The caller has already aligned the state to this byte's run.
    return (phase + 1) % 5, byte if phase == 4 else 1


def direct(word, initial):
    phase = initial
    trace = []
    for i, byte in enumerate(word):
        if i and byte != word[i - 1] and phase != 4:
            phase = 0
        phase, weight = consume(phase, byte)
        trace.append(weight)
    return trace


def next_nonone(word):
    next_index = len(word)
    table = [len(word)] * len(word)
    for j in reversed(range(len(word))):
        if word[j] != 1:
            next_index = j
        table[j] = next_index
    return table


def first_mismatch(get_byte, next_non_one, limit, s, t):
    """Return index of the first mismatch or None using O(1) queries.

    Inputs s,t describe positions in the first byte's count cycle. 4 means
    pending. Fresh and nonmatching preceding byte both align to 0. limit
    bounds the common input even if the text's 1-run continues further.
    """
    if s == t or not limit:
        return None
    x = get_byte(0)
    j = 0
    if x != 1:
        while j < limit and get_byte(j) == x:
            if s == 4 or t == 4:
                return j
            s, t = (s + 1) % 5, (t + 1) % 5
            j += 1
        if j == limit or (s != 4 and t != 4):
            return None
        if get_byte(j) != 1:
            return j
        # At this break there is one pending state and one fresh one.
        s, t = (4, 0) if s == 4 else (0, 4)
    end = min(next_non_one(j), limit)
    length = end - j
    if end == limit:
        return None
    return end if (s + length) % 5 == 4 or (t + length) % 5 == 4 else None


def partition_from_runs(word):
    if not word:
        return (0, 0, 0, 0, 0)
    runs = groupby(word)
    x, first = next(runs)
    m = sum(1 for _ in first)
    singled = set(range(5 - min(m, 4), 5)) if x != 1 else set()
    second = next(runs, None)
    if second is not None:
        y, second_run = second
        if y != 1:
            extra = True
        else:
            length = sum(1 for _ in second_run)
            extra = length % 5 in (0, 4) and next(runs, None) is not None
        if extra:
            singled.add((4 - m) % 5)
    return canonical([i if i in singled else -1 for i in range(5)])


def canonical(items):
    unique = []
    labels = []
    for value in items:
        if value not in unique:
            unique.append(value)
        labels.append(unique.index(value))
    return tuple(labels)


def check(word):
    traces = [direct(word, s) for s in range(5)]
    classes = canonical(traces)
    assert partition_from_runs(word) == classes
    if not any(word[i : i + 4] == (1, 1, 1, 1) for i in range(len(word) - 3)):
        assert classes == canonical([trace[:4] for trace in traces])
    skips = next_nonone(word)
    for s, t in combinations(range(5), 2):
        expected = next((j for j, (a, b) in enumerate(zip(traces[s], traces[t])) if a != b), None)
        assert expected == first_mismatch(word.__getitem__, skips.__getitem__, len(word), s, t)
    return classes


def main():
    seen = set()
    total = 0
    for length in range(10):
        for word in product((0, 1, 2), repeat=length):
            seen.add(check(word))
            total += 1
    rng = Random(528)
    for _ in range(1000):
        word = tuple(
            x for _ in range(8) for x in [rng.choice((0, 1, 2, 9, 255))] * rng.randrange(1, 130)
        )
        seen.add(check(word))
        total += 1
    assert len(seen) == 9
    print(f"{total} words, {total * 10} direct pair comparisons, {len(seen)} partitions.")


if __name__ == "__main__":
    main()
