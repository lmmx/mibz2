import csv,sys
def rows(path):
    with open(path) as f:
        return [{k:int(v) for k,v in r.items()} for r in csv.DictReader(f)]
g=rows(sys.argv[1])
audit=rows(sys.argv[2])
assert len(audit)==233 and len(g)==466
for c,key in enumerate(('ordinal','chron')):
    u=[r for r in g if r['chron']==c]
    w={ (r['m'],r['mark']):r[key+'_retired'] for r in audit}
    assert len(w)==len(u)==233 and { (r['m'],r['mark']):r['n'] for r in u}==w
    print(key, {k:sum(r[k] for r in u) for k in u[0] if k not in ('id','chron','mark')})
