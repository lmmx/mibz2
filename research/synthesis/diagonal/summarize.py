import csv,sys
from collections import defaultdict
def aggregate(path,key,maxima):
    rows=defaultdict(list)
    for r in csv.DictReader(open(path)):
        rows[r[key]].append(r)
    print(' '.join(next(iter(rows.values()))[0]))
    for h,a in rows.items():
        print(*(h if k==key else len(a) if k=='block' else (max if k in maxima else sum)(int(r[k]) for r in a) for k in a[0]))
if __name__=='__main__':
    aggregate('ports.csv','limit',{'longest','peakLong'})
