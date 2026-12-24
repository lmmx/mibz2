"""Compare conditional BEST cofactors and least queue certificates to actual rooted words."""

from collections import Counter, defaultdict
from itertools import combinations, permutations, product


def choices(entries):
    counts = Counter(entries)

    def visit(prefix):
        if len(prefix) == len(entries):
            yield prefix
        for ch in sorted(counts):
            if counts[ch]:
                counts[ch] -= 1
                yield from visit(prefix + ch)
                counts[ch] += 1

    return tuple(visit(""))


def minor(rows, root):
    vertices = sorted(set(rows) - {root})
    mat = [[sum(rows[v].values()) * int(v == w) - rows[v][w] for w in vertices] for v in vertices]
    total = 0
    for order in permutations(range(len(mat))):
        inversions = sum(x > y for i, x in enumerate(order) for y in order[i + 1 :])
        term = (-1) ** inversions
        for i, j in enumerate(order):
            term *= mat[i][j]
        total += term
    return total


def cofactor(allowed, root):
    return len(allowed[root]) * minor(
        {v: Counter(q[-1] for q in opts) for v, opts in allowed.items()}, root
    )


def predicted(queues, possible, root):
    required = set()
    for v, q in queues.items():
        for alt in possible[v]:
            if alt == q:
                continue
            if v == root:
                required.add(v)
                break
            node = alt[-1]
            while node not in (v, root):
                node = queues[node][-1]
            if node == root:
                required.add(v)
                break
    return required


def project(q, mode):
    if mode == "entire":
        return q
    if mode == "last":
        return q[-1]
    return q[0]


def run():
    totals = Counter()
    for alphabet, cap in [("ab", 9), ("abc", 7)]:
        for n in range(1, cap + 1):
            families = defaultdict(list)
            for word in product(alphabet, repeat=n):
                root, first = word[0], word[1 % n]
                queues = dict.fromkeys(sorted(set(word)), "")
                for a, b in zip(word, word[1:] + word[:1]):
                    queues[a] += b
                inventory = tuple((v, "".join(sorted(q))) for v, q in queues.items())
                families[root, first, inventory].append(queues)
            for (root, first, inventory), family in families.items():
                possible = {v: choices(q) for v, q in inventory}
                possible[root] = tuple(q for q in possible[root] if q.startswith(first))
                assert cofactor(possible, root) == len(family)
                totals["rooted families"] += 1
                for size in range(1 + len(possible)):
                    for observed in combinations(possible, size):
                        for mode in ("entire", "last", "first"):
                            groups = Counter(
                                tuple(project(q[v], mode) for v in observed) for q in family
                            )
                            for answers, count in groups.items():
                                candidates = possible.copy()
                                for v, val in zip(observed, answers):
                                    candidates[v] = tuple(
                                        s for s in possible[v] if project(s, mode) == val
                                    )
                                assert cofactor(candidates, root) == count
                                totals["conditional counts"] += 1
                            if mode == "entire":
                                for q in family:
                                    unique = groups[tuple(q[v] for v in observed)] == 1
                                    assert unique == (predicted(q, possible, root) <= set(observed))
                                    totals["certificate tests"] += 1
                # An impossible row report and an impossible combination are different cases.
                empty = dict(possible)
                empty[root] = ()
                assert cofactor(empty, root) == 0
    assert cofactor({"a": ("bc",), "b": ("ac",), "c": ("ab",)}, "a") == 0
    print(dict(totals))


if __name__ == "__main__":
    run()
