import csv,sys
from collections import Counter,defaultdict
from tolls import read
def summarize(full):
    d=defaultdict(Counter)
    ref={(a['i'],a['w']):a for a in read('radius') if a['kind']==1}
    seen=set()
    with open('phase.tsv') as f:
        for a in csv.DictReader(f,delimiter='\t'):
            if not a['work2']:break
            name=a.pop('name')
            a=Counter({k:int(v) for k,v in a.items()})
            w=a['w'];i=a['i']
            assert (i,w,name) not in seen
            seen.add((i,w,name))
            if name=='fixed':
                p=ref[i,w]
                assert p['count']==a['k']
                if not a['n']%w:assert p['work']==a['work']
            assert a['slots']<=a['active']<=(a['n']+15)//16
            for z in ('','2'):
                assert a['work'+z]==4*a['k']+8*a['a'+z]+24*a['b'+z]
            a['blocks']=1;d[w,name].update(a)
    if full:assert len(d)==45
    print('w name density runs active_lines compact_lines dense_ms compact_ms avg_dense avg_compact')
    for w,name in sorted(d,key=lambda t:(t[0],d[t]['work'])):
        a=d[w,name];q=209706557/a['n']
        if full:assert q==1 and a['blocks']==431
        print(w,name,round(a['k']/a['n'],6),a['segments'],a['active'],a['slots'],
            *(round(a[k]*4*q/49050000,4) for k in ('work','work2')),
            *(round(a[k]/a['k'],4) for k in ('work','work2')))
if __name__=='__main__':summarize(len(sys.argv)==1)
