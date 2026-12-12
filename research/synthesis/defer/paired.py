import csv,sys,statistics as st
from collections import defaultdict
a=defaultdict(lambda:defaultdict(lambda:[0,0]))
p=defaultdict(list)
for row in csv.DictReader(open(sys.argv[1])):
    r,i,j,k,t,u=map(int,row.values())
    if r:
        p[i,k].append(j)
        a[r][k][0]+=t/1e6;a[r][k][1]+=u/1e6
assert len(a)==10 and len(p)==431*5
assert all(sorted(z)==[j//2 for j in range(10)] for z in p.values())
for label,f in [('construction + check',lambda z:z[0]),('writer',lambda z:z[1]),('both',sum)]:
    print(label,', '.join('arm%d %.3f'%(k,st.median(f(g[k]) for g in a.values())) for k in sorted(a[1])))
    for k,j in [(1,0),(2,0),(3,0),(4,0),(2,1),(3,1)]:
        z=[f(g[k])/f(g[j]) for g in a.values()]
        print(k,'/',j,'%.4f range %.4f..%.4f %d ahead'%(st.median(z),min(z),max(z),sum(x<1 for x in z)))
