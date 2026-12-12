import csv,sys
from collections import Counter,defaultdict
def read(path):
    row=[{k:int(x)for k,x in r.items()}for r in csv.DictReader(open(path))]
    ids=sorted({r['block'] for r in row});assert len(ids)==233
    return row,ids[117]
g,n=read(sys.argv[1]);h,_=read(sys.argv[2])
assert len(g)==932 and len(h)==9320
for label,at in [('full',0),('held',n)]:
    print(label,*list(g[0])[1:],'peak_chain')
    for k in range(4):
        u=[r for r in g if r['kind']==k and r['block']>=at]
        print(label,k,*(sum(x[b]for x in u)for b in list(g[0])[2:]),max(x['big']for x in u))
    print(label,'kind primitive d m groups single fit16 over64 mass_biggest mean_log2')
    t=defaultdict(Counter)
    for r in h:
        if r['block']<at:continue
        t[r['kind'],r['primitive'],r['d']].update(r)
    for key,z in sorted(t.items()):
        print(label,*key,z['m'],z['groups'],z['single'],z['fit16'],z['over64'],z['largest'],round(z['bits']/z['m'],5))
