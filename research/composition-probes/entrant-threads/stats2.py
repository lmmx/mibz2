"""Readout for a timed file: per-arm medians and paired ratios against a base arm, order statistics of 12."""
import sys
from collections import defaultdict
t = defaultdict(dict)
for l in open(sys.argv[1]):
    if l.startswith(("#", "round", "supplied")):
        continue
    f = l.split("\t")
    t[int(f[0])][f[2]] = int(f[3])
assert len(t) == 12
base = sys.argv[2]
arms = list(t[0])
for a in sorted(arms):
    v = sorted(t[r][a] for r in t)
    print(a, f"median {(v[5]+v[6])/2/1e6:.1f} ms range {v[0]/1e6:.1f}-{v[-1]/1e6:.1f}")
for a in sorted(arms):
    for b in sys.argv[2:]:
        if a == b:
            continue
        s = sorted(t[r][a] / t[r][b] for r in t)
        print(f"{a}/{b}: median {(s[5]+s[6])/2:.4f} 3rd {s[2]:.4f} 10th {s[9]:.4f} min {s[0]:.4f} max {s[-1]:.4f}")
