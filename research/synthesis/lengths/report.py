import csv
from collections import Counter,defaultdict
totals=defaultdict(Counter)
with open('actual.csv') as file:
    for row in csv.DictReader(file):
        c,w,a=map(int,(row['cap'],row['window'],row['add']))
        totals[(c,w,a)].update({k:int(v) for k,v in row.items()})
print('cap window add events mass steps over read hidden affine erased masserased forced would')
for t in sorted(totals):
    print(*t,*(totals[t][k] for k in list(totals[t])[4:]))
