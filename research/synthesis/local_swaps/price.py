import sys,csv,statistics as st
from collections import defaultdict
d=defaultdict(lambda:defaultdict(lambda:[0]*6));checks={}
for v in csv.DictReader(open(sys.argv[1])):
    r,b,k,s,t,u,z,f=map(int,v.values())
    assert checks.setdefault(b,f)==f
    if r:
        p=d[r][k]
        for i,q in enumerate((s,t,u,z,s+t,s+t+u)):p[i]+=q/1e6
assert len(checks)==233 and len(d)==8
print('arm setup binding use given_mask setup+binding total')
for k in range(4):print(k,*(f'{st.median(v[k][i] for v in d.values()):.3f}'for i in range(6)))
for k,a in ((1,0),(2,0),(2,1),(3,0),(3,1),(3,2)):
    print(k,a,*(f'{st.median(v[k][i]/v[a][i] for v in d.values()):.4f}' for i in (4,2,5)))
