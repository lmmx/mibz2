"""Unbounded positive integer run lengths. Requires z3-solver; --solver cvc5 additionally needs cvc5."""
from argparse import ArgumentParser
from collections import Counter
from itertools import combinations, combinations_with_replacement, groupby, permutations

import z3


def records(letters, widths):
    """Records in L order. Their F domains follow stable occurrence order."""
    cursor = {letter: sum(w for c, w in zip(letters, widths) if c < letter)
              for letter in "abc"}
    source = 0
    result = []
    for c, w in zip(letters, widths):
        low = cursor[c]
        result.append((low, low + w, source))
        cursor[c] += w
        source += w
    return result


def overlap(source, destination):
    """Does the source record offer a rank in the destination record?"""
    low, high, target = source
    lo, hi, _ = destination
    return z3.And(target < hi, target + high - low > lo)


def require_connected(solver, table, label):
    # One permutation cycle gives a connected undirected graph after ranks
    # collapse to their containing records. The converse need not hold.
    size = len(table)
    order = [z3.Int(f"{label}_order_{i}") for i in range(size)]
    solver.add(order[0] == 0)
    for i in range(1, size):
        neighbors = [z3.And(order[j] < order[i],
                            z3.Or(overlap(table[i], table[j]), overlap(table[j], table[i])))
                     for j in range(size) if j != i]
        solver.add(z3.Or(*neighbors))


def formula(first, second, common, threshold, pinned=None):
    """Necessary conditions for a primitive pair requiring >= threshold calls."""
    size = len(first)
    assert Counter(first) == Counter(second)
    solver = z3.SolverFor("QF_LIA")
    widths = [[z3.Int(f"{label}_{i}") for i in range(size)] for label in ("u", "v")]
    left, right = widths
    solver.add(*[w >= 1 for row in widths for w in row])
    if pinned:
        for variables, values in zip(widths, pinned):
            solver.add(*[w == value for w, value in zip(variables, values)])
    for c in "abc":
        solver.add(sum(w for ch, w in zip(first, left) if ch == c) ==
                   sum(w for ch, w in zip(second, right) if ch == c))
    if first == second:
        solver.add(z3.Or(*[a != b for a, b in zip(left, right)]))

    table, other = records(first, left), records(second, right)
    primaries = [i for i, c in enumerate(first) if c == common]
    other_primaries = [j for j, c in enumerate(second) if c == common]
    for i, j in zip(primaries, other_primaries):
        solver.add(*[a == b for a, b in zip(table[i], other[j])])

    height = [z3.Int(f"height_{i}") for i in range(size)]
    solver.add(*[z3.And(h >= 1, h <= threshold) for h in height])
    solver.add(z3.Or(*[height[i] == threshold for i in primaries]))
    for i, (record, c) in enumerate(zip(table, first)):
        matches = [z3.And(*[a == b for a, b in zip(record, candidate)])
                   for d, candidate in zip(second, other) if d == c]
        solver.add(z3.Or(height[i] == 1, *matches))
        next_run = first.find(c, i + 1)
        if next_run < 0:
            next_run = first.index(c)
        solver.add(height[next_run] >= height[i] - 1)
        for j, dest in enumerate(table):
            solver.add(z3.Implies(overlap(record, dest), height[j] >= height[i] - 1))

    require_connected(solver, table, "first")
    require_connected(solver, other, "second")
    return solver


def check(solver, engine):
    if engine == "z3":
        return str(solver.check())
    import cvc5

    manager = cvc5.TermManager()
    other = cvc5.Solver(manager)
    parser = cvc5.InputParser(other)
    smt = "(set-logic QF_LIA)\n" + solver.sexpr() + "\n(check-sat)"
    parser.setStringInput(cvc5.InputLanguage.SMT_LIB_2_6, smt, "run-length systems")
    while not parser.done():
        command = parser.nextCommand()
        if command.isNull():
            break
        response = command.invoke(other, parser.getSymbolManager())
        if command.getCommandName() == "check-sat":
            return response.strip()
        assert not response.strip(), response
    raise ValueError("missing check-sat")


def run_form(word):
    groups = [(c, sum(1 for _ in run)) for c, run in groupby(word)]
    return "".join(c for c, _ in groups), [w for _, w in groups]


def controls(engine):
    first, u = run_form("baccbabbccbb")
    second, v = run_form("babccabbccbb")
    for depth, expected in [(6, "sat"), (7, "unsat")]:
        answer = check(formula(first, second, "a", depth, (u, v)), engine)
        print("known 12-row pair; depth >=", depth, answer, flush=True)
        assert answer == expected


def census(counts, engine):
    common_max = max(counts, key=counts.get)
    y, z = [c for c in "abc" if c != common_max]
    gaps = counts[y] + counts[z]
    assert counts[common_max] == gaps + 1
    shapes = [common_max + "".join((y if i in ys else z) + common_max for i in range(gaps))
              for ys in combinations(range(gaps), counts[y])]
    threshold = gaps + 3
    stats = Counter()
    for x in "abc":
        for a, b in combinations_with_replacement(shapes, 2):
            if counts[x] + max(counts[c] for c in "abc" if c != x) < threshold:
                stats["direct bound"] += 1
                continue
            status = check(formula(a, b, x, threshold), engine)
            stats[status] += 1
            assert status == "unsat", (counts, a, b, x, status)
    print("runs", tuple(counts[c] for c in "abc"), "run orders", len(shapes), dict(stats), flush=True)
    return stats


if __name__ == "__main__":
    args = ArgumentParser()
    args.add_argument("--solver", choices=("z3", "cvc5"), default="z3")
    args.add_argument("--larger", action="store_true", help="also check (3,7,3)")
    options = args.parse_args()
    controls(options.solver)
    vectors = sorted(set(permutations((1, 2, 4))) | set(permutations((2, 2, 5))))
    if options.larger:
        vectors.append((3, 7, 3))
    total = Counter()
    for vector in vectors:
        total.update(census(dict(zip("abc", vector)), options.solver))
    print("total", options.solver, dict(total))
