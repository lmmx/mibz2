"""Exact primary-seeded one-step transcripts on primitive three-letter columns."""
from collections import Counter, defaultdict
from itertools import groupby, product


def prepare(last):
    """The oracle indexes records densely for tests. One run produces one triple."""
    first = "".join(sorted(last))
    cursor = {c: first.index(c) for c in "abc"}
    records = [None] * len(last)
    counts = Counter()
    source = 0
    for letter, run in groupby(last):
        size = sum(1 for _ in run)
        low = cursor[letter]
        high = low + size
        records[low:high] = [(low, high, source)] * size
        counts[letter] += 1
        cursor[letter] = high
        source += size
    # Independent stable sort gives psi directly.
    psi = sorted(range(len(last)), key=last.__getitem__)
    for x, (low, high, start) in enumerate(records):
        assert low <= x < high and psi[x] == start + x - low
    orbit = []
    x = 0
    while x not in orbit:
        orbit.append(x)
        x = psi[x]
    if len(orbit) != len(last):
        return None
    word = "".join(first[i] for i in orbit)
    rotations = {}
    for i, q in enumerate(orbit):
        rotations[q] = word[i:] + word[:i]
    return first, records, counts, rotations


def after_reply(first, record, eligible, covered):
    low, high, start = record
    letter = first[low]
    successor = high if high < len(first) and first[high] == letter else first.index(letter)
    return (eligible | {successor} | set(range(start, start + high - low)),
            covered | set(range(low, high)))


def affordable(first, candidates, eligible, covered, depth):
    """Existential strategy, universal replies, per-input two-cheapest-run budget."""
    if len({word for _, _, word in candidates}) == 1:
        return True
    if any(budget <= depth for _, budget, _ in candidates):
        return False
    for address in eligible - covered:
        replies = defaultdict(list)
        for candidate in candidates:
            replies[candidate[0][address]].append(candidate)
        if all(affordable(first, pool, *after_reply(first, rec, eligible, covered), depth + 1)
               for rec, pool in replies.items()):
            return True
    return False


def census(n):
    classes = defaultdict(list)
    transcripts = defaultdict(set)
    for letters in product("abc", repeat=n):
        if len(set(letters)) < 3:
            continue
        prepared = prepare("".join(letters))
        if prepared is None:
            continue
        first, records, counts, rotations = prepared
        runs = sum(counts.values())
        for q, word in rotations.items():
            classes[first, runs, q].append((records, runs - max(counts.values()), word))
            bucket = tuple(sorted({rec for c, rec in zip(first, records) if c == first[q]}))
            transcripts[first, runs, q, bucket].add(word)
    over_budget = sum(not affordable(first, pool, {q}, set(), 0)
                      for (first, _, q), pool in classes.items())
    ambiguous = sum(len(words) > 1 for words in transcripts.values())
    return sum(map(len, classes.values())), ambiguous, over_budget


if __name__ == "__main__":
    print("length marked_columns ambiguous_complete_primary_buckets over_budget_public_classes")
    rows = [census(n) for n in range(3, 9)]
    for n, row in enumerate(rows, start=3):
        print(n, *row)
    assert next(n for n, (_, a, _) in enumerate(rows, 3) if a) == 4
    assert next(n for n, (_, _, b) in enumerate(rows, 3) if b) == 6
    for last, q, addresses, word in [
        ("caab", 3, [3], "caab"), ("cbaa", 3, [3], "caba"),
        ("bbcaab", 5, [5, 2], "cbabab"), ("bbcbaa", 5, [5, 2], "cbabba"),
    ]:
        first, records, counts, rotations = prepare(last)
        eligible, covered = {q}, set()
        transcript = []
        for address in addresses:
            assert eligible - covered == {address}
            rec = records[address]
            transcript.append(rec)
            eligible, covered = after_reply(first, rec, eligible, covered)
        assert rotations[q] == word
        print(last, q, transcript, sorted(eligible - covered), word)
