"""Post-registration sensitivity only. Audit fixed starts and per-call transfer in #4232."""
from collections import defaultdict
from dataclasses import replace
import gzip
import json
from pathlib import Path
from statistics import median
import subprocess as sp

from history import PIN, PHASES, physical, rows
from model import Block, replay

CUTS = "start rank bands wired alloc tour end".split()


def read_call(layout, trial):
    path = f"research/composition-probes/worker-return-cost/data/traces/{layout}-wikidata-{trial}.gz"
    raw = gzip.decompress(sp.check_output(["git","show",PIN+":"+path]))
    marks = defaultdict(dict)
    current = {}
    slots = []
    for line in raw.decode().splitlines():
        tid, time, cpu, kind, value = line.split()
        t,c,j = int(time),int(cpu),int(value)
        if kind == "slot":
            slots.append(c)
        elif kind != "scan":
            if kind == "start":
                current[tid] = j
            if kind in CUTS[1:-1]:
                j = current[tid]
            assert kind not in marks[j]
            marks[j][kind] = (t,c)
    assert len(marks) == len(slots) == 432
    service = []
    observed = advanced = marks[0]["wait"][0]
    for i in range(431):
        b = marks[i]
        issue, job, start, end, ready, take = (b[k][0] for k in "issue job start end ready take".split())
        assert issue <= job <= start <= end <= ready <= take
        assert observed == b["wait"][0] <= take
        cost = marks[i+1]["wait"][0] - max(observed,ready)
        cpu = b["end"][1] - b["start"][1]
        observed = max(observed,ready) + cost
        advanced = max(advanced,start,ready-.2*cpu) + cost
        row = dict.fromkeys(PHASES,0)
        if "rank" in b and "tour" in b:
            for k,a,z in zip(PHASES,CUTS,CUTS[1:]):
                row[k] = b[z][1]-b[a][1]
        else:
            row["other"] = cpu
        assert sum(row.values()) == cpu
        row["scan"] = b["issue"][1] - (marks[i-1]["issue"][1] if i else slots[0])
        row["caller"] = marks[i+1]["wait"][1]-b["take"][1]
        service.append(row)
    assert observed == marks[431]["wait"][0]
    return service, (observed-advanced)/1e6


def stress(layout):
    shape,credit,scale = physical(layout)
    x = shape("wikidata")
    medians = [r for r in rows("blocks") if r["layout"] == layout and r["corpus"] == "wikidata"]
    # Same total CPU per stage for every call. Out and other share a single residual.
    price = {k:sum(float(r[k]) for r in medians)*v for k,v in scale.items()}
    result = []
    for i in range(10):
        a,direct = read_call(layout,i)
        weights = {k:price[k]/sum(b[k] for b in a) for k in price if k not in ("out","other")}
        weights["out"] = weights["other"] = (price["out"]+price["other"])/sum(
            b["out"]+b["other"] for b in a)
        blocks = [Block(b["scan"]*weights["scan"],sum(b[k]*weights[k] for k in PHASES),
                        b["caller"]*weights["caller"],s.size) for b,s in zip(a,x,strict=True)]
        before = replay(blocks,6,10)
        after = replay([replace(b,work=max(0,b.work-credit.get(j,0))) for j,b in enumerate(blocks)],6,10)
        gain = before["wall"]-after["wall"]
        def ref(name):
            r, = [r for r in rows(name) if r["layout"]==layout and r["corpus"]=="wikidata"
                  and int(r["trial"])==i]
            return r
        assert abs(direct-float(ref("critical")["direct20"])) < 1e-5
        assert abs(gain-float(ref("stress")["packet_gain"])) < 1e-5
        result.append(dict(trial=i, fixed_start_20_ms=direct, packet_ms=gain,
                           span=before["wall"], gate=before["gate"], peak=before["peak"]["bytes"]))
    return result


if __name__ == "__main__":
    out = {k:stress(k) for k in "DJ"}
    Path("sensitivity.json").write_text(json.dumps(out,indent=2)+"\n")
    for k,group in out.items():
        for metric in ("fixed_start_20_ms","packet_ms","span"):
            vals = [v[metric] for v in group]
            print(k,metric,min(vals),median(vals),max(vals))
