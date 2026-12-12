import csv
from statistics import median
d = {}
for r in csv.DictReader(open("mobile.tsv"),delimiter="\t"):
    d.setdefault((r['kind'], r['inplace'], r['workers']),[]).append(float(r['ms']))
for (k,i,w),a in sorted(d.items()):
    assert len(a)==7
    print(k,i,w,len(a),round(median(a),2),round(median(v/b for v,b in zip(a,d[k,i,'3'])),4))
