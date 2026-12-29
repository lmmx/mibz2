"""Independently check the elimination experiment quoted in the overview.

Input directory contains the v0.5.33 cost probe's elim.dump and counts.tsv.
Use the supplied audit versions of the four loops. Improve the comparison
for A, B and V6 by retaining all events, including the put predicate. Do
not use this build for timing. Z changes the grouping so compare the state,
tape, total steps and total puts only, as in the original harness.
"""
import csv,hashlib,subprocess,sys,tempfile
from pathlib import Path
A=Path(__file__).resolve().parent
M=A.parent/'cost-map'
D=M/'results'
work=Path(sys.argv[1]).resolve()
def data(p):
    return list(csv.DictReader(p.open(),delimiter='\t'))
def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
c=work/'counts.tsv'
assert c.read_bytes()==(D/'block-costs.tsv').read_bytes()
print('431 rows identical to the published file',sha(c),flush=True)
print('arenas',sha(work/'elim.dump'),flush=True)
code=(M/'lineage-check/src/main.rs').read_text()
for k,v in [
    ('Clone, Copy, Default, PartialEq, Eq, Debug)]\nstruct TraceSummary {',
     'Clone, Default, PartialEq, Eq, Debug)]\nstruct TraceSummary {\n    events: Vec<(u8,u32,bool)>,'),
    ('self.steps += 1;\n        match kind', 'self.events.push((kind,w,is_put));\n        self.steps += 1;\n        match kind'),
    ('traces.push(tr_a);', 'assert_eq!(tr_a.events.len(), tr_a.steps);\n        traces.push(tr_a);'),
    ('let tr = traces[bi];','let tr = &traces[bi];')]:
    if k.startswith('let tr') and k not in code: continue
    assert code.count(k)==1,k
    code=code.replace(k,v)
expected=data(D/'lineage-233.tsv')
with tempfile.TemporaryDirectory() as t:
    root=Path(t)
    f=root/'audit.rs';exe=root/'audit';out=root/'out.tsv'
    f.write_text(code)
    subprocess.run(['rustc','--edition=2021','-A','dead_code','-C','opt-level=2',f,'-o',exe],check=True)
    p=subprocess.run([exe,work/'elim.dump',out,'1'],check=True,stderr=subprocess.PIPE,text=True)
    print('\n'.join(l for l in p.stderr.splitlines() if l.startswith(('AUDIT','TOTALS'))))
    seen=data(out)
for a,b in zip(expected,seen,strict=True):
    assert list(a)==list(b)
    assert list(a.values())[:16]==list(b.values())[:16]
print('A B V6 compared full vectors (kind, removed width, put). First 16 fields for all 233 blocks match.')
cost=[r for r in data(c) if r['is_open']=='1']
for r,s in zip(expected,cost,strict=True):
    for key in 'block n m steps self_close bot_wins top_wins equal puts'.split():
        assert r[key]==s[key],(r,s,key)
diff=[(int(a['block']),int(a['z_batches'])-int(b['zorich_batches'])) for a,b in zip(expected,cost) if a['z_batches']!=b['zorich_batches']]
print('model',sum(int(r['zorich_batches']) for r in cost),'batch count difference by block',diff)
ms={k:sum(float(r[k+'_med_us']) for r in expected)/1000 for k in ('a','b','v6','z')}
print('Archived per-block medians only. Sum ms, ratio to A, ratio to B, ns per original step')
for k,v in ms.items():print(k,*(round(x,6) for x in (v,v/ms['a'],v/ms['b'],v*1e6/sum(int(r['steps']) for r in expected))))
