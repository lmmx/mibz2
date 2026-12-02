import json,sys,math,statistics as st
from collections import defaultdict
T={2:12.706,3:4.303,4:3.182,5:2.776,6:2.571,7:2.447,8:2.365,9:2.306,10:2.262,11:2.228,12:2.201,13:2.179,14:2.160,15:2.145,16:2.131,20:2.093}
rows=[json.loads(l) for l in open(sys.argv[1])]
d=defaultdict(dict)
for r in rows:
    if r["termination"]!="success": print("NONSUCCESS",r["corpus"],r["threads"],r["arm"]); continue
    arm="cand" if r["arm"]=="mibz2" else "base"
    d[(r["corpus"],r["threads"],r["round"])][arm]=r
print(f"{'corpus':9} {'t':>2} {'n':>3} | {'wall ratio [95%]':>24} | {'cpu ratio [95%]':>24} | {'rss ratio':>9} | base wall ms")
keys=sorted({(c,t) for c,t,_ in d})
for c,t in keys:
    pr=[v for (cc,tt,_),v in d.items() if cc==c and tt==t and len(v)==2]
    n=len(pr)
    def ci(m):
        x=[math.log(p["cand"][m]/p["base"][m]) for p in pr]
        mu=st.mean(x); se=st.stdev(x)/math.sqrt(n) if n>1 else 0; q=T.get(n,2.0)
        return f"{math.exp(mu):.4f} [{math.exp(mu-q*se):.4f},{math.exp(mu+q*se):.4f}]"
    rss=math.exp(st.mean(math.log(p["cand"]["rss_kb"]/p["base"]["rss_kb"]) for p in pr))
    bw=st.median(p["base"]["wall"] for p in pr)*1000
    hs=all(p["cand"]["hash"]==p["base"]["hash"] for p in pr)
    print(f"{c:9} {t:>2} {n:>3} | {ci('wall'):>24} | {ci('cpu'):>24} | {rss:9.4f} | {bw:8.1f} {'' if hs else 'HASH-DIFF'}")
