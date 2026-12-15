from statistics import median
import re,sys
from collections import defaultdict
for file in sys.argv[1:]:
    sums=defaultdict(lambda:defaultdict(list))
    for row in open(file):
        if row.startswith('mode '):
            m=row[5]
            p=dict((k,int(x)/1e6) for k,x in re.findall(r'(\w+)_ns: (\d+)',row))
            p['total']=sum(p.values())
            for k,x in p.items():sums[m][k].append(x)
    print(file)
    for m in ['0','4','2','3']:
        d=sums[m];print(m, ' '.join('%s %.3f'%(k,median(x[1:]))for k,x in d.items()))
