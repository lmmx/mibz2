from collections import defaultdict
import csv,sys
record=defaultdict(list)
with open(sys.argv[1]) as file:
    for z in csv.DictReader(file):
        r={k:int(v) for k,v in z.items()}
        record[r['kind'],r['depth']].append(r)
print('kind depth worst fraction-of-bits-fitting-16 all-keys-over16 all-keys-over8 avg-arity distinct-sets-fitting')
for (kind,d),group in sorted(record.items()):
    def s(fn):return sum(fn(r)*r['bits'] for r in group)/sum(r['bits'] for r in group)
    m=2**d
    print(kind,d,max(r['maxrank'] for r in group),'%.6f %.6f %.6f %.3f %.3f'%(s(lambda r:r['maxrank']<=16),s(lambda r:r['over16'])/m,s(lambda r:r['over8'])/m,s(lambda r:r['sum'])/m,s(lambda r:r['h16'])))
