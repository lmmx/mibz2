"""Independent byte-address and integer program tests on both reported optima."""

import csv, sys, warnings
import numpy as np
from scipy.optimize import milp, Bounds, LinearConstraint
from scipy.sparse import coo_matrix


def prices(w, alt, layout):
    n = int(sum(w))
    offsets = np.cumsum([0] + w)
    u = np.arange(n, dtype=np.int32)
    z = np.concatenate([u[offsets[x] + a : offsets[x] + b] for x, a, b in layout])
    assert z.size == n and np.all(np.bincount(z, minlength=n) == 1)
    pos = np.empty_like(u)
    pos[z] = u
    ret = []
    for route in (range(len(w)), alt):
        seq = np.concatenate([pos[offsets[x] : offsets[x + 1]] for x in route])
        failed = 1 + np.flatnonzero(np.diff(seq) != 1)
        blocks = set((failed[(failed % 8 != 0) & (failed < n // 8 * 8)] // 8).tolist())
        ret.extend([len(blocks), 1 + len(failed)])
    return ret


def bound(w, alt, best, joint):
    # Estimate both using physical joins and assistant-word variables.
    p = len(w)
    labels = {}
    obj = []

    def var(name, price=0):
        if name not in labels:
            labels[name] = len(obj)
            obj.append(price)
        return labels[name]

    peak = var("cost", 1)
    lower = []
    rows = []
    columns = []
    value = []

    def add(terms, rhs):
        for i, c in terms:
            rows.append(len(lower))
            columns.append(i)
            value.append(c)
        lower.append(rhs)

    ports = [[] for _ in range(2 * p)]
    jobs = []
    for side, route in enumerate([list(range(p)), alt]):
        k = 0
        words = set()
        edges = []
        for x, y in zip(route, route[1:]):
            k += w[x]
            assert (x, y) not in labels
            z = var((x, y))
            jobs.append((x, y, z))
            ports[x].append((z, -1))
            ports[p + y].append((z, -1))
            edges.append((z, 1))
            if k % 8 and k < sum(w) // 8 * 8:
                h = var(("word", side, k // 8))
                words.add(h)
                add([(z, 1), (h, 1)], 1)
        add([(peak, 1)] + [(h, -1) for h in words], 0)
        if joint:
            add(edges, p - 1 - p // 2)
    for group in ports:
        add(group, -1)
    upper = np.ones(len(obj))
    upper[0] = p
    count = 0
    while True:
        matrix = coo_matrix(
            (value, (rows, columns)), shape=(len(lower), len(obj))
        ).tocsc()
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", RuntimeWarning)
            o = milp(
                obj,
                integrality=1,
                bounds=Bounds(0, upper),
                constraints=LinearConstraint(matrix, lower, np.inf),
                options={"threads": 1, "mip_rel_gap": 0.0},
            )
        assert o.success and abs(o.fun - round(o.fun)) < 1.0e-6
        assert round(o.fun) <= best, (o.fun, best)
        if not joint or round(o.fun) == best:
            return round(o.fun), count
        # A cheaper incidence optimum must contain a cycle. No internal cut
        # is possible under the two tight range bounds on these instances.
        succ = {x: (y, z) for x, y, z in jobs if o.x[z] > 0.5}
        left = set(range(p))
        bad = False
        while left:
            start = here = next(iter(left))
            chain = []
            while here in left:
                left.remove(here)
                if here not in succ:
                    here = None
                    break
                here, z = succ[here]
                chain.append((z, -1))
            if here == start:
                count += 1
                bad = True
                add(chain, 1 - len(chain))
        assert bad, (o.fun, best)


def main(args):
    wreader = csv.DictReader(open(args[0]), delimiter="\t")
    reads = [csv.DictReader(open(a)) for a in args[1:]]
    blocks = bytes_ = loops = both = direct = 0
    for a, b, c in zip(wreader, *reads, strict=True):
        assert a["id"] == b["id"] == c["id"]
        w, alt = (
            [int(j) for j in a[key].split(",")] for key in ["widths", "alternate"]
        )
        p = len(w)
        blocks += 1
        bytes_ += sum(w)
        cost = prices(
            w, alt, [tuple(map(int, i.split("/"))) for i in b["layout"].split()]
        )
        assert cost == [int(b[k]) for k in ("a", "readsA", "b", "readsB")]
        goal = int(b["optimum"])
        direct += goal
        assert goal == max(cost[::2])
        low = bound(w, alt, goal, False)[0]
        assert low == int(b["lower"]) == goal - (a["id"] == "52")
        cost = prices(w, alt, [(i, 0, w[i]) for i in map(int, c["plan"].split())])
        assert (
            cost[::2] == [int(c[k]) for k in ("A", "B")]
            and cost[1::2] == [1 + p // 2] * 2
        )
        goal = int(c["joint"])
        both += goal
        assert goal == max(cost[::2])
        exact, cycles = bound(w, alt, goal, True)
        assert exact == goal
        loops += cycles
        if blocks % 25 == 0:
            print(blocks, direct, both, loops, flush=True)
    print("totals", blocks, bytes_, direct, both, "subtour cuts", loops)
    assert blocks == 233 and bytes_ == 209691304 and direct == 4750 and both == 4882


if __name__ == "__main__":
    main(sys.argv[1:])
