import csv,sys
from collections import defaultdict
for name in sys.argv[1:] or ['measure.csv']:
    rows=defaultdict(list)
    for v in csv.DictReader(open(name)):
        if not v.get('top')or int(v['n'])<65536:continue
        row={k:int(w)for k,w in v.items()};rows[row['penalty'],row['cost']].append(row)
    fields='parts v e contacts retained enter extra steps parents fullout fullin plain holey holes successpieces short64 words mask used'.split()
    print('penalty cost blocks',*fields,'top')
    for k,v in sorted(rows.items()):print(*k,len(v),*[sum(a[f]for a in v)for f in fields],max(a['top']for a in v))
