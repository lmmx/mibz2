import json,sys,math,collections
import numpy as np
sys.path.insert(0,sys.argv[2])
import plan,score
rng=np.random.default_rng(3)
D=collections.defaultdict(dict)
for l in open(sys.argv[1]):
    r=json.loads(l)
    if r.get("phase")=="time": D[r["file"],r["layout"],r["arm"]][r["round"]]=r
S=["text","random","records","runs","pattern","onebyte"]
def a(f,x,m): return np.array([D[f,x,m][i]["api_ms"] for i in range(24)])
def rep(lab,d,L):
    t=score.t_crit(23); print(f"{lab} ms {d.mean():+.3f} [{d.mean()-t*d.std(ddof=1)/24**.5:+.3f},{d.mean()+t*d.std(ddof=1)/24**.5:+.3f}]  % {100*L.mean():+.2f} [{100*(L.mean()-t*L.std(ddof=1)/24**.5):+.2f},{100*(L.mean()+t*L.std(ddof=1)/24**.5):+.2f}] t={L.mean()/(L.std(ddof=1)/24**.5):.2f}")
print("frames against the mean of base and lazy-pages (after the fact)")
Z=[]
for f in S:
    d=np.mean([a(f,x,"frames")-(a(f,x,"base")+a(f,x,"lazy-pages"))/2 for x in plan.LAYOUTS],0)
    L=np.mean([np.log(a(f,x,"frames"))-(np.log(a(f,x,"base"))+np.log(a(f,x,"lazy-pages")))/2 for x in plan.LAYOUTS],0)
    rep(f"{f:8}",d,L); Z.append((d.mean(),d.var(ddof=1)/24))
m,v=np.array(Z).T; c=(m/v).sum()/(1/v).sum(); se=(1/(1/v).sum())**.5; print("fixed ms, six files",round(c,4),"+-",round(1.98*se,4)," weights",dict(zip(S,np.round((1/v)/(1/v).sum(),2))))
# weights of frames-base fixed cost, plus unweighted mean and per layout
for arm in ("frames","lazy-pages"):
    M=[np.mean([a(f,x,arm)-a(f,x,"base") for x in plan.LAYOUTS],0) for f in S]
    m=np.array([q.mean() for q in M]);v=np.array([q.var(ddof=1)/24 for q in M])
    print(arm,"weights",dict(zip(S,np.round((1/v)/(1/v).sum(),2))),"unweighted mean of six",round(m.mean(),3),"+-",round(1.98*(v.sum())**.5/6,3), "HL-type: median of file medians", round(float(np.median([np.median(q) for q in M])),3))
    for x in plan.LAYOUTS:
        q=[a(f,x,arm)-a(f,x,"base") for f in S]; mm=np.array([z.mean() for z in q]);vv=np.array([z.var(ddof=1)/24 for z in q]); print("   ",x,round((mm/vv).sum()/(1/vv).sum(),3),"+-",round(1.98/(1/vv).sum()**.5,3))
    # fixed cost with a robust location per file: 20% trimmed mean, Yuen se
    T=[];W=[]
    for q in M:
        s=np.sort(q);g=4;tm=s[g:-g].mean();w=np.clip(q,s[g],s[-g-1]);T.append(tm);W.append(w.var(ddof=1)/((1-2*g/24)**2*24))
    T,W=np.array(T),np.array(W);print("    trimmed fixed cost",round((T/W).sum()/(1/W).sum(),4),"+-",round(2/(1/W).sum()**.5,4),dict(zip(S,np.round(T,3))))
# chance that BOTH records and onebyte have t this large under neutral, and any two of six have p this small
# permute arm labels frames/base within each round & layout jointly? (round-level flip) : statistic = second largest t among six
Ls=[np.mean([np.log(a(f,x,"frames")/a(f,x,"base")) for x in plan.LAYOUTS],0) for f in S]
def t(L): return L.mean(-1)/(L.std(-1,ddof=1)/24**.5)
obs=np.sort([t(L) for L in Ls]); N=100000
sims=np.sort(np.stack([t(L*rng.choice([-1,1],(N,24))) for L in Ls],1),1)
print("obs t sorted",obs.round(2),"P(second largest >= obs)",(sims[:,-2]>=obs[-2]).mean(),"P(largest>=obs)",(sims[:,-1]>=obs[-1]).mean(),"P(sum t>=obs)",(sims.sum(1)>=obs.sum()).mean())
# likelihood of guard outcome vs true fixed cost: exactly this pattern
for c in (0,.01,.02,.03,.05,.067,.09):
    p=[]
    for f,L in zip(S,Ls):
        r=(L-L.mean())*math.sqrt(24/23); b=np.mean([a(f,x,"base").mean() for x in plan.LAYOUTS]); q=r[rng.integers(0,24,(40000,24))]+math.log(1+c/b)
        lo=q.mean(1)-score.t_crit(23)*q.std(1,ddof=1)/24**.5; p.append(((lo>0)&(q.mean(1)>math.log(1.015))).mean())
    p=np.array(p); no=np.prod(1-p); one=sum(p[i]*np.prod(np.delete(1-p,i)) for i in range(6))
    print(f"true fixed cost {c:.3f} ms: P(any small) {1-no:.3f} P(two+) {1-no-one:.4f} records {p[2]:.3f} onebyte {p[5]:.3f} as% onebyte {100*c/3.24:.2f} runs {100*c/2.728:.2f} records {100*c/13.86:.2f}")
g=[json.loads(l) for l in open(sys.argv[1])]
b=[r for r in g if r.get("phase")=="time" and r["file"]=="onebyte"]
for k in (0,1):
    z=[r["api_ms"] for r in b if (r["others_busy"]>.5)==bool(k)]; print("onebyte others_busy>0.5" if k else "onebyte idle",len(z),round(np.mean(z),3), collections.Counter(r["arm"] for r in b if (r["others_busy"]>.5)==bool(k)))
