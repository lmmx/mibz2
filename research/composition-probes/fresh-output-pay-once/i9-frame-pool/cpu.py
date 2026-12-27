import json,sys,math,statistics as S
from collections import defaultdict,Counter
R=[json.loads(l) for l in open(sys.argv[1])]
print(Counter(r.get('phase') for r in R))
TT={129:1.979,48:2.012,24:2.069,12:2.201}
def ci(v):
    n=len(v);m=S.mean(v);s=S.stdev(v)/math.sqrt(n);t=TT.get(n,2.0)
    return m,m-t*s,m+t*s
def f(c,k=1): return "%9.3f [%8.3f,%8.3f]"%tuple(x*k for x in c)
seen=set()
for r in R:
    if r.get('phase') not in seen: seen.add(r.get('phase')); print(json.dumps(r)[:900])
for ph in Counter(r.get('phase') for r in R):
    rows=[r for r in R if r.get('phase')==ph and 'api_ms' in r and r.get('round') is not None]
    d=defaultdict(dict)
    for r in rows: d[(r['file'],r['round'],r['layout'])][r['arm']]=r
    files=list(dict.fromkeys(k[0] for k in d))
    for fl in files:
        rd=sorted({k[1] for k in d if k[0]==fl}); lay=sorted({k[2] for k in d if k[0]==fl})
        if len(rd)<5: continue
        print('==',ph,fl,len(rd),lay)
        for m in ('api_ms','user_us','sys_us','cpu/10','gap','minflt'):
            def g(r):
                c=(r['user_us']+r['sys_us'])/1e4
                return {'gap':r['api_ms']-c,'cpu/10':c}.get(m) if m in('gap','cpu/10') else r[m]
            k=1e-3 if m in('user_us','sys_us') else 1
            lv={a:S.mean(g(d[(fl,x,l)][a]) for x in rd for l in lay)*k for a in('base','lazy-pages','frames')}
            o=[f(ci([S.mean(g(d[(fl,x,l)][a])-g(d[(fl,x,l)][b]) for l in lay) for x in rd]),k) for a,b in(('frames','base'),('lazy-pages','base'),('frames','lazy-pages'))]
            print('%-8s'%m,{a:round(v,2) for a,v in lv.items()},' F-B',o[0],' L-B',o[1],' F-L',o[2])
