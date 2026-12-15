"""Run at repo root with the pinned evidence commit available. No network or re-timing."""
from collections import Counter
import csv
import hashlib
import io
import json
from pathlib import Path
import re
from statistics import median
import subprocess
import sys
import tarfile

ARCHIVE = "b1b74260b8a3616e52beeabc1030e292d2c087f3"
WIKI = {"bytes":11854933, "sha256":"82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"}
dest = Path(sys.argv[1])
dest.mkdir(exist_ok=True, parents=True)


def git(*args):
    return subprocess.check_output(["git", *args])


def blob(p):
    return git("show", ARCHIVE+":"+p)


def eligible(meta, rows, t):
    if "i9-10900K" not in meta["cpu"] or meta["files"].get("wikidata") != WIKI:
        return "host or corpus"
    if (len(rows) < 10 or len(rows) != meta["rounds"] or
            len(set(r["round"] for r in rows)) != len(rows)):
        return "incomplete"
    expected = {f"mibz2-{i}" for i in range(7 if t==10 else 6)}
    cpus = ",".join(map(str, range(t)))
    for r in rows:
        if (r.get("err") or r.get("termination","success")!="success" or
                (r["out"],r["hash"]) != (209700196,"a8830caee5c511a6")):
            return "output"
        assert min(r["cpu"],r["wall"]) > 0
        h = r.get("held_spinner") or {}
        if (r["cpus"]!=cpus or h.get("decoder_cpus")!=cpus or h.get("cpu")!=19 or
                h.get("overlap") != (t==10)):
            return "placement"
        names = r["observed_threads"].split()
        if {s for s in names if re.fullmatch("mibz2-[0-9]+",s)} != expected:
            return "workers"
        scan = [s for s in r["thread_cpu"].split() if s.startswith("mibz2-scan=")]
        if names.count("mibz2-scan")!=1 or len(scan)!=1:
            return "scanner"
        r["high"] = float(scan[0].split("=")[1]) >= 0.04
    return "include"


def checks():
    listing = git("ls-tree","-r","--name-only",ARCHIVE,"release-scaling/").decode().splitlines()
    for p in sorted(listing):
        if not re.fullmatch(r"release-scaling/run-[0-9]{8}T[0-9]{6}Z\.tar\.gz",p):
            continue
        name = p.split("/")[1][:-7]
        if name >= "run-20261212":
            continue
        packed = blob(p)
        digest = hashlib.sha256(packed).hexdigest()
        assert digest == blob(p+".sha256").decode().split()[0]
        with tarfile.open(fileobj=io.BytesIO(packed)) as t:
            def read(s):
                return t.extractfile(name+"/"+s).read()
            meta = json.loads(read("recorded/meta.json"))
            raw = read("runs.jsonl")
            assert raw == read("recorded/runs.jsonl")
        data = list(map(json.loads,raw.splitlines()))
        for key in sorted(meta["arms"]):
            if not key.startswith("mibz2"):
                continue
            arm = "ref" if key=="mibz2" else "other"
            for width in [10,8]:
                rows = [r for r in data if (r["corpus"],r["arm"],r["threads"])==("wikidata",key,width)]
                reason = eligible(meta, rows, width)
                yield [name,digest,arm,meta["arms"][key],width,reason],rows


def matches(high,low):
    pairs = sorted((abs(round(a["wall"]*1e6)-round(b["wall"]*1e6)),a["round"],b["round"],a,b)
                   for a in high for b in low)
    used = set()
    for gap,i,j,a,b in pairs:
        if gap<=1000 and i not in used and j not in used:
            used.update([i,j])
            yield i,j,gap,1000*(a["cpu"]-b["cpu"])


def measure(info,rows):
    name,_,role,version,t,_ = info
    hi = [r for r in rows if r["high"]]
    lo = [r for r in rows if not r["high"]]
    if not hi or not lo:
        return [len(hi),len(lo),None,None,None,None,0,None]
    def delta(key):
        return median(map(key,hi)) - median(map(key,lo))
    wall = delta(lambda r:1000*r["wall"])
    cpu = delta(lambda r:1000*r["cpu"])
    load = delta(lambda r:r["cpu"]/r["wall"])
    # Compare integer microseconds to protect strict thresholds from rounding.
    def med(group,key):
        return median(round(1e6*r[key]) for r in group)
    yes = (med(hi,"wall")-med(lo,"wall")>2000 and
           med(hi,"cpu")-med(lo,"cpu")>4000 and load<0)
    close = list(matches(hi,lo))
    for i,j,gap,value in close:
        paired.writerow([name,role,version,t,i,j,gap,round(value,4)])
    return [len(hi),len(lo),wall,cpu,load,yes,len(close),
            median(x[3] for x in close) if close else None]


def report(t,cells):
    mixed = [v for v in cells if v[5] is not None]
    agree = sum(v[5] for v in mixed)
    among = [v[7] for v in cells if v[7] is not None]
    distinct = len({v[8] for v in mixed})
    print(t,"cells",len(cells),"high",sum(v[0] for v in cells),"low",sum(v[1] for v in cells))
    print("mixed bundles",distinct,"mixed",len(mixed),"agree",agree)
    if mixed:
        print("median deltas wall CPU CPU/wall",*(round(median(v[i] for v in mixed),4) for i in (2,3,4)))
    if t==10:
        print("recurrent",distinct>=4 and 3*agree>=2*len(mixed))
    print("matched count",sum(v[6] for v in cells),"cells",len(among))
    if len(among)>=5:
        d = median(among)
        print("matched CPU",round(d,4),"above" if d>4 else "below" if d < -4 else "between")
    else:
        print("unresolved")


with (dest/"ledger.csv").open("w") as a,(dest/"close.csv").open("w") as b:
    log,paired = (csv.writer(f,lineterminator="\n") for f in (a,b))
    log.writerow("run sha256 role version T state high low wall_ms cpu_ms cpu_per_wall agree pairs paired_cpu_ms".split())
    paired.writerow("run role version T high_round low_round gap_us cpu_ms".split())
    kept = {10:[],8:[]}
    reasons = Counter()
    bundles = set()
    for info,rows in checks():
        bundles.add(info[0])
        reasons[info[4],info[5]]+=1
        result=[None]*8
        if info[5]=="include":
            result=measure(info,rows)
            kept[info[4]].append(result+[info[0]])
        log.writerow(info+[round(v,5) if isinstance(v,float) else v for v in result])
    print("verified bundles",len(bundles))
    print("ledger",sorted(reasons.items()))
    for t in (10,8):
        report(t,kept[t])
