from collections import Counter,defaultdict
import csv,sys
def collect(table,full):
    data=defaultdict(Counter)
    rows=defaultdict(dict)
    with open(table+'.tsv') as f:
        for a in csv.DictReader(f,delimiter='\t'):
            name=a.pop('name')
            a=Counter({k:int(v) for k,v in a.items()})
            i=a['i']
            assert i not in rows[name]
            assert a['k']==a['one']+a['two']+a['three']
            assert a['n']==a['one']+2*a['two']+3*a['three']
            if name.endswith('b'):assert a['one']<=1
            assert a['work']==4*a['k']+8*a['a']+24*a['b']
            if full:assert a['work2']==4*a['k']+8*a['a2']+24*a['b2']
            data[name].update(a);rows[name][i]=a
    return data,rows
def summary(table,full,partial=False):
    d,rows=collect(table,full)
    ordered=sorted(d,key=lambda name:d[name]['work'])
    print('rules',len(d),'jobs',len(rows[ordered[0]]),'full',full)
    if not partial:
        assert all(len(r)==(431 if full else 24) for r in rows.values())
    print('name density forced% queries segments active dense/compact service',('ms x4' if full else 'cycles per raw'))
    for name in ordered:
        a=d[name]
        print(name,round(a['k']/a['n'],6),round(100*a['anchors']/a['n'],3),a['k'],a['segments'],a['active'],
            *(round(a[k]*4/49050000 if full else a[k]/a['n'],5) for k in ['work','work2']))
    if not partial and not full:
        selected=set(ordered[:8]+['low64a','low32a'])
        for cat in ('low','bin','fan','F','minimum','break'):
            selected.update([name for name in ordered if name.startswith(cat)][:2])
        selected.update([name for name in ordered if name.endswith('b')][:4])
        with open('align.choice','w') as f:
            for name in ordered:
                if name in selected:print(name,file=f)
    if full:
        for tag in ('work','work2'):
            pick=[min((r[i][tag],k) for k,r in rows.items()) for i in range(431)]
            print('supplied best per job',tag,round(sum(v for v,k in pick)*4/49050000,5),Counter(k for v,k in pick))
if __name__=='__main__':
    summary('align_full' if 'full' in sys.argv else 'align','full' in sys.argv,'partial' in sys.argv)
