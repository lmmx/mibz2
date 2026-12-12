import csv,sys,statistics as st
from collections import defaultdict
a=defaultdict(lambda:defaultdict(lambda:[0,0]))
p=defaultdict(list)
for row in csv.DictReader(open(sys.argv[1])):
    r,i,j,k,t,u=map(int,row.values())
    assert (k==4 and u>=t) or (k!=4 and u==t)
    if r:
        p[i,k].append(j)
        a[r][k][0]+=t/1e6;a[r][k][1]+=u/1e6
assert len(a)==10 and len(p)==431*5
assert all(sorted(z)==[j//2 for j in range(10)] for z in p.values())
print('early, total ms')
for k in range(5):
    print(k,*(round(st.median(g[k][j] for g in a.values()),3) for j in range(2)))
print('paired on total')
for k,j in [(1,0),(2,0),(3,0),(4,0),(2,1),(3,1),(2,3),(1,4),(2,4),(3,4)]:
    z=[g[k][1]/g[j][1] for g in a.values()]
    print(k,'/',j,'%.4f range %.4f..%.4f %d ahead'%(st.median(z),min(z),max(z),sum(x<1 for x in z)))
