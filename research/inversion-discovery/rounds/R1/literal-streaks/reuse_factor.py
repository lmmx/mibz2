"""Reuse factor for the chase saving of a dead (skipped) visit: weight the link-line reuse-distance shares of
dead visits vs all visits with i9 MLP gather prices (map/prices.md s4: rand_hop_mlp_open_l1/l2/l3 =
0.67/1.33/4.45 ns 10T): distance <= 256 visits -> L1, 257..4096 -> L2, > 4096 or first touch -> L3.
Analysis model (latency proxy), not a price: it only scales the stale chase price 1.433 ns/visit.
usage: reuse_factor.py FILE..."""
import sys
for fn in sys.argv[1:]:
    rows = [l.split() for l in open(fn) if l.strip() and l.split()[0][0].isdigit() or l.startswith(" ") and l.split()[0] in (">16384", "first-touch")]
    d = {}
    for l in open(fn):
        s = l.split()
        if len(s) == 3 and s[0] not in ("visit-distance",):
            d[s[0]] = (float(s[1]), float(s[2]))
    w = {"1-16": 0.67, "17-64": 0.67, "65-256": 0.67, "257-1024": 1.33, "1025-4096": 1.33,
         "4097-16384": 4.45, ">16384": 4.45, "first-touch": 4.45}
    dead = sum(d[k][0] * w[k] for k in w); allv = sum(d[k][1] * w[k] for k in w)
    print(f"{fn}: dead {dead:.4f} ns  all {allv:.4f} ns  factor {dead / allv:.4f}")
