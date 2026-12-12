import csv
from collections import Counter
base={}
for r in csv.DictReader(open('borrow.tsv'),delimiter='\t'):
    base[int(r['block']),int(r['mode'])]=r
g=[[],[],[]]
for r in csv.DictReader(open('unwritten.tsv'),delimiter='\t'):
    v=Counter({k:int(t) for k,t in r.items()})
    i,m=v['block'],v['mode']
    assert i==len(g[m])
    b=base[i,m]
    for k,bk in zip('raw decoded fresh copies frames depth finds steps'.split(),'n decoded fresh copies frames depth find extra'.split()):
        assert v[k]==int(b[bk]),(i,m,k,bk,v[k],b[bk])
    assert v['packed']==4+12*v['ports']+v['fresh']+v['marked']*4+v['copies']*8
    v['transport']=v['packed']+(12 if v['ports']>1 else 0)
    v['ever']=v['reserved']+v['regs_cap']+v['env_cap']
    g[m].append(v)
for m,h in enumerate(g):
    assert len(h)==431
    total=Counter()
    for v in h:total.update(v)
    print('mode',m,'total / max')
    for k,v in total.items():
        if k not in ('block','mode') and not k.endswith('_ns'):print(k,v,max(s[k] for s in h))
    ratio=total['transport']/total['decoded']
    high=max((v['transport']/v['decoded'],v['block']) for v in h if v['raw']>450000)
    print('fractions',round(ratio,7),high,'under gates',ratio<=.3 and high[0]<=.4)
    print('time ms',*(k[:-3]+'='+str(round(v/1e6,4)) for k,v in total.items() if k.endswith('_ns')))
    print('prechecksum construction subtotal',sum(total[k+'_ns'] for k in ['runs','weights','init','build','bind'])/1e6)
