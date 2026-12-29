"""Independent replay. No warm costs, no interpolation for missing pairs, no timing projection."""
import csv
import json
import math
import statistics as st
import sys
from pathlib import Path

cfe = Path(__file__).resolve().parent.parent / 'compressed-front-end'
root = Path(sys.argv[1])
sample = json.loads((cfe / "join/sample.json").read_text())
arms = sys.argv[2:]
assert arms[:3] == ['S','G','A']
def fit(x,y,z):
    # 2x2 normal equations after centering on sample means. Evaluate at
    # (0,0), as coordinates are already offsets from the whole-file mean.
    def cov(u,v):
        return st.covariance(u,v)
    a,b,d = cov(x,x),cov(x,y),cov(y,y)
    det = a*d-b*b
    assert det>0
    p,q = cov(x,z),cov(y,z)
    return st.mean(z) - ((p*d-q*b)*st.mean(x)+(a*q-b*p)*st.mean(y))/det

def read(arm, s, field):
    data={}
    with (root / 'meter' / arm / 'model.tsv').open() as f:
        for r in csv.DictReader(f, delimiter='\t'):
            name, stage = r['set/pair'], int(r['stage'])
            assert name.split('/')[0] in sample
            if not name.startswith(s+'/'):
                continue
            key = name,stage
            assert key not in data, (arm,key)
            data[key] = int(r[field])
    names = [f'{s}/{a}+{b}' for a,b in sample[s]]
    assert set(data) == {(n,k+j) for n in names for k in range(1,9) for j in (0,100)}, arm
    return [[data[n,i]/2 for i in range(1,9)] for n in names]

for s,pairs in sample.items():
    rows = [list(map(int,l.split())) for l in (root/(s+'.blocks')).read_text().splitlines()]
    assert all(r[0]==i for i,r in enumerate(rows))
    full=[r for r in rows if r[5]>=65536]
    assert all([a,b] in [[p[0],q[0]] for p,q in zip(full[::2],full[1::2])] for a,b in pairs)
    x,y = [[(rows[a][k]+rows[b][k])/2-st.mean(r[k] for r in full) for a,b in pairs] for k in (4,3)]
    print(s, len(full), 'full blocks;',len(pairs),'pairs')
    cycles={a:read(a,s,'cycles') for a in arms}
    def diff(a,b):
        return [sum(u)-sum(v) for u,v in zip(cycles[a],cycles[b])]
    for a in arms:
        values=cycles[a]
        saved=diff('S',a)
        apart='A' if a=='G' else a+'A'
        loop=fit(x,y,diff(apart,a)) if apart in arms else None
        ir=read(a,s,'instructions')
        rep=read(a,s,'rep_bytes')
        avg=lambda r:st.mean(map(sum,r))
        stage=[st.mean(u[i]-v[i] for u,v in zip(values,cycles['S'])) for i in range(8)]
        print(a, f'total {avg(values):.1f} saved {st.mean(saved):.1f} median {st.median(saved):.1f}',
              f'range {min(saved):.1f}..{max(saved):.1f} file {fit(x,y,saved):.1f}',
              'loop', 'open' if loop is None else round(loop,1),
              f'vsG {st.mean(diff(a,"G")):+.1f} instructions {avg(ir):.1f}',
              f'constructor {st.mean(r[2] for r in ir):.1f} rep {st.mean(r[2] for r in rep):.1f}')
        print('  cost vs S by stage',*(f'{v:+.1f}' for v in stage))
        if a!='S' and not a.endswith('A') and s=='wikidata':
            failures=[]
            if st.mean(saved)<600000: failures.append('sample')
            if loop is not None and loop<140000: failures.append('loop')
            if max(stage[2:])>15000: failures.append('later')
            print('  model:', 'STOP '+','.join(failures) if failures else
                  'loop open' if loop is None else 'clears model lines')
