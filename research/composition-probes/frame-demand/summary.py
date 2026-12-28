"""Extra diagnostics, not alternate gates. Read after grid completion."""
import csv,statistics as st,math,json,gzip
from grid import files,arms,rounds
import score
def interval(x): return tuple(round(t,5) for t in score.ci_mean(x))

def median(xs):
    return round(st.median(xs),4)
for f in ("records","onebyte"):
    obs=[(int(x["calloc_ns"])/1000,int(x["free_ns"])/1000) for x in csv.DictReader(open("cost.csv"))
         if x["file"]==f and x["arm"]=="frames" and int(x["round"])]
    assert len(obs)==24
    print(f,"allocator microseconds median, mean, min, max")
    for x in [*zip(*obs),list(map(sum,obs))]:
        print(median(x),round(st.mean(x),4),min(x),max(x))
data=[json.loads(x) for x in gzip.open("vm.jsonl.gz")]
assert len(data)==sum(16*rounds(f) for f in files)==4752
assert all(r["threads"]==10 for r in data)
print("majflt, huge kB",sum(r["majflt"] for r in data),max(r["anon_huge_kb"] for r in data))
print("medians api_ms user+sys_ms minflt peak_kb drop_ms")
for f in files:
    for a in arms:
        s=[r for r in data if r["file"]==f and r["arm"]==a]
        assert len(s)==2*rounds(f)
        print(f,a,median([r["api_ms"] for r in s]),median([(r["user_us"]+r["sys_us"])/1000 for r in s]),*[median([r[k] for r in s]) for k in ("minflt","peak_kb")],median([r["drop_ns"]/1e6 for r in s]))
for source,rows in [("archive",[json.loads(x) for x in open("../archive/run-20261227T192942Z/runs.jsonl")]),("vm",data)]:
    print(source,"frame penalty change in ms jcc32 minus default; 95% t")
    for f in ("records","onebyte"):
        s={(r["arm"],r["layout"],r["round"]):r["api_ms"] for r in rows if r.get("phase","time")=="time" and r["file"]==f}
        for a,b in ([("frames","base")] if source=="archive" else [("frames","base"),("demand","base"),("deferred","eager")]):
            def diff(i,l): return s[a,l,i]-s[b,l,i]
            print(f,a,b,interval([diff(i,"jcc32")-diff(i,"default") for i in range(24 if source=="archive" else rounds(f))]))
