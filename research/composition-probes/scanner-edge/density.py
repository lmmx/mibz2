"""Post-return deduction, never used to classify the comparison. Run readback.py first."""

from fractions import Fraction as Q
import json
from pathlib import Path
from statistics import median
import sys

root = Path(sys.argv[1])
rows = [json.loads(s, parse_float=Q) for s in (root/"runs.jsonl").read_text().splitlines()]
assert (root/"commit.txt").read_text().strip() == "97c58e60f937e3482dc850f24a7a1c2a7d9f3674"
assert len(rows) == 240
eps = Q(1,20000)  # All four inputs printed to .0001 s.
for t in (8,10):
    pairs = {}
    for r in rows:
        if r["threads"]==t and r["arm"]!="lbzip2":
            p = pairs.setdefault(r["round"],{})
            role = "Inner" if r["arm"]=="mibz2" else "End"
            assert role not in p
            p[role]=r
    assert len(pairs)==10
    margins=[]
    charges=[]
    print("T round worst_margin_after_one  Inner_only_charge_ms")
    for k,p in sorted(pairs.items()):
        a,b = p["Inner"],p["End"]
        # Increase the inner denominator and decrease the endpoint denominator.
        wi,we = a["wall"]+eps,b["wall"]-eps
        ci,ce = a["cpu"]-eps,b["cpu"]+eps
        assert we>0 and wi>0
        lower = ci/wi - ce/we - 1
        need = max(Q(0),ci-wi*(ce/we+1))*1000
        assert need == max(Q(0),wi*lower*1000)
        margins.append(lower)
        charges.append(need)
        print(t,k,format(float(lower),".6f"),format(float(need),".6f"))
    for name,col in (("margin",margins),("sensitivity_ms",charges)):
        print(t,name,"min median max",*(format(float(x),".6f") for x in (min(col),median(col),max(col))))
