"""Check the direct 16-step implementation against independent structural oracles."""
from weights import rows
from collections import Counter
import sys

def check(name):
    oracle={r["id"]:r for r in rows("l-"+name) if r["cap"]==16 and r["rule"]==0}
    other={r["id"]:r for r in rows("b-"+name) if r["t"]==16}
    acc=Counter()
    peak=0
    for r in rows("l16-"+name):
        v=oracle.pop(r["id"]);b=other.pop(r["id"])
        assert all(r[k]==v[k] for k in ("n","r","entries","queries","forward","seeds"))
        assert r["entries"]==b["labelled"] and r["seeds"]==b["seeds"]
        assert r["tape"]==r["entries"]+15*r["seeds"]
        acc.update(r)
        peak=max(peak,r["build_bytes"])
    assert not oracle and not other
    n=acc["n"]
    vals=[acc[k+"_ns"] for k in ("base","build","query","emit","settle")]
    print(name,"n tape/n peak_B base build query emit settle total")
    print(n,f"{acc['tape']/n:.6f}",peak,*(f"{v/n:.5f}" for v in [*vals,sum(vals)]))
if __name__=="__main__":
    for name in sys.argv[1:]:check(name)
