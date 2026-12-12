import csv,collections,sys
d={};n={}
for r in csv.DictReader(open(sys.argv[1])):
    w=int(r['width'])
    n[w]=n.get(w,0)+1
    g=d.setdefault(w,collections.Counter())
    g.update({k:int(v) for k,v in r.items() if k not in ('block','width')})
for w,g in sorted(d.items()):
    assert n[w]==431 and g['bytes']==209700196 and g['different_bytes']==183717548
    assert g['open']+g['primary']+g['unknown']==g['base_unknown']
    print(w,' '.join(f'{a}={g[a]}' for a in g))
