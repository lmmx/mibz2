import sys,csv,statistics as st
from collections import defaultdict
d=defaultdict(lambda:defaultdict(lambda:[0]*4))
for v in csv.DictReader(open(sys.argv[1])):
    r,b,k,n,s,u=map(int,v.values())
    if r:
        p=d[r][k]
        p[0]+=n
        for i,q in enumerate((s,u,s+u)):p[i+1]+=q/1e6
assert len(d)==12
print('arm m setup use total')
for k in range(6):
    assert all(v[k][0]==26567581 for v in d.values())
    print(k,int(st.median(v[k][0]for v in d.values())),*(f'{st.median(v[k][i] for v in d.values()):.3f}'for i in range(1,4)))
for k,a in ((1,0),(2,0),(3,1),(4,1),(5,1),(5,3),(5,4)):
    print(k,a,*(f'{st.median(v[k][i]/v[a][i] for v in d.values()):.4f}' for i in (1,2,3)))
