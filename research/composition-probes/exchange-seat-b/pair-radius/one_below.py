"""All order pairs at (3,6,3), one below the separator ceiling."""
import sys
from collections import Counter
from itertools import combinations, combinations_with_replacement, groupby, permutations

from symbolic import formula, check


def orders():
    # Six non-b runs have seven slots for six distinct separating b-runs.
    others = set(permutations("aaaccc"))
    shapes = set()
    for middle in others:
        for slots in combinations(range(7), 6):
            word = "".join(("b" if i in slots else "") + c for i, c in enumerate((*middle, "")))
            if all(a != b for a, b in zip(word, word[1:])):
                shapes.add(word)
    return sorted(shapes)


def possible(first, second, x, threshold):
    # Primitive ternary columns cannot fix the first or last rank.
    if any(s[0] == "a" or s[-1] == "c" for s in (first, second)):
        return False
    if (first[0] == x) != (second[0] == x) or (first[-1] == x) != (second[-1] == x):
        return False
    for y in set("abc") - {x}:
        def signatures(s):
            return [(s[:i].count(x), y not in s[:i], y not in s[i+1:])
                    for i, c in enumerate(s) if c == y]

        left = signatures(first)
        right = set(signatures(second))
        # An identical y record lies between the same fixed x runs and has
        # the same domain's initial/final status inside its y bucket.
        maybe = [v in right for v in left]
        longest = max((sum(1 for _ in g) for value, g in groupby(maybe * 2) if value), default=0)
        # At least one record of each y != x differs. After enumerating x, a
        # seed reaches some y; walking its successor needs <= longest+1 calls.
        if first.count(x) + min(len(left) - 1, longest) + 1 >= threshold:
            return True
    return False


def main(x):
    shapes = orders()
    stats = Counter()
    for a, b in combinations_with_replacement(shapes, 2):
        if not possible(a, b, x, 9) or not possible(b, a, x, 9):
            stats["direct bound"] += 1
            continue
        solver = formula(a, b, x, 9)
        status = check(solver, "z3")
        stats[status] += 1
        if status != "unsat":
            print("inspect", x, a, b, status, solver.model() if status == "sat" else "", flush=True)
            return 1
    print("runs (3,6,3), common", x, "orders", len(shapes), "cases", dict(stats), flush=True)
    return 0


if __name__ == "__main__":
    assert sys.argv[1] in ("a", "b", "c")
    sys.exit(main(sys.argv[1]))
