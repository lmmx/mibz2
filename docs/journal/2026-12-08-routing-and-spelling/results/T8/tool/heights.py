import json, sys, statistics as st
from math import comb

rows = [json.loads(l) for l in open(sys.argv[1])]
# Fisher exact (two-sided) for byte-10 counts vs obstruction
a = sum(1 for r in rows if "10" in r["symbols"] and r["rel_l1"])
b = sum(1 for r in rows if "10" in r["symbols"] and not r["rel_l1"])
c = sum(1 for r in rows if "10" not in r["symbols"] and r["rel_l1"])
d = sum(1 for r in rows if "10" not in r["symbols"] and not r["rel_l1"])
n = a + b + c + d
r1 = a + b
c1 = a + c


def p(x):
    return comb(c1, x) * comb(n - c1, r1 - x) / comb(n, r1)


p0 = p(a)
pv = sum(p(x) for x in range(max(0, r1 + c1 - n), min(r1, c1) + 1) if p(x) <= p0 * (1 + 1e-9))
print(f"byte-10 counts: obstructed {a}/{a + b}; without: {c}/{c + d}; Fisher two-sided p={pv:.3f}")
# heights: at each halving checkpoint k, mean |P^T w - mu P^T 1| per row and max relative deviation, by class
for lab, grp in (
    ("obstructed", [r for r in rows if r["rel_l1"]]),
    ("in span", [r for r in rows if not r["rel_l1"]]),
):
    print(lab, len(grp))
    for k in (0, 3, 6, 9, 12):
        pts = [r["induction"][k] for r in grp if len(r["induction"]) > k + 1]
        if not pts:
            continue
        print(
            f"  checkpoint d<=r/2^{k}: n={len(pts)} mean|dev|/row median {st.median(p['mean_abs_dev_rows'] for p in pts):.5f}  max|dev| median {st.median(p['max_abs_dev'] for p in pts):.2f}  towers with P^T w=0 median frac {st.median(p['towers_w0'] / p['d'] for p in pts):.4f}"
        )
    print(
        "  steps/run median", round(st.median(r["induction"][-1]["steps"] / r["r"] for r in grp), 4)
    )
