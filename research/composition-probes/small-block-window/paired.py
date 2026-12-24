# paired arms by environment: multi.py AB THREADS ROUNDS FILE name:K=V,K=V ...
import json,math,os,subprocess,sys,statistics as st
ab,T,N,f=sys.argv[1],sys.argv[2],int(sys.argv[3]),sys.argv[4]
arms=[(a.split(":")[0],dict(x.split("=") for x in a.split(":")[1].split(",") if x)) for a in sys.argv[5:]]
tq={8:2.306,9:2.262,11:2.201,14:2.145,19:2.093,24:2.064,29:2.045}
def run(e):
    r=json.loads(subprocess.run([ab,"child","mibz2",T,f],env=dict(os.environ,**e),capture_output=True,text=True,check=True).stdout.splitlines()[-1])
    assert not r["err"],r; return r
R={n:[] for n,_ in arms}
for _,e in arms: run(e)
for i in range(N):
    k=i%len(arms); o=arms[k:]+arms[:k]
    if i%2: o=o[::-1]
    for n,e in o: R[n].append(run(e))
assert len({r["hash"] for v in R.values() for r in v})==1
b=R[arms[0][0]]
for n,_ in arms:
    v=R[n]; o=[]
    for k in("wall","cpu"):
        d=[math.log(x[k]/a[k]) for a,x in zip(b,v)]; m=st.mean(d); h=tq[N-1]*st.stdev(d)/N**.5
        o.append(f"{k} {math.exp(m):.3f} [{math.exp(m-h):.3f},{math.exp(m+h):.3f}]")
    print(f"T={T} {os.path.basename(f):13} {n:12}",*o,f"rss {st.median(x["rss_kb"] for x in v)/st.median(x["rss_kb"] for x in b):.3f}x {1e3*st.median(x['wall'] for x in v):.1f}ms runq {1e3*st.median(x['runq_s'] for x in v):.0f}ms",flush=True)
