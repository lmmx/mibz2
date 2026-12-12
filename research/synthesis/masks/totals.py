from collections import defaultdict
from csv import DictReader
def table(file):
    return [{k:int(x) for k,x in row.items()} for row in DictReader(open(file))]
a=table('run.csv')
n={(x['block'],x['price']) for x in a if x['pass']==1 and x['slots']>65536}
d=defaultdict(list)
for x in a:
    k=x['price']
    if (x['block'],k) not in n:continue
    d[k,x['pass']].append(x)
cols='v e slots active remain edges cc ct tt live interior left right outer vertex64 arc64 mixed64 labels'.split()
print('price pass blocks',*cols,'ht')
for k,z in sorted(d.items()):
    print(*k,len(z),*[sum(x[c] for x in z) for c in cols],max(x['height']for x in z))
