import sys,csv,statistics as st
from collections import defaultdict
d=defaultdict(lambda:defaultdict(lambda:[0]*6));checks={}
for v in csv.DictReader(open(sys.argv[1])):
    r,b,k,n,s,t,u,f=map(int,v.values())
    assert checks.setdefault(b,f)==f
    if r:
        p=d[r][k]
        p[0]+=n
        for i,q in enumerate((s,t,u,s+t,s+t+u)):p[i+1]+=q/1e6
assert len(checks)==233 and len(d)==8
print('arm transfers first second use setup total')
for k in range(8):print(k,int(st.median(v[k][0]for v in d.values())),*(f'{st.median(v[k][i] for v in d.values()):.3f}'for i in range(1,6)))
for k,a in ((1,0),(2,0),(3,2),(4,2),(5,2),(6,2),(7,2)):
    print(k,a,*(f'{st.median(v[k][i]/v[a][i] for v in d.values()):.4f}' for i in (4,3,5)))
