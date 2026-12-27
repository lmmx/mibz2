import json,sys,math,statistics as S
from collections import defaultdict,Counter
R=[json.loads(l) for l in open(sys.argv[1])]
print(Counter((r.get('phase'),r.get('arm')) for r in R))
d=defaultdict(dict)
for r in R:
    if r.get('phase') in('verify','machine','warm') or 'call_ms' not in r: continue
    d[(r['corpus'],r['build'],r['round'])][r['arm']]=r
for co in dict.fromkeys(k[0] for k in d):
    ks=[k for k in d if k[0]==co and 'base' in d[k] and 'life' in d[k]]
    for m,g in dict(call=lambda r:r['call_ms'],user=lambda r:r['user_us']/1e3,sys=lambda r:r['sys_us']/1e3,gap=lambda r:r['call_ms']-(r['user_us']+r['sys_us'])/1e4,flt=lambda r:r['minflt']).items():
        v=[g(d[k]['life'])-g(d[k]['base']) for k in ks]
        h=2*S.stdev(v)/math.sqrt(len(v))
        print(co,len(v),m,'base %.2f life-base %.2f +- %.2f'%(S.mean(g(d[k]['base']) for k in ks),S.mean(v),h))
