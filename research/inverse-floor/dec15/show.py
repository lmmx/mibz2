from collections import Counter
import csv,sys
from collections import defaultdict
d=defaultdict(Counter)
for row in csv.DictReader(open(sys.argv[1]),delimiter='\t'):
 k=tuple(row[x] for x in sys.argv[2:])
 d[k].update({x:int(v) for x,v in row.items() if x not in sys.argv[2:]})
print('metric',*(str(k)for k in d))
for x in next(iter(d.values())):print(x,*[a[x] for a in d.values()])
