import json,sys,math,collections
import numpy as np
sys.path.insert(0,sys.argv[2])
import plan,score
rng=np.random.default_rng(7)
R=[json.loads(l) for l in open(sys.argv[1])]
D=collections.defaultdict(dict)
T=[r for r in R if r.get("phase")=="time"]
for r in T: D[r["file"],r["layout"],r["arm"]][r["round"]]=r
S=["text","random","records","runs","pattern","onebyte"]; G=["x1","h06"]+S
BL=dict(text=8,random=3,records=3,runs=1,pattern=6,onebyte=1)
MB=dict(text=7.94,random=2.,records=2.4,runs=2.5,pattern=4.9,onebyte=5.)
def arr(f,x,a): return np.array([D[f,x,a][i]["api_ms"] for i in range(len(D[f,x,a]))],float)
def pair(f,arm,ref="base"):
    b=[arr(f,x,ref) for x in plan.LAYOUTS];a=[arr(f,x,arm) for x in plan.LAYOUTS]
    return np.mean([np.log(p/q) for p,q in zip(a,b)],0), np.mean([p-q for p,q in zip(a,b)],0)
def chi2sf(x,k): # Wilson-Hilferty avoided: simulate
    return float((rng.chisquare(k,400000)>=x).mean())
tc={n:score.t_crit(n-1) for n in (24,48)}
def fails(L,f): # L (..., n) logs -> bool
    n=L.shape[-1]; m=L.mean(-1); lo=m-tc[n]*L.std(-1,ddof=1)/n**.5
    return (lo>0)&((m>math.log(1.015)) if f in S else True)
print("### chance of false guard loss, noise of THIS run (centred residuals)")
N=200000
for arm in ("frames","lazy-pages"):
  for how in ("bootstrap","signflip","normal"):
    tot=np.zeros(N,int);small=np.zeros(N,int);per={}
    for f in G:
        L=pair(f,arm)[0]; r=L-L.mean(); n=len(r)
        r=r*math.sqrt(n/(n-1)); F=np.zeros(N,bool)
        for s in range(0,N,20000):
            if how=="bootstrap": q=r[rng.integers(0,n,(20000,n))]
            elif how=="signflip": q=r*rng.choice([-1,1],(20000,n))
            else: q=rng.normal(0,r.std(),(20000,n))
            F[s:s+20000]=fails(q,f)
        per[f]=round(100*F.mean(),2); tot+=F; small+=F if f in S else 0
    print(arm,how,per,"P(>=1 of 8)=%.3f P(>=2 of 8)=%.4f | small only >=1 %.3f >=2 %.4f"%((tot>=1).mean(),(tot>=2).mean(),(small>=1).mean(),(small>=2).mean()))
print("### chance to fail as a function of a true uniform cost (bootstrap residuals), frames noise")
for kind,vals in (("ms",(0,.02,.05,.08,.1,.15,.2)),("pct",(0,.5,1,1.5,2,2.5))):
  for v in vals:
    tot=np.zeros(N//4,int);per={}
    for f in S:
        L=pair(f,"frames")[0]; r=(L-L.mean())*math.sqrt(24/23); base=np.mean([arr(f,x,"base").mean() for x in plan.LAYOUTS])
        sh=math.log(1+(v/base if kind=="ms" else v/100))
        F=np.concatenate([fails(r[rng.integers(0,24,(10000,24))]+sh,f) for _ in range(N//40000)]); per[f]=round(100*F.mean(),1); tot+=F
    print(kind,v,per,"any %.2f two+ %.2f"%((tot>=1).mean(),(tot>=2).mean()))
print("### margins to the limits (frames, lazy)")
for arm in ("frames","lazy-pages"):
  for f in S:
    L,M=pair(f,arm); n=24; se=L.std(ddof=1)/n**.5; m=L.mean(); lo=m-tc[24]*se
    # round removals which would change it
    loo=[bool(fails(np.delete(L,i)[None,:] if False else np.delete(L,i),f)) if False else None for i in range(0)]
    def f2(l): k=len(l); return (l.mean()-score.t_crit(k-1)*l.std(ddof=1)/k**.5>0) and l.mean()>math.log(1.015)
    j=[f2(np.delete(L,i)) for i in range(n)]
    print(f"{arm:10} {f:8} mean {100*(math.exp(m)-1):+.3f}% (limit +1.5: gap {100*(math.exp(m)-1.015):+.3f}) low {100*(math.exp(lo)-1):+.3f}% (limit 0) => fails {f2(L)}; leave-one-out fails in {sum(j)}/24; P(boot fails) {np.mean([f2(L[rng.integers(0,24,24)]) for _ in range(4000)]):.2f}; arith-mean-of-ms ratio {100*(sum(arr(f,x,arm).sum() for x in plan.LAYOUTS)/sum(arr(f,x,'base').sum() for x in plan.LAYOUTS)-1):+.2f}% median ratio {100*(np.median(np.r_[tuple(arr(f,x,arm) for x in plan.LAYOUTS)])/np.median(np.r_[tuple(arr(f,x,'base') for x in plan.LAYOUTS)])-1):+.2f}% min diff ms {min(arr(f,x,arm).min() for x in plan.LAYOUTS)-min(arr(f,x,'base').min() for x in plan.LAYOUTS):+.3f}")
print("### common models over the six small files, after the fact")
def fit(arm,ref,files,w,use="ms"):
    m=[];s=[];X=[]
    for f in files:
        L,M=pair(f,arm,ref); d=M if use=="ms" else 100*L
        m.append(d.mean()); s.append(d.std(ddof=1)/len(d)**.5); X.append(w(f))
    m,s,X=map(np.array,(m,s,X)); W=X/s**2; c=(W*m).sum()/(W*X).sum(); se=1/math.sqrt((X**2/s**2).sum())
    q=(((m-c*X)/s)**2).sum(); q0=((m/s)**2).sum()
    # flip test
    ds=[pair(f,arm,ref) for f in files]; ds=[(d[1] if use=="ms" else 100*d[0]) for d in ds]
    cnt=0;NN=100000
    st=sum((X[i]/s[i]**2)*(rng.choice([-1,1],(NN,len(d)))*d).mean(1) for i,d in enumerate(ds))/(W*X).sum()
    p=((abs(st)>=abs(c)).sum()+1)/(NN+1)
    return c,se,p,q,chi2sf(q,len(files)-1),q0,chi2sf(q0,len(files))
ALL=S; NOT=["text","random","runs","pattern"]
for arm,ref in (("frames","base"),("lazy-pages","base"),("frames","lazy-pages")):
    for nm,w,u in (("fixed ms/call",lambda f:1.,"ms"),("ms per block",lambda f:float(BL[f]),"ms"),("fixed %",lambda f:1.,"pct"),("ms per 10MB out",lambda f:MB[f]/10,"ms")):
        for lab,fs in (("all six",ALL),("without the 2 failed",NOT)):
            c,se,p,q,pq,q0,p0=fit(arm,ref,fs,w,u)
            print(f"{arm}-{ref} {nm:16} {lab:21} {c:+.4f} +-{1.98*se:.4f} (95%) p_flip {p:.4f} | misfit chi2 {q:.2f} p {pq:.3f} | zero model chi2 {q0:.2f} p {p0:.3f}")
    # leave one out
    print("   leave one file out, fixed ms:",{f:tuple(round(z,3) for z in fit(arm,ref,[g for g in S if g!=f],lambda f:1.)[:3]) for f in S})
print("### position effects")
seq=collections.defaultdict(list); prev=None
for i,r in enumerate(T):
    k=(r["file"],r["round"],r["layout"]); seq[k].append(r); r["pos"]=len(seq[k])-1; r["prev"]=(T[i-1]["file"],T[i-1]["arm"]) if i else None
for f in G:
    X=[];y=[]
    n=len(D[f,"default","base"])
    P=np.zeros((3,3)); C=np.zeros((3,3))
    for x in plan.LAYOUTS:
        for i in range(n):
            t=[D[f,x,a][i] for a in plan.ARMS]; m=np.mean([math.log(r["api_ms"]) for r in t])
            for j,r in enumerate(t):
                P[j,r["pos"]]+=100*(math.log(r["api_ms"])-m); C[j,r["pos"]]+=1
    print(f"{f:8} counts {C.astype(int).tolist()} mean% by place (1st,2nd,3rd) {np.round((P.sum(0)/C.sum(0)),2)}; by arm x place {np.round(P/C,2).tolist()}")
# all small files pooled place effect with se
for g,lab in ((S,"six small"),(["runs","onebyte"],"one-block"),(["text","random","records","pattern"],"multi")):
    v=[[],[],[]]
    for f in g:
        for x in plan.LAYOUTS:
            for i in range(24):
                t=[D[f,x,a][i] for a in plan.ARMS]; m=np.mean([math.log(r["api_ms"]) for r in t])
                for r in t: v[r["pos"]].append(100*(math.log(r["api_ms"])-m))
    print(lab,"place effect %",[f"{np.mean(q):+.2f}+-{2*np.std(q)/len(q)**.5:.2f}" for q in v])
# adjusted diff: remove place effect
print("### frames-base with arm+place+round-layout least squares (ms)")
for f in S:
    rows=[];y=[]
    n=24;k=0
    for x in plan.LAYOUTS:
        for i in range(n):
            for a in plan.ARMS:
                r=D[f,x,a][i]; z=np.zeros(48+4); z[k]=1
                if a=="lazy-pages": z[48]=1
                if a=="frames": z[49]=1
                if r["pos"]: z[49+r["pos"]]=1
                rows.append(z);y.append(r["api_ms"])
            k+=1
    A=np.array(rows);y=np.array(y);b,rs,_,_=np.linalg.lstsq(A,y,rcond=None);s2=((y-A@b)**2).sum()/(len(y)-A.shape[1]);cv=s2*np.linalg.inv(A.T@A)
    print(f"{f:8} lazy {b[48]:+.3f}+-{2*cv[48,48]**.5:.3f} frames {b[49]:+.3f}+-{2*cv[49,49]**.5:.3f} place2 {b[50]:+.3f} place3 {b[51]:+.3f}")
print("### CPU time (user+sys, us) paired frames-base, lazy-base")
for arm in ("frames","lazy-pages"):
  for f in S:
    d=np.mean([[D[f,x,arm][i]["user_us"]+D[f,x,arm][i]["sys_us"]-D[f,x,"base"][i]["user_us"]-D[f,x,"base"][i]["sys_us"] for i in range(24)] for x in plan.LAYOUTS],0)/1e3
    print(arm,f"{f:8} {d.mean():+.3f} ms +-{tc[24]*d.std(ddof=1)/24**.5:.3f}")
print("### faults paired")
for arm in ("frames","lazy-pages"):
  for f in S:
    d=np.mean([[D[f,x,arm][i]["minflt"]-D[f,x,"base"][i]["minflt"] for i in range(24)] for x in plan.LAYOUTS],0)
    print(arm,f"{f:8} {d.mean():+.2f} +-{tc[24]*d.std(ddof=1)/24**.5:.2f}")
print("### other work: exclude pairs in which others_busy>1.5 in either")
for f in S:
    o=[]
    for x in plan.LAYOUTS:
        for i in range(24):
            a,b=D[f,x,"frames"][i],D[f,x,"base"][i]
            if max(a["others_busy"],b["others_busy"])<=1.5: o.append(math.log(a["api_ms"]/b["api_ms"]))
    o=np.array(o); print(f, len(o), f"{100*o.mean():+.2f}% +-{200*o.std()/len(o)**.5:.2f}", "median others_busy", {a:float(np.median([D[f,x,a][i]['others_busy'] for x in plan.LAYOUTS for i in range(24)])) for a in plan.ARMS})
