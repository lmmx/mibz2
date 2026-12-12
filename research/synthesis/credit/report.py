import csv,collections,statistics as s
d=collections.defaultdict(list)
for r in csv.DictReader(open('traces.csv')):
    d[int(r['w']),r['arm'],r['mode'],int(r['k'])].append(r)
for w in (8,32):
    for a in 'CT':
        for mode,k in [('base',0),('side',1),('side',2),('side',4),('side',8),('side',16),('side',32),('before',8),('full',1),('full',8),('delta500',8),('erase',0)]:
            t=d[w,a,mode,k]
            def f(v):return [float(x[v]) for x in t]
            print(w,a,mode,k,' '.join(f'{v}={s.median(f(v)):.3f}' for v in ('low','fifo','wait','saving')),'[%.2f,%.2f]'%(min(f('saving')),max(f('saving'))))
