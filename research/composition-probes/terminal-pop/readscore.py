"""Paired rows for verified, fully consumed, borrowed output."""
import math
import statistics as st
import sys

for name in sys.argv[1:]:
    rows=[row.split() for row in open(name)]
    assert len(rows)%4==0
    n=len(rows)//4
    critical={12:2.201,24:2.069}[n]
    assert len({tuple(r[2:4]) for r in rows})==1
    rounds=[]
    arms=["stock","fast","a6","both"]
    for i in range(n):
        d={a:[int(ns)/1e6,10*(int(u)+int(s)),int(mi)] for a,ns,_,_,mi,ma,u,s in rows[4*i:4*i+4]}
        assert set(d)==set(arms)
        rounds.append(d)
    print(name,n,"pairs, bytes and loan fold",rows[0][2:4])
    for a in arms:
        print(a,"median ms / CPU ms / minor",*(st.median(d[a][j] for d in rounds) for j in range(3)))
        for b in ["stock","fast"]:
            if a==b: continue
            ratios=[math.log(d[a][0]/d[b][0]) for d in rounds]
            m=st.mean(ratios)
            h=critical*st.stdev(ratios)/math.sqrt(n)
            print("  vs %s %.4f [%.4f,%.4f], wins %d/%d"%(b,math.exp(m),math.exp(m-h),math.exp(m+h),sum(x<0 for x in ratios),n))
