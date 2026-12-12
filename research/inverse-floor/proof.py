import csv
from collections import Counter
def read(n):
    with open(n+'.tsv') as f:return [Counter({k:int(t) for k,t in r.items()}) for r in csv.DictReader(f,delimiter='\t')]
ref={(r['block'],r['mode']):r for r in read('unwritten')}
g={}
for r in read('proof'):
    i=r['block'];m=r['mode'];q=r['test'];t=r['threshold'];z=ref[i,m]
    for k in ['decoded','fresh','copies','raw']:assert z[k]==r[k]
    assert r['frames']<=z['frames'] and r['depth']<=z['depth']
    assert r['bytes']==4+12*z['ports']+r['seed']+8*r['refs']+4*r['markers']
    assert r['refs']<=r['copies'] and r['seed']>=r['fresh']
    v=g.setdefault((m,q,t),[])
    assert len(v)==i
    for k in range(2,11):r['p'+str(k)]=r['bytes']-8*r['refs']+4*r['words'+str(k)]+12*(z['ports']>1)
    v.append(r)
assert len(g)==24
print('mode test threshold fresh copies frames finds steps seed refs marks gapmax maxdepth state cap uncompressed flat+witness max_lgX packed max_ratio block affected all_g under_target build order scalar_emit')
for (m,q,t),s in sorted(g.items()):
    assert len(s)==431
    x=Counter()
    for r in s:x.update(r)
    def cost(k):return x['p'+str(k)]
    def high(k):return max((r['p'+str(k)]/r['decoded'],r['block']) for r in s if r['raw']>450000)
    def okay(k):return cost(k)<.3*x['decoded'] and high(k)[0]<.4
    k=min(range(2,11),key=cost)
    ratio,i=high(k)
    flat=x['bytes']+12*233*(m>0)
    bad=sum(r['raw']>450000 and r['p'+str(k)]>.4*r['decoded'] for r in s)
    print(m,q,t,*[x[n] for n in ['fresh','copies','frames','finds','steps','seed','refs','markers']],
        *[max(r[n] for r in s)for n in ['gap','depth','new','cap']],flat,round(flat/x['decoded'],6),k,cost(k),
        round(ratio,7),i,bad,','.join(str(j)for j in range(2,11) if okay(j))or '-',okay(k),
        *[round(x[n+'_ns']/1e6,4)for n in ['build','order','emit']])
    if m==1 and q:
        print('all gap widths, total bytes and max ratio',[(j,cost(j),round(high(j)[0],5)) for j in range(2,11)])
for m in range(3):
    for r,v in zip(g[m,0,4],g[m,1,4]):
        for k in r:
            if not k.endswith('_ns') and k not in ['test']:assert r[k]==v[k],(k,r[k],v[k])
