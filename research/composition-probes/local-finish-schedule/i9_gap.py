import json,sys,statistics as S,collections
R=[json.loads(l) for l in open(sys.argv[1])]
D=collections.defaultdict(lambda: collections.defaultdict(list))
for r in R:
    if len(r['files'])!=1 or r['forced']: continue
    for c in r['calls']:
        k=(r['cell'],'first' if c['lap']==0 else 'later',r['arm'])
        cpu=c['user_ms']+c['sys_ms']
        for n,v in dict(call=c['call_ms'],user=c['user_ms'],sys=c['sys_ms'],flt=c['minflt']-c['out']/4096,used=c['used'],gap=c['call_ms']-cpu/max(c['used'],1),free=c['free_ms']).items(): D[k][n].append(v)
print('cell lap arm | call user sys faults-beyond-output used unaccounted(call-cpu/used) free')
for k,v in sorted(D.items()):
    print(*k,'|',*[round(S.median(v[n]),1) for n in ('call','user','sys','flt','used','gap','free')])
