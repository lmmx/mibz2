#!/usr/bin/env python3
"""Score full changed tiles, first within each block, then across blocks."""
import csv
from fractions import Fraction
from pathlib import Path
from statistics import median
import sys
from collections import Counter

d = Path(sys.argv[1])
witnesses={}
for line in (d/"original.tsv").read_text().splitlines():
    v=list(map(int,line.split()))
    assert v[0]==256 and v[7:9]==[0,0] and len(v)==53
    widths=[1,4,8,16,32,64,256,4096,4194304]
    witnesses[v[1],v[2]]=(v[9],dict(zip(widths,v[11:20])))
assert len(witnesses)==341
with open(d/"counts.tsv") as f:
    rows=[list(map(int,r)) for r in csv.reader(f,delimiter="\t")]
assert len(rows)==341*5
print("witnesses",len(witnesses),"blocks",len({i for i,j in witnesses}))
print("spans per witness min median max",*(f([r[4] for r in rows if r[5]==64]) for f in (min,median,max)))
for w in (8,16,32,64,4096):
    sums={}
    seen=set()
    for r in rows:
        i,j,n,changed,spans,width,full,tail,diff,one,fixed,best,shift,seam=r
        if w!=width:
            continue
        assert divmod(n,w)==(full,tail)
        assert (i,j) not in seen
        seen.add((i,j))
        m,ref=witnesses[i,j]
        assert changed==m
        assert diff<=ref[w]<=diff+int(tail>0)
        assert 0<=fixed<=one<=diff<=full
        assert fixed<=best<=shift<=diff and shift+seam==diff
        # 0 is not a changed tile count in this family, even at the page scale.
        assert spans>=1 and diff>0
        s=sums.setdefault(i,Counter())
        s.update(dict(full=full,tail=tail,changed=diff,one=one,fixed=fixed,best=best,shift=shift,seam=seam))
    assert seen==set(witnesses)
    totals=sum(sums.values(),Counter())
    print(w,"totals",*(f"{k}={v}" for k,v in totals.items()))
    middle={}
    for key in ("one","fixed","best","shift"):
        v=[Fraction(s[key],s["changed"]) for s in sums.values()]
        middle[key]=median(v)
        print(w,key,"min median max",*(f"{float(f(v)):.6f}" for f in (min,median,max)))
    if w==64:
        print("primary",middle["one"]<Fraction(1,4) and middle["shift"]>Fraction(19,20))
        print("both cuts in same block",sum(4*s["one"]<s["changed"] and 20*s["shift"]>19*s["changed"] for s in sums.values()))
