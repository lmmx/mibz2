import gzip
import csv,sys,statistics as st,collections
from pathlib import Path
def load(path):
    rounds=collections.defaultdict(collections.Counter)
    for r in csv.DictReader(gzip.open(path,'rt') if str(path).endswith('.gz') else open(path)):
        v={k:int(x) for k,x in r.items()}
        t=rounds[v['round']]
        t['bytes']+=v['len']
        t['whole']+=v['plan']+v['finish']
        if not v['chased']:continue
        t['open']+=1
        for key in list(v)[11:34]: t[key]+=v[key]
        for start,end,label in [('rank','arena','setup'),('arena','assigned','induce'),('assigned','sealed','seal'),('sealed','wired','wire'),('wired','edited','edit'),('edited','chased','chase'),('rank','wired','build'),('rank','edited','constructor'),('rank','chased','program')]:
            t[label]+=v[end]-v[start]
        t['emit']+=v['finish']
    return rounds
if __name__=='__main__':
    for path in sys.argv[1:]:
        r=load(path)
        print(path,dict(r.pop(0)))
        for k in 'setup induce seal wire edit chase emit build constructor program whole'.split():
            ns=st.median(a[k] for a in r.values())
            print(k,round(ns/1e6,3),'ms',round(ns/r[1]['bytes'],4),'ns/B',round(100*ns/st.median(a['whole'] for a in r.values()),2),'%')
