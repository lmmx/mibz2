#!/usr/bin/env python3
import csv
from pathlib import Path
from statistics import median
import sys

root = Path(sys.argv[1])

def rows(name):
    with (root / name).open() as f:
        return list(csv.DictReader(f))

def audit(bits):
    data = rows(str(bits) + ".csv")
    assert [(int(r["i"]), r["k"]) for r in data] == [(i,k) for i in range(431) for k in "JIRM"]
    for row in data:
        r = {k: int(v) for k, v in row.items() if k != "k"}
        miss = r["lookup"] - r["hits"]
        assert 0 <= r["excluded"] <= miss
        assert r["empty"] + r["other"] == miss
        assert 0 <= r["old"] <= r["empty"]
        assert r["delayed"] == r["released"]
        assert r["delayed"] + r["immediate"] == r["issued"]
        if bits == 1:
            assert r["excluded"] + r["old"] == r["empty"]
    return data

first = audit(1)
second = audit(16)
for a,b in zip(first,second):
    assert all(a[k] == b[k] for k in a if k != "excluded")
    assert int(a["excluded"]) <= int(b["excluded"])

print("order queries hits misses ever part extra perfect_empty retired_empty live_other retired_point")
for key in "JIRM":
    def total(k, data=first):
        return sum(int(row[k]) for row in data if row["k"] == key)

    n,h = total("lookup"),total("hits")
    m = n-h
    e,b = total("excluded"),total("excluded",second)
    print(key, n,h,m,e,b,b-e,total("empty"),total("old"),total("other"),total("point"))
    if key == "J":
        print(f"J Ever excludes {e/m:.4%} of misses, above half {2*e > m}")
        print(f"J Part adds {(b-e)/m:.4%} of misses, above one tenth {10*(b-e) > m}")
        print(f"J {n-e} and {n-b} probes left of which {h} hits")
        print(f"J {total('immediate')} immediate and {total('delayed')} delayed publications")

price = rows("cost.csv")
sequence = ("PEB","BEP","EPB","BPE","EBP","PBE")
order = sequence[:1] + sequence + sequence[::-1]
assert [(int(r["triplet"]),int(r["slot"]),r["arm"]) for r in price] == [
    (t,i,k) for t,seq in enumerate(order) for i,k in enumerate(seq,1)]
for col in ("wall_ns","cpu_ns"):
    values = {k:[int(r[col]) for r in price[3:] if r["arm"]==k] for k in "PEB"}
    for k,v in values.items():
        assert len(v)==12 and min(v)>0
        print(f"{col} {k} median {median(v)/1e6:.3f} ms")
    for a,b in ("EP","PE","BE","EB"):
        q = [x/y for x,y in zip(values[a],values[b])]
        wins = sum(x<1 for x in q)
        print(f"{col} {a}/{b} median {median(q):.5f}, faster {wins}/12",end="")
        if col=="wall_ns":
            print(f", material {median(q)<.95 and wins>=10}",end="")
        print()
