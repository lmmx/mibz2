import collections,csv,gzip,statistics,sys
for path in sys.argv[1:]:
    groups=collections.defaultdict(lambda:collections.defaultdict(collections.Counter))
    with gzip.open(path,'rt') if path.endswith('.gz') else open(path) as f:
        for row in csv.DictReader(f):
            if row['round']=='0': continue
            groups[row['shift']][row['round']].update({k:int(v) for k,v in row.items() if k not in ('round','id','shift')})
    for name,v in groups.items():
        print(name,{k:statistics.median(a[k] for a in v.values()) for k in v['1']})
