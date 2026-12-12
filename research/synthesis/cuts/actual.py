import csv
from collections import Counter,defaultdict
d=defaultdict(Counter)
for r in csv.DictReader(open("actual.csv")):
    c=d[int(r["d"])]
    c["blocks"]+=1
    for k,v in r.items():
        if k=="depth":
            c[k]=max(c[k],int(v))
        else:
            c[k]+=int(v)
cols="blocks n r active overlaps letters copy leaves branches depth w pieces bank".split()
print("d",*cols)
for i,c in sorted(d.items()):
    print(i,*(c[k] for k in cols))
