#!/usr/bin/env python3
"""Separate follow-up after the registered miss."""
from pathlib import Path
from statistics import median
import sys

d=Path(sys.argv[1])
base={}
for line in (d/"counts.tsv").read_text().splitlines():
    i,j,n,_,_,b,_,_,diff,one,fixed,best,shift,seam=map(int,line.split())
    if b==64:
        base[i,j]=(n,diff,one,fixed,shift,seam)
rows=[list(map(int,line.split())) for line in (d/"carried.tsv").read_text().splitlines()]
assert len(rows)==341 and {(r[0],r[1]) for r in rows}==set(base)
for i,j,n,L,v,k,peak,a,h,r,p,w in rows:
    size,diff,one,fixed,shift,seam=base[i,j]
    assert n==size and L==(size+63)//64 and L+k==v and 0<=peak<=k
    assert a==shift-fixed and 0<=r<=p<=w<=h<=a
    assert 0<=one-fixed-h<=seam
print("field total min median max")
for pos,key in enumerate("lines visits cuts held unaligned hits four page wide".split(),3):
    v=[r[pos] for r in rows]
    print(key,sum(v),min(v),median(v),max(v))
print("among aligned matches inside an unaligned translation")
for pos,key in enumerate(("within_256","within_4096","within_65536"),9):
    print(key,format(sum(r[pos] for r in rows)/sum(r[8] for r in rows),".6f"))
print("naive span visits/lines",format(sum(r[4] for r in rows)/sum(r[3] for r in rows),".6f"))
print("worst visits/lines",format(max(r[4]/r[3] for r in rows),".6f"))
print("maximum held line payload bytes",64*max(r[6] for r in rows))
