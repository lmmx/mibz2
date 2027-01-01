"""Check integrity and shape of raw process measurements, including return codes."""
from pathlib import Path
from collections import defaultdict,Counter
import csv,sys
data=Path(sys.argv[1])
checks={}
for suite,cells in [('primary',96),('parallel',80),('high',24),('breadth',360),('mix',72),('transfer',64),('limit',36),('positive',26),('R',172),('Rlimit',8),('Rarena',4)]:
    p=data/(suite+'.csv')
    if not p.exists(): continue
    records=defaultdict(list)
    with p.open() as f:
        for r in csv.DictReader(f):
            key=(r['sequence'],r['workers'],r['layout'],r['pair'],r['arm'])
            records[key].append(r)
            if r['call']:
                names=r['sequence'].split('+')
                idx=int(r['call'])+(int(r['pair']) if suite=='transfer' else 0)
                name=names[idx%len(names)]
                assert checks.setdefault(name,(r['length'],r['hash']))==(r['length'],r['hash'])
    assert len(records)==cells,(suite,len(records),cells)
    failed=Counter()
    for (seq,w,l,i,m),rows in records.items():
        rc=int(rows[0]['rc'])
        if rc:
            assert suite in ('limit','positive','Rlimit','Rarena')
            failed[m]+=1
            if m!='base': assert records[seq,w,l,i,'base'][0]['rc']!='0'
        else:
            calls=4 if suite in ('primary','transfer') or (suite=='R' and seq=='wiki') else len(seq.split('+')) if '+' in seq else 3
            assert [int(r['call']) for r in rows]==list(range(calls))
    print(suite,len(records),'processes',sum(len(v) for v in records.values()),'rows, failures',dict(failed))
print('consistent length/hash by file',checks)
