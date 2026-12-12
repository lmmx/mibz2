import sys,csv,statistics as st
from collections import defaultdict
for h in [1,0]:
    d=defaultdict(lambda:defaultdict(lambda:[0]*4));checks={}
    for v in csv.DictReader(open(sys.argv[1])):
        r,b,k,flag,n,s,u,f=map(int,v.values())
        assert checks.setdefault(b,f)==f
        if r and flag>=h:
            p=d[r][k]
            p[0]+=n
            for i,q in enumerate((s,u,s+u)):p[i+1]+=q/1e6
    assert len(checks)==233 and len(d)==12
    print('admit',h,'arm m setup use total')
    for k in range(6):print(k,int(st.median(v[k][0]for v in d.values())),*(f'{st.median(v[k][i] for v in d.values()):.3f}'for i in range(1,4)))
    for k,a in ((1,0),(2,1),(3,1),(4,0),(5,0),(3,2),(4,3)):
        print(k,a,*(f'{st.median(v[k][i]/v[a][i] for v in d.values()):.4f}' for i in (1,2,3)))
