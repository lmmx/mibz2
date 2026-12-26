"""F14. Resolution from the archived tag comparison only. Do not run a decoder."""
import hashlib
import io
import json
import math
import statistics
import subprocess
import tarfile

from lab import REPO

HISTORY="be7249100de10df066563fb279bf4a78ede3d9d6"
PATH="bench/release-decode-parallel-x4/20261225T233119Z-004d9c30673c/evidence.tar.gz"
MEMBER="decode-parallel-20261225T233125Z/recorded/runs.jsonl"
DIGEST="578e4dc65b45cc9fcc1c77c203c39cdcb8780b33abd10601ce46446fd9eca02f"


def history():
    raw=subprocess.check_output(["git","show",HISTORY+":"+PATH],cwd=REPO)
    with tarfile.open(fileobj=io.BytesIO(raw),mode="r:gz") as a:
        src=a.extractfile(MEMBER).read()
    assert hashlib.sha256(src).hexdigest()==DIGEST
    pairs={}
    for r in map(json.loads,src.splitlines()):
        if r["threads"]!=10 or r["corpus"]!="wikidata-x4":
            continue
        assert r["hash"]=="0bb184f44d120804" and r["out"]==838800784
        assert r["termination"]=="success"
        label="new" if r["arm"]=="mibz2-whole" else "old"
        row=pairs.setdefault(r["round"],{})
        assert label not in row
        row[label]=r
    assert len(pairs)==12
    result={"pin":HISTORY,"file":PATH,"member":MEMBER,"runs_sha256":DIGEST,"pairs":len(pairs)}
    for metric in ("api_s","wall"):
        times={k:[p[k][metric] for p in pairs.values()] for k in ("new","old")}
        ratios=[math.log(a/b) for a,b in zip(times["new"],times["old"])]
        sd=statistics.stdev(ratios)
        result[metric]=dict(median_ms={k:1000*statistics.median(v) for k,v in times.items()},
                            ratio=math.exp(statistics.mean(ratios)),log_sd=sd,
                            approx_half_width={n:math.expm1(1.96*sd/math.sqrt(n))
                                               for n in (12,24,36,48,72,96)})
    return result


if __name__=="__main__":
    print(json.dumps(history(),indent=1))
