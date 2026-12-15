import sys,csv
from collections import Counter,defaultdict
d=defaultdict(Counter)
for r in csv.DictReader(open(sys.argv[1]),delimiter='\t'):
 a,b,n=(int(r[x])for x in ('source','target','step'))
 d[a,b,n].update({k:int(v)for k,v in r.items()})
print('source target step m parts lit full common inrange veto used')
for k,c in d.items(): print(*k,*(c[x]for x in 'm parts lit full common inrange veto used'.split()))
