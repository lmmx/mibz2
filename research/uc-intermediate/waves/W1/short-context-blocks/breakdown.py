"""Component breakdown (central prices, x1 ms) of a variant or of the dense-block LIMIT rule, per regime.
constructor = front + arena + eliminate + seal + wiring-per-band + tape; consumer = per-visit (chase, spell, wire row,
queue/tape share) + LONG extra; traffic = working-set term."""
import json, sys
from price import P, cost_terms, X1_N
ML = 900_000
RULE = lambda d: 16 if d < 0.1 else (24 if d < 0.14 else 16)   # Body A, the FROZEN forecast rule (r / max_len)
RULE_ALT = lambda d: 20 if d < 0.1 else (24 if d < 0.14 else 16)   # Body A' (sparse blocks at LIMIT 20)
GROUPS = dict(constructor=["front_wide", "arena", "step", "seal", "seal_long", "wire", "tape"], consumer=["v", "v_add", "long"], traffic=["ws"])

def comp(rows, pick):
    acc = {k: 0.0 for k in P}
    for r in rows:
        v = pick(r)
        if v is None:
            continue
        cb, cv = cost_terms(r["L16"]), cost_terms(r[v]); cv["v_add"] = max(0, r[v]["m"] - r["L16"]["m"])
        for k in P:
            acc[k] += (cb[k] - cv[k]) * P[k][0]
    return acc

for path, label in [("out/replay-x1-train.jsonl", "x1 TRAIN"), ("out/replay-distinct-dev.jsonl", "distinct DEV")]:
    rows = [json.loads(l) for l in open(path)]
    sc = X1_N / sum(r["n"] for r in rows) / 1e6
    for name, pick in [("Body A", lambda r: None if RULE(r["r"] / ML) == 16 else f"L{RULE(r['r'] / ML)}"),
                       ("Body A'", lambda r: None if RULE_ALT(r["r"] / ML) == 16 else f"L{RULE_ALT(r['r'] / ML)}"),
                       ("PF1", lambda r: "PF1"), ("T1w8", lambda r: "T1w8"), ("L20 all", lambda r: "L20")]:
        a = comp(rows, pick)
        g = {k: round(sum(a[x] for x in xs) * sc, 2) for k, xs in GROUPS.items()}
        dl = {}
        for r in rows:
            v = pick(r)
            if v is None:
                continue
            for k in ["m", "ns", "N0", "steps", "bands", "long_bands", "long_visits", "tape"]:
                dl[k] = dl.get(k, 0) + r[v][k] - r["L16"][k]
            dl["wide_thin_runs"] = dl.get("wide_thin_runs", 0) + r[v].get("wide_thin_runs", 0)
        print(f"{label:12s} {name:16s} saving by group (x1 ms, + = shipped cost removed): {g}  total {round(sum(g.values()), 2)}"
              f"  | items " + ", ".join(f"{k} {a[k]*sc:+.2f}" for k in P) + f"\n{'':30s}split deltas vs L16 (exact counts): {dl}")
