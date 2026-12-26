"""Frozen short-context Body A (waves/W1/short-context-blocks.md s5) evaluated out of sample.
Rule (FROZEN): L = 24 if 0.10 <= r/max_len < 0.14 else 16 (max_len 900,000); a block over Open's cap at L24 re-runs the
front at L16 (charged). Prices and net() are imported unchanged from the W1 price.py.
usage: python3 eval_bodyA.py LABEL REPLAY.jsonl SSET"""
import json
import sys

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/waves/W1/short-context-blocks")
from price import net, X1_N, FRONT_BLOCK_NS, R_X1_MEAN  # noqa: E402

ML = 900_000
lab, path = sys.argv[1], sys.argv[2]
rows = [json.loads(l) for l in open(path)]
scale = X1_N / sum(r["n"] for r in rows)
rule = lambda d: 16 if d < 0.1 else (24 if d < 0.14 else 16)
out = {}
for end in ("c", "unf", "fav"):
    tot = 0.0; refused = 0; picks = {}; head = []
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
        if r["cap_m"]:
            head.append(1 - x["m"] / r["cap_m"])
    out[end] = (tot * scale / 1e6, refused, picks, min(head) if head else None)
c, u, f = out["c"], out["unf"], out["fav"]
dense = sum(r["r"] * 10 >= ML for r in rows)
print(f"[{lab}] blocks {len(rows)} (dense r*10>=max_len: {dense}); Body A central {c[0]:+.2f} [unf {u[0]:+.2f}, fav {f[0]:+.2f}] "
      f"x1(-eq) ms; refused {c[1]}; picks {c[2]}; min L24 cap headroom {c[3] if c[3] is None else round(c[3], 4)}")
