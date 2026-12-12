from csv import DictReader
from collections import defaultdict
import statistics as st


def data(name):
    with open(name+'.tsv') as f:
        for d in DictReader(f,delimiter='\t'):
            yield {k:(x if k=='key' else int(x)) for k,x in d.items()}


blocks={b['block'] for b in data('levels') if b['raw']>450000}
ledger=defaultdict(dict)
for v in data('advice'):
    registry=ledger[v['mode'],v['key']]
    assert v['block'] not in registry
    registry[v['block']]=v
assert len(ledger)==4*9
print('mode key large_min med max above16 union union_nodes')
for (m,k),q in sorted(ledger.items()):
    if m!=3:
        assert len(q)==432
        a=[q[i]['height'] for i in blocks]
    else:a=[0];assert len(q)==1
    print(m,k,min(a),st.median(a),max(a),sum(s>16 for s in a),q[431]['height'],q[431]['classes'])
# Re-read every collapsed proof chain and check successive identifications.
ix={'Width':'w','Raw':'m','WithZero':'nz','WN':'wn','WMN':'wmn','WNX':'wnx','WMNX':'wmnx','Monotone':'wn'}
last={}
for v in data('advice_path'):
    p=(v['mode'],v['key'])
    initial=ledger[p][431]['height']
    h,a=last.get(p,(initial,None))
    assert v['height']==h
    if a is not None:
        if p[1]=='Actual':assert a['from']==v['to']
        else:assert all(v[k+'2']==a[k+'1'] for k in ix[p[1]])
    if v['inherit']:
        assert p[1]=='Monotone' and v['w1']>=v['w2'] and v['n1']<=v['n2']
    else:
        assert v['w1']>v['w2'] and v['m1']<v['m2'] and (v['n1'],v['z1'])<(v['n2'],v['z2'])
        h-=1
    last[p]=(h,v)
assert len(last)==len(ledger) and all(t[0]==1 for t in last.values())
