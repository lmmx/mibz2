import json,sys,math,collections
import numpy as np
sys.path.insert(0,sys.argv[2])
import plan,score
rng=np.random.default_rng(1)
R=[json.loads(l) for l in open(sys.argv[1])]
D=collections.defaultdict(dict); O={}
seq=0
for r in R:
    if r.get("phase")=="time":
        D[r["file"],r["layout"],r["arm"]][r["round"]]=r; r["seq"]=seq; seq+=1
A=("base","lazy-pages","frames")
G=["x1","h06","text","random","records","runs","pattern","onebyte"]
def arr(f,x,a,k="api_ms"): return np.array([D[f,x,a][i][k] for i in range(len(D[f,x,a]))],float)
def hl(d):
    i,j=np.triu_indices(len(d)); return np.median((d[i]+d[j])/2)
def signflip(d,n=200000):
    t=abs(d.mean()); s=0
    for _ in range(n//20000):
        s+=(abs((rng.choice([-1,1],(20000,len(d)))*d).mean(1))>=t-1e-15).sum()
    return (s+1)/(n+1)
def wil(d,n=200000):
    r=np.argsort(np.argsort(abs(d)))+1.; w=abs((np.sign(d)*r).sum()); s=0
    for _ in range(n//20000):
        s+=(abs((rng.choice([-1,1],(20000,len(d)))*r).sum(1))>=w-1e-9).sum()
    return (s+1)/(n+1)
def trim(d,p=.2):
    d=np.sort(d); k=int(p*len(d)); return d[k:len(d)-k].mean()
def boot(d,f=np.mean,n=20000):
    b=f(d[rng.integers(0,len(d),(n,len(d)))],axis=1); return np.percentile(b,[2.5,97.5])
res={}
for arm,ref in (("frames","base"),("lazy-pages","base"),("frames","lazy-pages")):
    print("==",arm,"-",ref)
    for f in G:
        logs=[];ms=[]
        for x in plan.LAYOUTS:
            b,a=arr(f,x,ref),arr(f,x,arm); logs.append(np.log(a/b)); ms.append(a-b)
        L=np.mean(logs,0);M=np.mean(ms,0); res[arm,ref,f]=(L,M,logs,ms)
        n=len(L); se=L.std(ddof=1)/n**.5; hw=score.t_crit(n-1)*se
        m=L.mean()
        print(f"{f:8} n={n} ratio {math.exp(m):.4f} [{math.exp(m-hw):.4f},{math.exp(m+hw):.4f}] t={m/se:+.2f} sdlog%={100*L.std(ddof=1):.2f} hw%={100*hw:.2f} | ms {M.mean():+.3f} [{M.mean()-score.t_crit(n-1)*M.std(ddof=1)/n**.5:+.3f},{M.mean()+score.t_crit(n-1)*M.std(ddof=1)/n**.5:+.3f}] med {np.median(M):+.3f} HL {hl(M):+.3f} trim20 {trim(M):+.3f} HL% {100*(math.exp(hl(L))-1):+.2f} med% {100*(math.exp(np.median(L))-1):+.2f} | up {int((M>0).sum())}/{n} p_flip {signflip(L):.4f} p_wilc {wil(L):.4f} bootCI% {np.round(100*(np.exp(boot(L))-1),2)}")
        for x,l,mm in zip(plan.LAYOUTS,logs,ms):
            se=l.std(ddof=1)/n**.5
            print(f"      {x:8} ratio {math.exp(l.mean()):.4f} t={l.mean()/se:+.2f} mean {mm.mean():+.3f} med {np.median(mm):+.3f} HL {hl(mm):+.3f} up {(mm>0).sum()}/{n} p_flip {signflip(l,40000):.3f} ms q10..90 {np.round(np.percentile(mm,[0,10,25,50,75,90,100]),2)}")
        print("      halves: first",round(100*L[:n//2].mean(),2),"second",round(100*L[n//2:].mean(),2), " by order-parity", [round(100*L[k::6].mean(),2) for k in range(6)])
        k=np.argsort(-abs(L-np.median(L)))[:3]; 
        for q in (1,2,3):
            keep=np.ones(n,bool);keep[k[:q]]=False; l=L[keep]; h=score.t_crit(len(l)-1)*l.std(ddof=1)/len(l)**.5
            print(f"      drop {q} most extreme (rounds {k[:q].tolist()}): {math.exp(l.mean()):.4f} [{math.exp(l.mean()-h):.4f},{math.exp(l.mean()+h):.4f}]")
np.set_printoptions(linewidth=200,precision=3,suppress=True)
print("per-round pooled ms frames-base")
for f in G[2:]: print(f,res["frames","base",f][1])
print("per-round pooled ms lazy-base")
for f in G[2:]: print(f,res["lazy-pages","base",f][1])
