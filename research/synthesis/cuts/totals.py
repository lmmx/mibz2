import csv
from collections import Counter,defaultdict
byd=defaultdict(Counter)
for r in csv.DictReader(open('levels.csv')):
    t=byd[int(r['d'])]
    t['blocks']+=1
    for k,v in r.items():
        if k.startswith('max') or k=='depth':
            t[k]=max(t[k],int(v))
        else:
            t[k]+=int(v)
cols='blocks n r ties active w pieces bank maxlen depth unit'.split()
print('d',*cols)
for d,t in sorted(byd.items()):
    print(d,*(t[k] for k in cols))
