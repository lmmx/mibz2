import csv,statistics as st,sys
from collections import defaultdict
values=defaultdict(lambda:[0]*3);stats=defaultdict(lambda:[0]*3)
for x in csv.DictReader(open(sys.argv[1])):
 k=int(x['k']);r=int(x['r']);arm=int(x['arm'])
 if r:
    a=values[k,arm,r]
    for j,name in enumerate(['make','compose','sum']):a[j]+=int(x[name])
 elif not arm:
    a=stats[k];a[0]+=int(x['groups']);a[1]+=int(x['stores']);a[2]+=1
for k in sorted(stats):
 a=stats[k];assert a[2]==431
 print(k,'groups',a[0],'eight',a[1],'positions',a[1]*8)
 print('arm make compose total total/baseline wins')
 for m in range(4):
    s=[j for i,a,j in values if i==k and a==m]
    assert sorted(s)==list(range(1,13))
    b=[values[k,m,j]for j in s]
    ratio=[values[k,m,j][2]/values[k,0,j][2]for j in s]
    print(m,*['%.3f'%(st.median(col)/1e6)for col in zip(*b)],'%.4f'%st.median(ratio),sum(x<1 for x in ratio))
