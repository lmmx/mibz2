"""T2: the initial free closure of the 17:01Z Rauzy move system, taken by streaming sweeps.

Protocol: README.md (frozen before measurement). Move system as in
docs/journal/2026-12-08-routing-and-spelling/rauzy_lane_packet_check.py: bands are the runs of
the BWT column L in fixed row coordinates; a corner is a row that is the top end of one band and
the bottom end of another; its move is free when it is a tie or its landing is already in the
footprint (the set of all top and bottom ends).

Arms: RL (right-to-left sweeps), LR (left-to-right sweeps), G (worklist closure with the 17:01Z
exact wake rule). Each must take the same number of moves, and end with no free corner.

  python3 sweeps.py small                 # exactness gate on all small single-cycle columns
  python3 sweeps.py blocks DIR OUT.jsonl  # one JSON line per block file DIR/NNN.L
"""
import heapq
import json
import os
import sys
from collections import deque


class Geo:
    """Bands in fixed coordinates. top[i], bot[i], w[i]; te: row -> band whose top ends there;
    be: row -> band whose bottom (image) ends there. A deleted band has w[i] = 0."""

    __slots__ = ("n", "top", "bot", "w", "te", "be")

    def __init__(self, column):
        n = len(column)
        starts, widths, letters = [], [], []
        x = 0
        while x < n:
            y = x + 1
            a = column[x]
            while y < n and column[y] == a:
                y += 1
            starts.append(x)
            widths.append(y - x)
            letters.append(a)
            x = y
        r = len(widths)
        bot = [0] * r
        row = 0
        for i in sorted(range(r), key=lambda i: (letters[i], i)):
            bot[i] = row
            row += widths[i]
        self.n = n
        self.top = starts
        self.bot = bot
        self.w = widths
        self.te = {starts[i] + widths[i]: i for i in range(r)}
        self.be = {bot[i] + widths[i]: i for i in range(r)}

    def copy(self):
        g = Geo.__new__(Geo)
        g.n, g.top, g.bot, g.w = self.n, self.top[:], self.bot[:], self.w[:]
        g.te, g.be = dict(self.te), dict(self.be)
        return g

    def corners(self):
        te, be = self.te, self.be
        return [c for c in te if c in be and te[c] != be[c]]

    def is_corner(self, c):
        a = self.te.get(c)
        b = self.be.get(c)
        return a is not None and b is not None and a != b

    def free(self, c):
        """The corner c's move is free (tie, or landing already in the footprint)."""
        a, b = self.te[c], self.be[c]
        wa, wb = self.w[a], self.w[b]
        if wa > wb:
            p = self.bot[a] + wa - wb
        elif wb > wa:
            p = self.top[b] + wb - wa
        else:
            return True
        return p in self.te or p in self.be

    def step(self, c):
        """Apply the move at corner c; return the surviving participants."""
        te, be, w, top, bot = self.te, self.be, self.w, self.top, self.bot
        a, b = te[c], be[c]
        wa, wb = w[a], w[b]
        if wa > wb:
            q = bot[a] + wa  # a's old bottom end
            p = q - wb
            w[a] = wa - wb
            del te[c]
            te[c - wb] = a
            del be[q]
            del be[c]
            be[p] = a
            bot[b] = p
            be[q] = b
            return (a, b)
        if wb > wa:
            tb = top[b] + wb  # b's old top end
            p = tb - wa
            w[b] = wb - wa
            del te[c]
            del te[tb]
            te[p] = b
            top[a] = p
            te[tb] = a
            del be[c]
            be[c - wa] = b
            return (a, b)
        q = bot[a] + wa
        del te[c]
        del be[q]
        del be[c]
        bot[b] = bot[a]
        be[q] = b
        w[a] = 0
        return (b,)

    def ends(self, i):
        return (self.top[i] + self.w[i], self.bot[i] + self.w[i])

    def any_free(self):
        return any(self.free(c) for c in self.corners())

    def collapsed(self):
        live = [i for i in range(len(self.w)) if self.w[i]]
        rows = sorted(r for i in live for r in range(self.top[i], self.top[i] + self.w[i]))
        idx = {r: k for k, r in enumerate(rows)}
        return sorted((idx[self.top[i]], idx[self.bot[i]], self.w[i]) for i in live)


def closure_worklist(g):
    """G: the 17:01Z worklist closure with the exact wake rule (re-test the participants' ends)."""
    ready = deque(g.corners())
    moves = tests = 0
    while ready:
        c = ready.popleft()
        if not g.is_corner(c):
            continue
        tests += 1
        if not g.free(c):
            continue
        for i in g.step(c):
            ready.extend(g.ends(i))
        moves += 1
    return moves, tests


def sweeps(g, rightwards):
    """Sweeps until one takes no move. Per sweep: (moves, corner tests)."""
    out = []
    while True:
        cs = g.corners()
        if rightwards:  # LR: cursor rises from 0; min-heap
            heap = cs
            heapq.heapify(heap)
            x = -1
        else:  # RL: cursor falls from n; max-heap of negated rows
            heap = [-c for c in cs]
            heapq.heapify(heap)
            x = g.n + 1
        moves = tests = 0
        while heap:
            v = heapq.heappop(heap)
            c = v if rightwards else -v
            if (c <= x) if rightwards else (c >= x):
                continue  # already passed (duplicate push)
            if not g.is_corner(c):
                continue
            tests += 1
            x = c
            if g.free(c):
                for i in g.step(c):
                    for e in g.ends(i):
                        if (e > x) if rightwards else (e < x):
                            heapq.heappush(heap, e if rightwards else -e)
                moves += 1
        out.append((moves, tests))
        if moves == 0:
            return out


def reach(per, total, frac):
    if total == 0:
        return 0
    acc = 0
    for k, (m, _) in enumerate(per):
        acc += m
        if acc >= frac * total:
            return k + 1
    return None


def measure(column):
    g0 = Geo(column)
    gg = g0.copy()
    F, gtests = closure_worklist(gg)
    if gg.any_free():
        raise AssertionError("worklist closure not quiescent")
    res = {"n": g0.n, "r": len(g0.w), "F": F, "G_tests": gtests}
    finals = [gg.collapsed()] if g0.n <= 64 else []
    for name, rightwards in (("RL", False), ("LR", True)):
        g = g0.copy()
        per = sweeps(g, rightwards)
        total = sum(m for m, _ in per)
        if total != F:
            raise AssertionError(f"{name} took {total} moves, worklist {F}")
        if g.any_free():
            raise AssertionError(f"{name} not quiescent")
        if finals:
            finals.append(g.collapsed())
        res[name] = {
            "sweeps": len(per) - 1,  # the last sweep takes nothing; it only confirms quiescence
            "moves": [m for m, _ in per[:-1]],
            "tests": sum(t for _, t in per),
            "to50": reach(per, F, 0.5),
            "to90": reach(per, F, 0.9),
            "to99": reach(per, F, 0.99),
        }
    if finals and not all(f == finals[0] for f in finals):
        raise AssertionError("collapsed final geometries differ")
    return res


def small():
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)),
                                    "../../../docs/journal/2026-12-08-routing-and-spelling"))
    from rauzy_pieces import single_cycle_columns
    from rauzy_lane_packet_check import geometry
    from wake_rule_check import closure_global, collapsed as ref_collapsed

    cols = shape = 0
    for col, bands in single_cycle_columns(((2, 12), (3, 8), (4, 7))):
        g = Geo(list(col))
        # the same geometry as the reference
        ref = sorted((b.top, b.bottom, b.width) for b in geometry(col).values())
        assert sorted(zip(g.top, g.bot, g.w)) == ref, col
        b = dict(bands)
        n_ref = closure_global(b)
        res = measure(list(col))
        assert res["F"] == n_ref, (col, res["F"], n_ref)
        for name, rightwards in (("RL", False), ("LR", True)):
            h = Geo(list(col))
            sweeps(h, rightwards)
            assert h.collapsed() == ref_collapsed(b), (col, name)
        cols += 1
        shape += res["RL"]["sweeps"]
    print(f"small single-cycle columns: {cols}, all arms = closure_global, same collapsed final geometry;"
          f" mean RL sweeps {shape / cols:.3f}")


def blocks(d, out):
    names = sorted(f for f in os.listdir(d) if f.endswith(".L"))
    done = set()
    if os.path.exists(out):
        done = {json.loads(l)["block"] for l in open(out)}
    with open(out, "a") as f:
        for name in names:
            k = int(name[:-2])
            if k in done:
                continue
            col = open(os.path.join(d, name), "rb").read()
            res = {"block": k, **measure(col)}
            f.write(json.dumps(res) + "\n")
            f.flush()
            print(k, res["n"], res["r"], res["F"], res["RL"]["sweeps"], res["RL"]["to90"], res["LR"]["sweeps"],
                  file=sys.stderr, flush=True)


if __name__ == "__main__":
    if sys.argv[1] == "small":
        small()
    else:
        blocks(sys.argv[2], sys.argv[3])
