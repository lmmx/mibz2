import csv
from statistics import median
from collections import Counter
def table(name):
    with open(name+'.tsv') as f:return [Counter({k:int(v) for k,v in r.items()}) for r in csv.DictReader(f,delimiter='\t')]
ref={(r['block'],r['mode']):r for r in table('proof') if r['test']==2}
arms=[[],[],[]]
for d in table('joined'):
    m=d['mode'];i=d['block'];a=ref[i,m]
    assert len(arms[m])==i
    for k in ['fresh','copies','frames','depth','raw','decoded']:assert a[k]==d[k]
    assert d['frames']==d['tiny']+d['long'] and d['issued']==a['refs']
    assert d['bytes']==4+d['ports']*12+d['words']*4+d['seed']
    d['transport']=d['bytes']+12*(d['ports']>1)
    d['long_body']=d['decoded']-(d['seed']-8)
    arms[m].append(d)
for m,x in enumerate(arms):
    assert len(x)==431
    print('mode',m)
    s=Counter()
    for d in x:s.update(d)
    for k in ['frames','tiny','long','issued','seed','words','ports','long_body','bytes','transport','reserved','new']:
        print(k,s[k],max(d[k] for d in x))
    v=s['transport']/s['decoded'];w=max((d['transport']/d['decoded'],d['block']) for d in x if d['raw']>450000)
    print('fractions',round(v,7),w,'pass',v<.17 and w[0]<.35,'late reference ms',round(s['emit']/1e6,2))
    for arm in ['four','eight','joint','split']:
        timings=[s[arm+'_'+key]/1e6 for key in ['init','build','bind']]
        p=[d['joint_build']/d[arm+'_build'] for d in x if d['raw']>450000]
        print(arm,'init build bind ms',*[round(t,3) for t in timings],'joint/build median ratio',round(median(p),5),'wins',sum(v<1 for v in p))
