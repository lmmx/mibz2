"""Ceiling of a per-block (regime-adaptive) LIMIT: per block the best of L16/18/20/24/32 that Open admits, chosen
by an oracle at zero decision cost (an upper bound on any per-block LIMIT rule)."""
import json
from price import net, X1_N
for path, label in [("out/replay-x1-train.jsonl", "x1 TRAIN"), ("out/replay-distinct-dev.jsonl", "distinct DEV")]:
    rows = [json.loads(l) for l in open(path)]
    scale = X1_N / sum(r["n"] for r in rows)
    for end in ("c", "fav", "unf"):
        tot = 0.0; pick = {}
        for r in rows:
            best, bl = 0.0, "L16"
            for v in ("L18", "L20", "L24", "L32"):
                x = r[v]
                if r["cap_m"] is not None and (x["m"] > r["cap_m"] or x["ns"] > 16384):
                    continue
                s = net(r["L16"], x, end)
                if s > best:
                    best, bl = s, v
            tot += best; pick[bl] = pick.get(bl, 0) + 1
        print(f"{label} oracle per-block LIMIT ({end}): {tot*scale/1e6:+.2f} x1 ms; picks {pick}")

# Ceiling if the dense m cap were 256,000 flat (DENSE_M, keeps bits <= 18 and the shipped DENSE_M scratch bound)
# instead of min(256,000, 0.27 n): an admission-policy change, reported as a ceiling only.
for path, label in [("out/replay-x1-train.jsonl", "x1 TRAIN"), ("out/replay-distinct-dev.jsonl", "distinct DEV")]:
    rows = [json.loads(l) for l in open(path)]
    scale = X1_N / sum(r["n"] for r in rows)
    for end in ("c", "unf", "fav"):
        tot = 0.0
        for r in rows:
            best = 0.0
            for v in ("L18", "L20", "L24", "L32"):
                x = r[v]
                if r["cap_m"] is not None and (x["m"] > 256_000 or x["ns"] > 16384):
                    continue
                best = max(best, net(r["L16"], x, end))
            tot += best
        print(f"{label} oracle per-block LIMIT, dense cap m <= 256,000 flat ({end}): {tot*scale/1e6:+.2f} x1 ms")
