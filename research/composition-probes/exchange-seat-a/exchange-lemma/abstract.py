"""The exchange lemma is false for general monotone-coupled product games
(2026-12-12-1235-seat-a-interleaving-small#1).

Abstract model with the same coupling as the two-level tile class:
- a parent pool and a child pool, chosen independently by the adversary;
- parent queries: outcome depends only on the parent; a paid parent query may UNLOCK child queries;
- child queries: outcome depends only on the child; legal only once unlocked (unlocks never lapse);
- the reader must identify both. Cost = number of queries, worst case.
PF (parent-first): no child query until the parent pool is a single word; parent queries remain
allowed afterwards (the 11:40 'deferred payments'). IL: any order.

Instance: parents {p1, p2}; parent queries A and B each separate p1 from p2 (either identifies
the parent). A unlocks child query x, B unlocks child query y. Children {c11, c12, c21, c22}.
z (always legal) reveals the group (1 or 2); x separates c11/c12 and answers 'n' on group 2;
y separates c21/c22 and answers 'n' on group 1.
"""
from functools import lru_cache

PARENTS = ("p1", "p2")
CHILDREN = ("c11", "c12", "c21", "c22")
PQ = {"A": {"p1": 0, "p2": 1}, "B": {"p1": 0, "p2": 1}}
UNLOCK = {"A": {"x"}, "B": {"y"}}
CQ = {"z": {"c11": 1, "c12": 1, "c21": 2, "c22": 2},
      "x": {"c11": "a", "c12": "b", "c21": "n", "c22": "n"},
      "y": {"c11": "n", "c12": "n", "c21": "a", "c22": "b"}}
ALWAYS = {"z"}


def solve(mode):
    @lru_cache(maxsize=None)
    def V(pp, cp, unlocked, done):
        if len(pp) == 1 and len(cp) == 1:
            return 0
        best = 99
        for q, ans in PQ.items():
            if q in done:
                continue
            groups = {}
            for p in pp:
                groups.setdefault(ans[p], []).append(p)
            nu = unlocked | UNLOCK[q]
            if len(groups) == 1 and nu == unlocked:
                continue
            best = min(best, 1 + max(V(tuple(g), cp, nu, done | {q}) for g in groups.values()))
        if mode == "IL" or len(pp) == 1:
            for q in sorted(ALWAYS | unlocked):
                if q in done:
                    continue
                groups = {}
                for c in cp:
                    groups.setdefault(CQ[q][c], []).append(c)
                if len(groups) == 1:
                    continue
                best = min(best, 1 + max(V(pp, tuple(g), unlocked, done | {q}) for g in groups.values()))
        return best
    return V(PARENTS, CHILDREN, frozenset(), frozenset())


if __name__ == "__main__":
    print(f"PF (parent first, deferred payments allowed) = {solve('PF')}")
    print(f"IL (interleaved)                              = {solve('IL')}")
