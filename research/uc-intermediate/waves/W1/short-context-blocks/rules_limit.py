"""Pre-front LIMIT rules on d = r / max_len (max_len = 900,000 at level 9), where r = maximal runs = literals (+-1):
the front already computes literals = popcount(lit) from the symbol bitmaps before it runs, and uses literals*10 >=
max_len for its own DENSE_STRIPS choice (map/open-route.md, ranks.rs `too_many_strips`). records and n are only known
AFTER the front (its return value and m + strip_rows), so they cannot pick the LIMIT. A block whose m exceeds Open's cap under the rule's
LIMIT re-runs the front at LIMIT 16 (charged one front pass, scaled by r) and keeps the shipped construction."""
import json, itertools
from price import net, X1_N, FRONT_BLOCK_NS, R_X1_MEAN
ML = 900_000

def evaluate(rows, rule, end):
    tot = 0.0; refused = 0; picks = {}
    for r in rows:
        L = rule(r["r"] / ML)
        picks[L] = picks.get(L, 0) + 1
        if L == 16:
            continue
        x = r[f"L{L}"]
        if r["cap_m"] is not None and (x["m"] > r["cap_m"] or x["ns"] > 16384):
            tot -= FRONT_BLOCK_NS * r["r"] / R_X1_MEAN; refused += 1
        else:
            tot += net(r["L16"], x, end)
    return tot, refused, picks

sets = {k: [json.loads(l) for l in open(p)] for k, p in [("x1", "out/replay-x1-train.jsonl"), ("distinct", "out/replay-distinct-dev.jsonl")]}
scale = {k: X1_N / sum(r["n"] for r in v) for k, v in sets.items()}
print("blocks with r*10 >= max_len:", {k: sum(r["r"] * 10 >= ML for r in v) for k, v in sets.items()}, "of", {k: len(v) for k, v in sets.items()})
cands = []
for sparse_L, dense_hi, dense_lo, tau in itertools.product((16, 18, 20), (16, 18, 20, 24, 32), (16, 18, 20, 24), (0.13, 0.135, 0.14, 0.145, 0.15, 0.155, 1.0)):
    rule = lambda d, a=sparse_L, h=dense_hi, l=dense_lo, t=tau: a if d < 0.1 else (h if d < t else l)
    res = {k: evaluate(v, rule, "c") for k, v in sets.items()}
    cands.append(((res["x1"][0] * scale["x1"] + res["distinct"][0] * scale["distinct"]) / 1e6, sparse_L, dense_hi, dense_lo, tau, res))
cands.sort(key=lambda c: -c[0])
for c in cands[:8]:
    tot, a, h, l, t, res = c
    print(f"sparse L{a}, dense L{h} if r/max_len < {t} else L{l}: x1 {res['x1'][0]*scale['x1']/1e6:+.2f} (refused {res['x1'][1]}), "
          f"distinct x1-eq {res['distinct'][0]*scale['distinct']/1e6:+.2f} (refused {res['distinct'][1]})")
best = cands[0]
_, a, h, l, t, _ = best
rule = lambda d: a if d < 0.1 else (h if d < t else l)
for k, v in sets.items():
    for end in ("unf", "c", "fav"):
        tot, refused, picks = evaluate(v, rule, end)
        print(f"best rule on {k} ({end}): {tot*scale[k]/1e6:+.2f} ms (refused {refused}, picks {picks})")

# The forecast rule (FROZEN in short-context-blocks.md s5): threshold backed off from the in-sample optimum 0.145
# to 0.14 for cap headroom; sparse blocks L20 (and the L18 / L16 alternatives for the sparse side).
print("--- forecast rules (d = r / max_len) ---")
for a in (16, 18, 20):
    rule = lambda d, a=a: a if d < 0.1 else (24 if d < 0.14 else 16)
    for k, v in sets.items():
        res = {end: evaluate(v, rule, end) for end in ("unf", "c", "fav")}
        print(f"sparse L{a}, dense L24 if d < 0.14 else L16 on {k}: central {res['c'][0]*scale[k]/1e6:+.2f} "
              f"[unf {res['unf'][0]*scale[k]/1e6:+.2f}, fav {res['fav'][0]*scale[k]/1e6:+.2f}] refused {res['c'][1]} picks {res['c'][2]}")
