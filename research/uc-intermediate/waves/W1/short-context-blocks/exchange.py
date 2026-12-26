"""Marginal exchange rate of a strip (new invariant): for each LIMIT step a->b, per strip removed (runs of width
a+1..b turned thin), the elimination steps, bands, long bands, N0 nodes, tape bytes and LONG visits that leave with
it, the rows that become visits, and the central-price value of the strip; break-even width
w* = construction removed per strip / 2.17 ns. Summed over all blocks (no cap refusal here)."""
import json
from price import P
for path, label in [("out/replay-x1-train.jsonl", "x1 TRAIN"), ("out/replay-distinct-dev.jsonl", "distinct DEV")]:
    rows = [json.loads(l) for l in open(path)]
    print(label)
    for a, b in [(16, 18), (18, 20), (20, 24), (24, 32)]:
        d = {k: sum(r[f"L{b}"][k] - r[f"L{a}"][k] for r in rows) for k in ["ns", "steps", "bands", "long_bands", "N0", "tape", "m", "long_visits"]}
        s = -d["ns"]
        per = {k: d[k] / s for k in d}
        cons = 11.54 + (-per["steps"]) * 8.0 + (-per["bands"]) * (13.0 + 6.0) + (-per["long_bands"]) * 18.5 + (-per["tape"]) * 0.017
        cons_ws = cons + (-per["N0"]) * 16 * 0.0178
        visit = per["m"] * 2.17 + per["long_visits"] * 9.0
        print(f"  L{a}->L{b}: strips -{s}; per strip: steps {-per['steps']:.2f}, bands {-per['bands']:.2f}, long bands {-per['long_bands']:.2f}, "
              f"N0 {-per['N0']:.2f}, rows->visits {per['m']:.2f}, LONG visits {per['long_visits']:+.2f}; construction removed {cons:.1f} ns, "
              f"visit cost added {visit:.1f} ns, net {cons - visit:+.1f} ns/strip; break-even width w* = {cons/2.17:.1f}")
