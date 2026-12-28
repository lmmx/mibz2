"""Paired differences. Supply either archived runs.jsonl or the VM file (can be gzipped)."""
import gzip,json,math,statistics as st,sys,csv
sys.path.insert(0,"../pin")
import score,plan
from grid import rounds
rows={}
for x in (gzip.open if sys.argv[1].endswith(".gz") else open)(sys.argv[1]):
    r=json.loads(x)
    if r.get("phase","time")!="time": continue
    key=r["file"],r["layout"],r["round"],r["arm"]
    assert key not in rows
    r["cpu"]=(r["user_us"]+r["sys_us"])/1000
    r["sys"]=r["sys_us"]/1000
    r["drop"]=r.get("drop_ns",0)/1e6
    rows[key]=r
vm="demand" in {k[3] for k in rows}
out=csv.writer(sys.stdout,lineterminator="\n")
out.writerow("file arm ref layout n ratio low high ms lo hi cpu_ms sys_ms faults HWM_ratio drop_ms".split())
mean=st.mean
def emit(f,a,b,l,pairs):
    def delta(k):
        return [mean(x[k]-y[k] for x,y in ps) for ps in pairs]
    lr=[mean(math.log(x["api_ms"]/y["api_ms"]) for x,y in ps) for ps in pairs]
    ratio=[math.exp(x) for x in score.ci_mean(lr)]
    hw=lambda i: st.median(p[i]["peak_kb"] for ps in pairs for p in ps)
    values=ratio+list(score.ci_mean(delta("api_ms")))+[mean(delta(k)) for k in ("cpu","sys","minflt")]+[hw(0)/hw(1),mean(delta("drop"))]
    out.writerow([f,a,b,l,len(pairs),*(round(v,5) for v in values)])
for f in plan.FILES:
    n=rounds(f) if vm else plan.FILES[f][2]
    contrasts=[("frames","base"),("lazy" if vm else "lazy-pages","base")]
    if vm:
        contrasts += [(a,b) for a in ("demand","pools","private") for b in ("base","lazy","frames")]
        contrasts += [("demand","private"),("demand","pools"),("deferred","eager")]
    for a,b in contrasts:
        for layout in ("both",*plan.LAYOUTS):
            emit(f,a,b,layout,[[ (rows[f,l,i,a],rows[f,l,i,b]) for l in plan.LAYOUTS if layout in (l,"both")] for i in range(n)])
    for a in (["base","lazy","frames","demand","private","pools","deferred","eager"] if vm else plan.ARMS):
        emit(f,a,a,"jcc/default",[[(rows[f,"jcc32",i,a],rows[f,"default",i,a])] for i in range(n)])
