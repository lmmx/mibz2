"""Finish a certified mirror prefix and price the two-suffix-run case exactly."""

from collections import Counter, defaultdict
from itertools import combinations, product
from pathlib import Path
from random import Random
from runpy import run_path

SEAT = Path(__file__).resolve().parents[1]
bridge = run_path(str(SEAT / "mirror-bridge/check.py"))
Column = bridge["Column"]
Reader = bridge["Reader"]
decide = run_path(str(SEAT / "bucket-access/check.py"))["decide"]

WITNESS = (
    "bbaabbcccbabcabbcbbbb",
    "bbaabbcccbabcbbacbbbb",
    "bbaabbcccbbacbbbcbbab",
    "bbaabbcccbbbcbbbcabab",
)


def observe(column, primary):
    reader = Reader(column, primary)
    reader.enumerate(primary)
    _, trace = reader.bridge()
    p = reader.known.index("c")
    ordered = [rec for _, rec in reversed(trace)]
    if ordered[0][0] != column.a or ordered[0][2] != 0:
        return None
    if any(left[1] != right[0] for left, right in zip(ordered, ordered[1:])):
        return None
    lo, hi, start = ordered[-1]
    if start + hi - lo != p:
        return None
    # Domains account for every b occurrence through p, and the enumerated c's
    # start at p. The transcript now certifies the complete binary prefix.
    for i in range(p):
        if reader.known[i] is None:
            reader.known[i] = "a"
    return reader, ordered, p


def finish(column, reader, ordered, p):
    after_bridge = len(reader.paid)
    h = reader.known[:p].count("a")
    t = column.counts["a"] - (len(ordered) - 1)
    assert t >= 1 and reader.known[:p] == list(column.last[:p])
    if h not in reader.eligible:
        assert len(ordered) >= 2 and ordered[1][2] >= column.a
        reader.query(0)
        assert all(q in reader.eligible for q in range(column.a))
    rank = h
    while rank < column.a:
        lo, hi, start = reader.query(rank)
        assert lo == rank and start > p
        rank = hi
    reader.finish_by_complement("b")
    extra = len(reader.paid) - after_bridge
    assert extra in (t, t + 1)
    assert len(reader.paid) <= column.counts["c"] + column.counts["a"] + 2
    return t, extra


def census():
    print(" n  columns  primaries  two-run traces  largest t")
    for n in range(3, 14):
        counts = Counter()
        for tail in product("abc", repeat=n - 1):
            last = "b" + "".join(tail)
            if "a" not in last or "c" not in last or last.index("c") < last.count("a"):
                continue
            column = Column(last)
            if column.counts["b"] < max(column.counts.values()) or not column.primitive():
                continue
            qualified = False
            for primary in range(column.c0, n):
                seen = observe(column, primary)
                if seen is None:
                    break  # the c enumeration offers the same b seeds for every c-primary
                t, _ = finish(column, *seen)
                qualified = True
                counts["primaries"] += 1
                counts["two"] += t == 2
                counts["max_t"] = max(counts["max_t"], t)
            counts["columns"] += qualified
        print(f"{n:2} {counts['columns']:8} {counts['primaries']:10} "
              f"{counts['two']:15} {counts['max_t']:10}")


def large_suffixes():
    rng = Random(9157)
    print("suffix runs  rows  calls after bridge")
    for t in (3, 8, 16, 32):
        prefix = "b" * t + "a" * t + "b" * t
        for _ in range(10000):
            parts = ["c"]
            for _ in range(t):
                parts.extend(("b" * rng.randint(1, 4), "a"))
                if rng.randrange(2):
                    parts.append("c" * rng.randint(1, 3))
            parts.append("b" * rng.randint(1, 4))
            c = Column(prefix + "".join(parts))
            if c.counts["b"] < max(c.counts.values()) or not c.primitive():
                continue
            for q in range(c.c0, c.n):
                reader, ordered, p = observe(c, q)
                assert finish(c, reader, ordered, p) == (t, t + 1)
            print(f"{t:11} {c.n:5} {t+1:19}")
            break
        else:
            raise AssertionError(f"no primitive sample for {t=}")


def witness():
    cols = [Column(last) for last in WITNESS]
    public = cols[0]
    pool = [(c.last, c.records) for c in cols]
    print("witness H=(4,12,5), K=(3,6,3)")
    for c in cols:
        assert c.primitive() and c.first == public.first and c.counts == public.counts
        assert (c.a, c.b, c.n - c.c0) == (4, 12, 5)
        assert tuple(c.counts[ch] for ch in "abc") == (3, 6, 3)
        assert c.records == bridge["UPSTREAM"](c.last)[1]
    for primary in range(public.c0, public.n):
        prefix_traces = []
        for c in cols:
            reader, ordered, p = observe(c, primary)
            prefix_traces.append((sorted(reader.paid), sorted(reader.eligible)))
            assert finish(c, reader, ordered, p) == (2, 3)
        assert all(trace == prefix_traces[0] for trace in prefix_traces)
        _, eligible = prefix_traces[0]
        assert not decide(public.first, pool, primary, 2, starts=eligible)
        assert decide(public.first, pool, primary, 3, starts=eligible)
    # A direct one-call test independent of the recursive solver: retain a common
    # first reply for which no eligible second query differentiates all survivors.
    reader, _, _ = observe(public, public.c0)
    for q in sorted(reader.eligible):
        if public.records[q] in reader.paid:
            continue
        groups = defaultdict(list)
        for i, c in enumerate(cols):
            groups[c.records[q]].append(i)
        for rec, ids in groups.items():
            lo, hi, start = rec
            offered = reader.eligible | {public.successor(rec)} | set(range(start, start + hi - lo))
            if all(len({cols[i].records[y] for i in ids}) < len(ids) for y in offered):
                print(f"first {q:2}: reply {rec}, survivors {''.join('ABCD'[i] for i in ids)}")
                break
        else:
            raise AssertionError(f"first rank {q} can identify every branch in two")
    assert not decide(public.first, pool, public.c0, 3)
    assert decide(public.first, pool, public.c0, 4)
    print("same four candidates from fresh primary 16: optimum 4")


def one_skip():
    word = "bbbaaabbaaabbbbbbaabbbbbbabbbbbbbcbbacbbbabb"
    c = Column(word)
    assert c.primitive()
    reader = Reader(c, c.c0)
    reader.enumerate(c.c0)
    _, trace = reader.bridge()
    p = word.index("c")
    h = word[:p].count("a")
    assert (p, h, c.a) == (33, 9, 11)
    assert [rec[2] for _, rec in trace] == [26, 19, 11, 0]
    # The second prefix b-run is the sole skipped record. Its legal successor
    # address comes from the first b record at the end of the descent.
    reader.query(c.successor(trace[-1][1]))
    assert [rec[2] for rec in sorted(reader.paid) if rec[0] < c.c0] == [0, 6, 11, 19, 26]
    suffix = set(range(h, c.a))
    for q in reader.eligible:
        lo, hi, start = rec = c.records[q]
        offers = set(range(start, start + hi - lo)) | {c.successor(rec)}
        assert not suffix & (offers | reader.eligible)

    # All suffix c positions and both a occurrences are known in number. Every
    # pair of possible non-c positions can be checked against the public class.
    free = [q for q in range(p, c.n) if word[q] != "c"]
    pool = []
    for ranks in combinations(free, 2):
        chars = list(word[:p] + word[p:].replace("a", "b"))
        for q in ranks:
            chars[q] = "a"
        cand = Column("".join(chars))
        if cand.counts == c.counts and cand.primitive():
            assert cand.first == c.first and all(
                cand.records[lo] == (lo, hi, start) for lo, hi, start in reader.paid
            )
            pool.append((cand.last, cand.records))
    assert len(pool) == 4
    assert not decide(c.first, pool, c.c0, 1, starts=reader.eligible)
    assert decide(c.first, pool, c.c0, 2, starts=reader.eligible)
    print("one skipped b at n=44: every first reply misses suffix a ranks 9,10; "
          "the four compatible columns have remaining depth 2")


if __name__ == "__main__":
    census()
    large_suffixes()
    witness()
    one_skip()
