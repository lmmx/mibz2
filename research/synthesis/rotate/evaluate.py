from statistics import median
import sys,csv
r=[{k:int(v) for k,v in row.items()} for row in csv.DictReader(open(sys.argv[1]))]
from collections import defaultdict
d=defaultdict(list)
for row in r:d[row['method'],row['window']].append(row)
assert len(d)==18
n=len(d[0,0])
assert n==431
def key(D,k):return [x[k]for x in D]
def sumk(D,k):return sum(key(D,k))
def large(D):return [x for x in D if x['visits']>=100000]
p=d[1,0]
print('m w selected total_finish /sq eager eager_max hot lazy at512 sparse512 max_unseen gap')
for (k,w),D in sorted(d.items()):
    assert key(D,'block')==list(range(n)) and sumk(D,'visits')==71778529
    l=large(D)
    assert len(l)==233
    md=lambda a: int(median(key(l,a)))
    print(k,w,sumk(D,'switches'),sumk(D,'finish'),'%.6f'%(sumk(D,'finish')/sumk(p,'finish')),md('eager'),max(key(l,'eager')),md('hot'),md('lazy'),md('e512'),md('p512'),max(key(l,'unseen')),md('gap'))
    if k in (4,5,6,7):
        print('  over lazy+2',sum(x['eager']>y['lazy']+2 for x,y in zip(D,p)), 'max excess',max(x['eager']-y['lazy'] for x,y in zip(D,p)), 'saved leads',sumk(p,'eager')-sumk(D,'eager'))
        if k<=5:assert all(x['eager']<=y['lazy']+2 for x,y in zip(D,p))
