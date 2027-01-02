import json,sys,statistics as S,collections
R=[json.loads(l) for l in open(sys.argv[1])]
F=["x4","x1","h06","text","random","records","runs","pattern","onebyte"]
D=collections.defaultdict(list)
for r in R:
    if r.get("phase")=="time": D[r["file"],r["arm"]].append(r)
for f in F:
    for a in ("base","lazy-pages","frames"):
        v=D[f,a]
        print(f"{f:8}{a:11} n={len(v)} api {S.median(x['api_ms'] for x in v):8.3f} mean {S.mean(x['api_ms'] for x in v):8.3f} minflt med {S.median(x['minflt'] for x in v):8} mean {S.mean(x['minflt'] for x in v):10.1f} min {min(x['minflt'] for x in v)} max {max(x['minflt'] for x in v)} user {S.mean(x['user_us'] for x in v)/1e3:7.2f} sys {S.mean(x['sys_us'] for x in v)/1e3:7.2f} peak {S.median(x['peak_kb'] for x in v)}")
for r in R:
    if r.get("phase")=="time" and r["others_busy"]>1: print(r["file"],r["arm"],r["layout"],r["round"],r["others_busy"],r["api_ms"]) if r["file"] in F[3:] and r["others_busy"]>3 else None
