"""Numerical freeze. Only shapes.json and train.jsonl.gz are opened here."""
from dataclasses import replace
import json
import math
from pathlib import Path
import random
from statistics import median

from collect import ARMS, CELLS, CONTRASTS, dose_ns
from events import CHUNK_BITS, load
from fixtures import TRAIN
from model import Block, baselines, change, replay


def interval(xs):
    vals = sorted(xs)
    return [vals[round((len(vals)-1)*p)] for p in (.025, .975)]


def calibrate(timings, traces):
    """One global clock correction from zero-dose training only, same protocol for all models."""
    factors = []
    doses = {a: [] for a in ARMS}
    for f,w in CELLS["train"]:
        observed = median(timings[f,w,"control",i]["wall"]/1e6 for i in range(7))
        source = [traces[f,w,"control",r] for r in range(12)]
        costs = [run(b,w,feed,m["fixed"],"control") for b,feed,m in source]
        factors.append({k: observed / median(c[k] for c in costs) for k in costs[0]})
        for a in ARMS:
            for i in range(7):
                row = timings[f,w,a,i]
                paid = dose_ns(a, row["reads"])
                doses[a].append([v / t if t else 1 for v,t in zip(row["dose"], paid)])
    return ({k: median(f[k] for f in factors) for k in factors[0]},
            {a: [median(x) for x in zip(*v)] for a,v in doses.items()})


def run(b, w, feed, fixed, arm):
    slots = w if arm == "narrow" else w * 4
    result = replay(b, w, 4, slots=slots, feed=feed, fixed=fixed)
    return dict(overlap=result["wall"], **baselines(b, w, 4, feed, fixed))


def transfer(shapes, traces, target, w, rng):
    """Draw whole measured calls, then jointly transplant same-block stage triples.

    Size matching uses no timing of the destination. Preserve cold-worker starts
    and terminal block order. Clamp to nearest training count outside 2..4.
    """
    counts = (2,) if w <= 2 else (4,) if w >= 4 else (2, 4)
    count = rng.choice(counts)
    source = {f: traces[f,count,"control",rng.randrange(12)] for f in TRAIN}
    candidates = []
    for f in TRAIN:
        for j,(lo,hi,size) in enumerate(shapes[f]["blocks"]):
            candidates.append((math.log(hi-lo), math.log1p(size), j < count, f, j))
    blocks = []
    for i,(lo,hi,size) in enumerate(shapes[target]["blocks"]):
        x, y = math.log(hi-lo), math.log1p(size)
        def distance(p):
            return abs(p[0]-x) + abs(p[1]-y) + (p[2] != (i < w))
        _,_,_,f,j = rng.choice(sorted(candidates, key=distance)[:5])
        blocks.append(replace(source[f][0][j], size=size, chunk=(hi-1)//CHUNK_BITS+1))
    # All files fit two chunks. Transfer whole feeder and lifecycle measurements.
    _, feed, meta = source[rng.choice(TRAIN)]
    return blocks, feed, meta["fixed"]


def paid(blocks, arm, scale):
    demanded = change(blocks, arm)
    return [Block(*(x + k*(y-x) for x,y,k in
                    zip((b.scan,b.work,b.call), (d.scan,d.work,d.call), scale)),
                  b.size, b.chunk) for b,d in zip(blocks,demanded)]


def forecast(draws=151):
    shapes, timing, traces = load("train")
    factors, doses = calibrate(timing, traces)
    rng = random.Random(4242)
    out = {}
    for f,w in CELLS["test"]:
        values = {a: [] for a in ARMS}
        for _ in range(draws):
            b, feed, fixed = transfer(shapes,traces,f,w,rng)
            for a in ARMS:
                v = run(paid(b,a,doses[a]), w, feed, fixed, a)
                values[a].append({k: cost * factors[k] for k,cost in v.items()})
        cell = {}
        for a, samples in values.items():
            row = {k: median(s[k] for s in samples) for k in factors}
            row["unchanged"] = median(s["overlap"] for s in values["control"])
            row["range"] = interval(s["overlap"] for s in samples)
            row["ratio_ranges"] = {
                ref: interval(s["overlap"]/t["overlap"] for s,t in zip(samples,values[ref]))
                for ref,alt in CONTRASTS if alt == a}
            cell[a] = row
        out[f"{f}-{w}"] = cell
    return out, dict(factors=factors, doses=doses, draws=draws)


if __name__ == "__main__":
    predictions, fit = forecast()
    for name,data in [("forecast",predictions), ("fit",fit)]:
        path = Path(name + ".json")
        content = json.dumps(data, sort_keys=True, indent=2) + "\n"
        if path.exists():
            assert path.read_text() == content, "changed forecast"
        else:
            path.write_text(content)
