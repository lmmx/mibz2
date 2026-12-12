"""Trace the parent strategy found by parent_game.py (budget 18) on chosen parents, beside Smart LTR's
own parent reading (deferred.py), with the paid parent sites left for the child phase."""
import sys
from pathlib import Path
from runpy import run_path

HERE = Path(__file__).resolve().parent
G = run_path(str(HERE / "parent_game.py"), run_name="lib")
D = run_path(str(HERE / "deferred.py"), run_name="lib")
PARENTS, fits, order, pobs = G["PARENTS"], G["fits"], G["order"], G["pobs"]


def trace(word, B=18):
    target = PARENTS.index(tuple(map(int, word)))
    pool, paid, succ, budget, path = (1 << len(PARENTS)) - 1, 0, frozenset(), B, []
    while pool & (pool - 1):
        idx = [i for i in range(len(PARENTS)) if pool >> i & 1]
        for j in order(idx, paid, succ):
            groups = {}
            for i in idx:
                groups.setdefault(pobs(PARENTS[i], j), []).append(i)
            kids = {}
            useful = len(groups) > 1
            for key, members in groups.items():
                np_ = paid
                for r in range(key[2], key[3] + 1):
                    np_ |= 1 << r
                ns = frozenset(succ | {key[3] + 1})
                useful |= ns != succ or np_ != paid
                kids[key] = (sum(1 << i for i in members), np_, ns)
            if useful and all(fits(s, n, ns, budget - 1) for s, n, ns in kids.values()):
                key = pobs(PARENTS[target], j)
                pool, paid, succ = kids[key]
                budget -= 1
                path.append(j)
                break
    return path, sorted(r for r in range(8) if paid >> r & 1), budget


for w in sys.argv[1:] or ["11000001", "11100001", "10000001"]:
    path, paid, left = trace(w)
    c8, pmask, _ = D["smart_parent"](tuple(map(int, w)))
    print(f"parent {w}: found strategy queries {path} ({len(path)} calls), pays {paid}, child budget {left}"
          f" | Smart LTR: {c8} calls, pays {sorted(r for r in range(8) if pmask >> r & 1)}")
