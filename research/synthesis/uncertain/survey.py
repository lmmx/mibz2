import csv
from collections import defaultdict
r=defaultdict(list)
for v in csv.DictReader(open('survey.csv')):r[int(v['k'])].append(v)
for h in list(v)[1:]:
    print(h,*[(max if h=='wmax' else sum)(int(a[h]) for a in t) if h!='k' else k for k,t in r.items()])
