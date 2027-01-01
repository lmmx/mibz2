#!/usr/bin/env python3
"""Inspect an ordered stream counterfactual without fitting or calling the decoder."""
import argparse
from dataclasses import replace
import json
from pathlib import Path

from events import load
from history import PHASES, physical, rows, stock
from model import replay


def compare(args):
    if args.input in ("D","J"):
        shape, credit, scale = physical(args.input)
        blocks = shape("wikidata")
        w, cores, feed = 6, 10, []
        fixed = stock(args.input,"wikidata") - replay(blocks,w,cores)["wall"]
        if args.phase:
            original = [b for b in rows("blocks") if b["layout"] == args.input
                        and b["corpus"] == "wikidata"]
            credit = {i: float(b[args.phase])*scale[args.phase]*args.remove
                      for i,b in enumerate(original)}
    else:
        split = "train" if args.input in ("early","c01") else "test"
        w, cores = args.recorded_workers, 4
        _,_,traces = load(split)
        key = args.input,w,"control",args.rep
        if key not in traces:
            raise ValueError(f"unrecorded trace {key}")
        blocks,feed,meta = traces[key]
        fixed = meta["fixed"]
        if args.packet or args.phase:
            raise ValueError("phase prices are only available for D and J")
    alt = []
    for i,b in enumerate(blocks):
        subtract = credit.get(i,0) if args.packet or args.phase else 0
        alt.append(replace(b, scan=b.scan*args.scan, work=max(0,b.work-subtract)*args.work,
                           call=b.call*args.call))
    before = replay(blocks,w,cores,feed=feed,fixed=fixed,detail=True)
    new_w = w if args.workers is None else args.workers
    after = replay(alt,new_w,cores if args.cores is None else args.cores,slots=args.slots,
                   cap=int(args.cap_mib*2**20),feed=feed,fixed=fixed,detail=True)
    description = []
    if args.packet:
        description.append("#4232 packet credit")
    if args.phase:
        description.append(f"{args.phase} −{args.remove:.0%}")
    for key in ("scan", "work", "call"):
        factor = getattr(args, key)
        if factor != 1:
            description.append(f"{key} ×{factor:g}")
    if new_w != w:
        description.append(f"{new_w} workers")
    if args.cores is not None:
        description.append(f"{args.cores} cores")
    if args.slots is not None:
        description.append(f"{args.slots} slots")
    if args.cap_mib != 12:
        description.append(f"gate {args.cap_mib:g} MiB")
    return dict(source=args.input,change=", ".join(description) or "control",
                fixed=fixed,baseline=before,alternative=after,
                gain_ms=before["wall"]-after["wall"],ratio=after["wall"]/before["wall"])


def timeline(result, path):
    """Self-contained interactive timeline of the two simulated schedules."""
    data = json.dumps(result, separators=(",",":"))
    path.write_text(Path("timeline.html.in").read_text().replace("MODEL_DATA",data))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("input",choices=["D","J","early","c01","c03","c07"])
    p.add_argument("--recorded-workers",type=int,help="VM trace source worker count")
    p.add_argument("--rep",type=int,default=0,help="control repeat (0 only for held-out traces)")
    for key in ("scan","work","call"):
        p.add_argument("--"+key,type=float,default=1,help="multiply this CPU demand (default 1)")
    p.add_argument("--workers",type=int,help="change decoder count")
    p.add_argument("--cores",type=int,help="change CPU capacity")
    p.add_argument("--slots",type=int,help="change window, default 4 per worker")
    p.add_argument("--cap-mib",type=float,default=12,help="ready MiB gate")
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--packet",action="store_true",help="apply #4232 credit before scaling")
    mode.add_argument("--phase",choices=PHASES,help="reduce one historical worker phase")
    p.add_argument("--remove",type=float,default=.2,help="fraction to remove with --phase")
    p.add_argument("--events",action="store_true",help="emit per-block timeline and chain")
    p.add_argument("--html",type=Path,help="write an interactive inspection file")
    args = p.parse_args()
    if not 0 <= args.remove <= 1:
        p.error("fraction must be in [0,1]")
    try:
        result = compare(args)
    except ValueError as e:
        p.error(str(e))
    if args.html:
        timeline(result,args.html)
    for k in ("baseline","alternative"):
        r = result[k]
        if not args.events:
            del r["events"],r["chain"]
    print(json.dumps(result,indent=2))


if __name__ == "__main__":
    main()
