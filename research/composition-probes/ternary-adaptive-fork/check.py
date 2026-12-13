"""Exact adaptive and pair depths in a fixed public class."""
from itertools import combinations, groupby, product
from pathlib import Path
from random import Random
from runpy import run_path

ROOT = Path(__file__).resolve().parents[1]
GEN = run_path(str(ROOT / "exchange-seat-a/excess-growth/gen.py"))
prepare, decide = GEN["prepare"], GEN["decide"]
ORACLE = run_path(str(ROOT / "ternary-bucket-reachability/check.py"))
after_reply = ORACLE["after_reply"]


def compositions(total, count):
    for cuts in combinations(range(1, total), count - 1):
        ends = (0,) + cuts + (total,)
        yield tuple(b - a for a, b in zip(ends, ends[1:]))


def columns(hist, runs):
    """Each last column has a unique letter sequence and three run-length lists."""
    rows = []
    for seq in GEN["run_sequences"](runs):
        for lengths in product(*(compositions(h, k) for h, k in zip(hist, runs))):
            parts = dict(zip("abc", map(iter, lengths)))
            last = "".join(c * next(parts[c]) for c in seq)
            data = prepare(last)
            if data is not None:
                rows.append((last, data[1]))
    return rows


def pair_depth(first, rows, q):
    """A pair-specific strategy can follow any path to its first differing reply."""
    paths = [({q}, set()) for _ in rows]
    views = [dict() for _ in rows]
    for level in range(1, len(first) + 1):
        for i, (_, records) in enumerate(rows):
            frontier, seen = paths[i]
            following = set()
            for addr in frontier:
                rec = records[addr]
                views[i][addr] = rec
                children, _ = after_reply(first, rec, set(), set())
                following.update(children)
            seen.update(frontier)
            paths[i] = (following - seen, seen)
        keys = {tuple(sorted(view.items())) for view in views}
        if len(keys) == len(rows):
            return level
    raise AssertionError("distinct columns have identical full views")


def shrink(first, rows, q, budget):
    """Halve by chunks before deleting individuals; failure is monotone."""
    keep = rows.copy()
    Random(616).shuffle(keep)
    width = len(keep) // 2
    while width:
        offset = 0
        while offset < len(keep):
            left = keep[:offset] + keep[offset + width:]
            if not decide(first, left, q, budget):
                keep = left
            else:
                offset += width
        width //= 2
    return sorted(keep)


def exact_depth(first, rows, q, upper):
    for depth in range(upper + 1):
        if decide(first, rows, q, depth):
            return depth
    raise AssertionError("bucket enumeration upper bound failed")


def report(hist, runs, q):
    first = "".join(letter * count for letter, count in zip("abc", hist))
    rows = columns(hist, runs)
    upper = sum(runs) - min(runs)
    depth = exact_depth(first, rows, q, upper)
    pairs = pair_depth(first, rows, q)
    print("hist", hist, "runs", runs, "q", q, "columns", len(rows),
          "pair", pairs, "adaptive", depth, flush=True)
    keep = rows
    if depth > pairs:
        keep = shrink(first, rows, q, depth - 1)
        assert all(decide(first, keep[:j] + keep[j+1:], q, depth - 1)
                   for j in range(len(keep)))
        print("certificate", [last for last, _ in keep],
              "pair", pair_depth(first, keep, q), flush=True)
    return first, rows, keep


def verify_fork(first, keep, q):
    """Use the earlier set-based checker, with precomputed distinct marked words."""
    def affordable(pool, eligible, covered, left):
        candidates = [(records, left, prepare(last)[3][q]) for last, records in pool]
        return ORACLE["affordable"](first, candidates, eligible, covered, 0)

    eligible, covered = {q}, set()
    for addr in (12, 15):
        assert eligible - covered == {addr}
        rec, = {records[addr] for _, records in keep}
        print("forced", addr, rec)
        eligible, covered = after_reply(first, rec, eligible, covered)
    for addr in sorted(eligible - covered):
        for rec in sorted({records[addr] for _, records in keep}):
            group = [row for row in keep if row[1][addr] == rec]
            opened, known = after_reply(first, rec, eligible, covered)
            if not affordable(group, opened, known, 2):
                assert affordable(group, opened, known, 3)
                print("third", addr, "adverse", rec, "remaining",
                      [keep.index(row) + 1 for row in group], "further", 3)
                break
        else:
            raise AssertionError("third call avoids the obstruction")
    assert affordable(keep, {q}, set(), 6) and not affordable(keep, {q}, set(), 5)


def extend_run(last, letter, index):
    parts = []
    for c, group in groupby(last):
        part = "".join(group)
        if c == letter:
            if index == 0:
                part += c
            index -= 1
        parts.append(part)
    return "".join(parts)


def check_lifts(keep, runs):
    for c, count in zip("abc", runs):
        union = {}
        for index in range(count):
            rows = []
            for last, _ in keep:
                extended = extend_run(last, c, index)
                data = prepare(extended)
                if data is not None:
                    rows.append((extended, data[1]))
                    union[extended] = data[1]
            first = "".join(sorted(extended))
            worst = max(exact_depth(first, rows, q, 7) for q in range(len(first)))
            print("extend", c, index + 1, "survivors", len(rows), "max depth", worst)
        pooled = list(union.items())
        worst = max(exact_depth(first, pooled, q, 7) for q in range(len(first)))
        print("pooled", c, "survivors", len(pooled), "max depth", worst)


if __name__ == "__main__":
    report((5, 8, 3), (3, 6, 3), 8)
    first, rows, keep = report((7, 10, 3), (2, 5, 2), 12)
    verify_fork(first, keep, 12)
    print("primary pair-depth adaptive-depth")
    for q in range(len(first)):
        print(q, pair_depth(first, rows, q), exact_depth(first, rows, q, 7))
    check_lifts(keep, (2, 5, 2))

    first = "a" * 7 + "b" * 11 + "c" * 3
    rows = columns((7, 11, 3), (2, 5, 2))
    for q in range(12, 16):
        assert decide(first, rows, q, 6) and not decide(first, rows, q, 5)
        print("full b extension", len(rows), "q", q, "pair",
              pair_depth(first, rows, q), "adaptive", 6)
