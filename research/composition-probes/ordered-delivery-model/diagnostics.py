"""Readbacks only. Do not use target trace replay as a forecast."""
import csv
from dataclasses import replace
import json
from pathlib import Path
from statistics import median

from collect import ARMS, CELLS, dose_ns
from events import load
from model import replay
from predict import interval
from score import paired


def write(name, rows):
    with open(name+".tsv","w") as file:
        writer = csv.DictWriter(file,fieldnames=list(rows[0]),delimiter="\t",lineterminator="\n")
        writer.writeheader()
        for row in rows:
            writer.writerow({k:round(v,6) if isinstance(v,float) else v for k,v in row.items()})


def diagnostic(split):
    _, timing, traces = load(split)
    details, summaries, effects = [], [], []
    for (f,w,arm,i),(blocks,feed,m) in traces.items():
        fit = replay(blocks,w,4,slots=w if arm=="narrow" else 4*w,feed=feed,fixed=m["fixed"])
        span = fit["wall"]-m["fixed"]
        totals = fit["integral"]
        details.append(dict(file=f,w=w,arm=arm,rep=i,**m,
            scan_service=sum(b.scan for b in blocks),work_service=sum(b.work for b in blocks),
            consumer_service=sum(b.call for b in blocks),
            replay_wall=fit["wall"], replay_hol=totals["hol"], replay_head=totals["head"],
            replay_peak=fit["peak"]["bytes"], replay_jobs=totals["queued"]/span,
            replay_window=totals["window"]/span, replay_ready=totals["ready"]/span,
            replay_worker_runq=totals["worker_runnable"], replay_idle=totals["idle"],
            replay_gate=fit["gate"], replay_slots=totals["slot"],replay_bytes=totals["byte"]))
        if arm == "control":
            row = dict(file=f,w=w,rep=i)
            for stage in ("scan","work","call"):
                new = [replace(b,**{stage:.8*getattr(b,stage)}) for b in blocks]
                row[stage+"_20_ms"] = fit["wall"]-replay(new,w,4,feed=feed,fixed=m["fixed"])["wall"]
            for width in (1,2,8):
                row[f"slots_{width}w_ms"] = fit["wall"]-replay(
                    blocks,w,4,slots=width*w,feed=feed,fixed=m["fixed"])["wall"]
            effects.append(row)
    for f,w in CELLS[split]:
        def series(a,k="wall"):
            return [timing[f,w,a,i][k]/1e6 for i in range(7)]
        for a in ("stock", *ARMS):
            t = series(a)
            traced = [d["wall"] for d in details if d["file"]==f and d["w"]==w and d["arm"]==a]
            paid = [sum(timing[f,w,a,i]["dose"])/1e6 for i in range(7)] if a!="stock" else [0]
            summaries.append(dict(file=f,w=w,arm=a,wall=median(t),min=min(t),max=max(t),
                                  last=median(series(a,"last")),eof=median(series(a,"eof")),
                                  traced=median(traced) if traced else "",
                                  over_stock=median(paired(t,series("stock"))),
                                  requested=sum(dose_ns(a,timing[f,w,a,0]["reads"]))/1e6,
                                  paid=median(paid)))
    write(split+"-traces",details)
    write(split+"-arms",summaries)
    write(split+"-sensitivity",effects)
    return details,summaries


def report():
    results = json.loads(Path("test-scores.json").read_text())
    forecast = json.loads(Path("forecast.json").read_text())
    paired_rows = []
    for r in results["changes"]:
        cell, ref, alt = r["cell"],r["ref"],r["alt"]
        lo,hi = r["interval"]
        a,b = forecast[cell][alt]["ratio_ranges"][ref]
        paired_rows.append(dict(cell=cell,ref=ref,alt=alt,observed=r["observed"],
                                low=lo,high=hi, resolved=r["resolved"], **r["predicted"],
                                draw_low=a,draw_high=b,correct=r["hits"]["overlap"]))
    write("contrasts",paired_rows)


if __name__ == "__main__":
    for split in ("train","test"):
        diagnostic(split)
    report()
