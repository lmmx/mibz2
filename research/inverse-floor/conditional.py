from collections import Counter
from pathlib import Path
import csv,sys
def rows(path):
    for q in csv.DictReader(open(path),delimiter='\t'):yield {k:int(v) for k,v in q.items()}
table={}
source={(x['block'],x['k']):x for x in rows(Path(__file__).with_name('active.tsv'))}
for r in rows(sys.argv[1]):
    b,k,i=r['block'],r['k'],r['step']
    if i>1: last=table[k,i-1,b]; v,a,x=last['v'],last['arcs'],last['runs']
    else: last=source[b,k];v,a,x=last['active'],last['packets'],last['runs']
    assert r['cond_r']<=x+a-v and r['cond_v']==a
    assert r['arcs']<=r['bands']+r['switches'] and r['runs']<=r['eruns']+r['switches']
    assert r['seqs']<=r['arcs'] and r['dedup']<=r['spell']
    table[k,i,b]=r
print('k pass arcs runs slots %n R/R0 tax spell dedup chunks B %B lift AVL cumulative sum_ms peakmem')
for k in [0,4,8,16,32]:
    cum=0
    for i in range(1,5):
        t=Counter();peak=0
        for b in range(1,432):
            if (k,i,b) not in table:
                r=table[k,i-1,b].copy()
                assert r['m']==(r['m0'] if i==2 else table[k,i-2,b]['m'])
                for j in 'lift_ns build_ns spell_ns'.split():r[j]=0
                table[k,i,b]=r
            r=table[k,i,b]
            t.update(r);peak=max(peak,r['memory'])
        assert t['n']==209706557
        cum+=t['lift_ns']+t['build_ns']
        ok=t['runs']<=1.25*t['r0'] and (t['m']<=.005*t['n'] and t['ledger']<=.5*t['n'] if k else t['m']<=.08*t['n'])
        print(k,i,t['arcs'],t['runs'],t['m'],round(100*t['m']/t['n'],4),round(t['runs']/t['r0'],3),t['tax'],t['spell'],t['dedup'],t['chunks'],t['ledger'],round(100*t['ledger']/t['n'],4),*(round(v*1e-6,1) for v in [t['lift_ns'],t['build_ns'],cum]),peak,'*' if ok else '')
