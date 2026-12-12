import csv,collections
groups=collections.defaultdict(list)
for x in csv.DictReader(open('audit.csv')):
    r={k:int(v) for k,v in x.items()}
    if r['n']>=65536:groups[r['page'],r['original']].append(r)
for k,rows in groups.items():
    assert len(rows)==233
    z={j:sum(r[j] for r in rows) for j in rows[0]}
    e=[r['extent']for r in rows]
    print(k,z)
    print('utilization %.5f'%(z['live']/z['extent']),'max extent',max(e),'max epochs',
          max(r['epochs'] for r in rows),'bits',sorted(collections.Counter((n-1).bit_length() for n in e).items()))
