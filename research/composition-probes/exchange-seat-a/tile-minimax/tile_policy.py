"""The optimal adaptive tile policy at W = 8 and 16 (tile_minimax.py), traced on Seat B's words and on
Smart LTR's worst words, beside Smart LTR's own order. Lowest-numbered optimal query at each state."""
from functools import cache
from pathlib import Path
from runpy import run_path

HERE = Path(__file__).resolve().parent
TM = run_path(str(HERE / "tile_minimax.py"))
TILES = TM["TILES"]
import sys
TM["setup"].__globals__["FREE_CUT"] = "free" in sys.argv[1:]


def policy(parent, paid, W):
    base, words = TM["setup"](parent, paid, W)
    obs = [[TM["observe"](w, j) for j in range(W)] for w in words]

    def split(pool, j):
        g = {}
        p = pool
        while p:
            lsb = p & -p; i = lsb.bit_length() - 1; p ^= lsb
            g[obs[i][j]] = g.get(obs[i][j], 0) | lsb
        return g

    @cache
    def choose(pool, paid_m, succ, depth):
        if pool & (pool - 1) == 0:
            return -1
        if depth == 0:
            return None
        for j in sorted(base | set(succ)):
            if j >= W or paid_m >> j & 1:
                continue
            g = split(pool, j)
            useful, ok = len(g) > 1, True
            for (_, _, lo, hi), sub in g.items():
                np_ = paid_m
                for r in range(lo, hi + 1): np_ |= 1 << r
                ns = tuple(sorted(set(succ) | {hi + 1}))
                useful |= ns != succ
                if choose(sub, np_, ns, depth - 1) is None:
                    ok = False; break
            if ok and useful:
                return j
        return None

    full = (1 << len(words)) - 1
    D = 0
    while choose(full, 0, (), D) is None:
        D += 1

    def trace(word):
        idx = words.index(word)
        pool, pm, succ, d, out = full, 0, (), D, []
        while pool & (pool - 1):
            j = choose(pool, pm, succ, d)
            out.append(j)
            o = obs[idx][j]
            pool = split(pool, j)[o]
            for r in range(o[2], o[3] + 1): pm |= 1 << r
            succ = tuple(sorted(set(succ) | {o[3] + 1}))
            d -= 1
        return out
    return D, base, words, trace


def smart_trace(word, base):
    W = len(word)
    o = lambda k: 0 if k < 0 else (1 if k >= W else word[k])
    eligible, disclosed, paid, f, out = set(base), set(), set(), 0, []
    while f < W:
        if f + 1 < W and f + 1 not in disclosed and f + 1 in eligible and f + 1 not in paid:
            j = f + 1
        elif f in eligible and f not in paid:
            j = f
        else:
            j = f - 1
        nb = j + (1 if o(j) else -1)
        rec = {j} | ({nb} if 0 <= nb < W and o(nb) != o(j) else set())
        paid |= rec; eligible.add(max(rec) + 1); disclosed |= {j, nb}; out.append(j)
        while f in disclosed: f += 1
    return out


if __name__ == "__main__":
  for parent, paid, actual in (("1110", {0, 1, 2, 3}, "11000000"),
                               ("11000000", TILES["price_word"]("11000000", "1110", {0, 1, 2, 3})[2], "1111110001111000")):
      W = 2 * len(parent)
      D, base, words, trace = policy(parent, paid, W)
      print(f"W={W}: optimum {D}; initially eligible {sorted(base)}")
      worst = max(words, key=lambda w: len(smart_trace(w, base)))
      for w in (tuple(map(int, actual)), worst):
          print(f"  word {''.join(map(str, w))}: Smart LTR {smart_trace(w, base)}  optimum {trace(w)}")
      worse = sum(len(smart_trace(w, base)) > D for w in words)
      print(f"  Smart LTR exceeds the optimum on {worse} of {len(words)} words")
