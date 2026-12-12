from statistics import median
import csv,sys
d={k:[] for k in 'NSGRBTUVF'}
for line in csv.DictReader(open(sys.argv[1])):
    d[line['mode']].append({k:int(v)for k,v in line.items() if k!='mode'})
assert all(len(v)==431 for v in d.values())
total=lambda k,s:sum(z[s] for z in d[k])
print('mode finish ratio/square seed hot lazy eager first512 switches peak width states exact')
for k,r in d.items():
    assert total(k,'visits')==71778529
    ms=[x for x in r if x['visits']>=100000]
    assert len(ms)==233
    md=lambda s:median(x[s] for x in ms)
    print(k,total(k,'finish'),'%.6f'%(total(k,'finish')/total('S','finish')),*map(md,'seed hot lazy eager early'.split()),total(k,'flips'),max(x['peak']for x in r),max(x['width']for x in r),total(k,'states'),sum(x['exact']for x in ms))
for k in 'TUVF':
    print(k,'vs sq',sum(x['finish']<y['finish'] for x,y in zip(d[k],d['S'])),'lead saved',total('S','eager')-total(k,'eager'))
