from programmed import report,read
import csv,sys
from statistics import median
names=['D','16l','16a','32l','32a','64l','64a','128l','128a','32r-l','32r-a']
cells=read(sys.argv[1],len(names))
report(cells,names,[(j+1,j) for j in (1,3,5,7,9)]+[(9,3),(10,4),(5,3),(6,4)])
cost={}
with open(sys.argv[2]) as f:
    print(f.readline().strip())
    for row in csv.DictReader(f,delimiter='\t'):
        v={k:int(q) for k,q in row.items()}
        i=v['mode']
        cost[i]=v
        assert v['B']==v['pool']+4*v['ops']+8*v['pages']
        if i%2==0:assert all(v[k]==cost[i-1][k] for k in v if k not in ('mode','ns'))
        print(names[i],v['B'],round(v['B']/209706557,4),round(v['write']/209706557,4),round(v['ns']/1e6,2))
print('interaction 32a/32l retained vs ordinary')
for w in (0,3):
    print(w,round(median(cells[w,10][r][0]*cells[w,3][r][0]/(cells[w,9][r][0]*cells[w,4][r][0]) for r in range(1,8)),5))
for i in range(1,len(names)):
    a,b=[median(cells[w,i][r][0]/cells[w,0][r][0] for r in range(1,8)) for w in (0,3)]
    k=i if i<9 else i-6
    if min(a,b)<=.90 and max(a,b)<=1.02 and cost[k]['B']<=.4*209706557: print('advance',i)
