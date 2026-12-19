import json,sys,math,statistics as st,collections
from scipy import stats
R=collections.defaultdict(dict)
for l in open(sys.argv[1]):
    x=json.loads(l); R[(x['round'],x['rep'])][x['arm']]=x
def ci(v):
    n=len(v); m=st.mean(v); s=st.stdev(v); t=stats.t.ppf(.975,n-1); h=t*s/math.sqrt(n)
    return math.exp(m),math.exp(m-h),math.exp(m+h)
keys=[k for k in R if len(R[k])==3]
print('pairs',len(keys))
for f in ['wall','tsc','construct','elim']:
    med={a:st.median(R[k][a][f] for k in keys) for a in ['base','v6','v6b']}
    line=f"{f:10s} "+' '.join(f"{a}={med[a]/2.3e6 if f!='wall' else med[a]*1e3:8.2f}ms" for a in med)
    for a in ['v6','v6b']:
        g,lo,hi=ci([math.log(R[k][a][f]/R[k]['base'][f]) for k in keys])
        line+=f"  {a}/base {g:.4f} [{lo:.4f},{hi:.4f}]"
    g,lo,hi=ci([math.log(R[k]['v6b'][f]/R[k]['v6'][f]) for k in keys]); line+=f"  v6b/v6 {g:.4f} [{lo:.4f},{hi:.4f}]"
    print(line)
# absolute deltas in TSC cycles
for f in ['tsc','construct','elim']:
    for a in ['v6','v6b']:
        d=[R[k][a][f]-R[k]['base'][f] for k in keys]; print(f, a, 'median delta Mcyc %.1f'%(st.median(d)/1e6))
print('elim cyc/step base %.1f v6 %.1f v6b %.1f'%tuple(st.median(R[k][a]['elim'] for k in keys)/2668970 for a in ['base','v6','v6b']))
