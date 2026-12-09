#!/usr/bin/env python3
"""Post-registration check (labelled): does the delivering thread's folding (reading delivered
output) carry the held-count effect? M = share of a block's decode during which the delivering
thread is busy (Taken to its next ReadWait). Within-block fixed effects, all rounds, 9W only."""
import json, math, random, statistics, sys, os, collections
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import attribute as at
import within as wi

def busy(timeline):
    main = next(t for t in timeline if t["name"] == "main")["marks"]
    iv, t0 = [], None
    for t, kind, *_ in main:
        if kind == "Taken":
            t0 = t
        elif kind == "ReadWait" and t0 is not None:
            iv.append((t0, t)); t0 = None
    return iv

def main():
    tl, ptrace, p8a, p8b = sys.argv[1:5]
    ref = at.reference(tl)
    rounds = []
    for tag, arm, wk, rnd, timeline, wall in at.load(ptrace, "pooltrace") + at.load(p8a, "pool8a") + at.load(p8b, "pool8b"):
        blocks = at.worker_blocks(timeline)
        span = {b["block"]: (b["start"], b["end"]) for b in blocks}
        iv = busy(timeline)
        starts = [a for a, _ in iv]
        rows = [r for r in at.features(blocks, ref) if r["ref"] >= at.MIN_REF_NS]
        import bisect
        for r in rows:
            lo, hi = span[r["block"]]
            k = max(0, bisect.bisect_left(starts, lo) - 1)
            s = 0
            while k < len(iv) and iv[k][0] < hi:
                s += max(0, min(iv[k][1], hi) - max(iv[k][0], lo)); k += 1
            r["M"] = s / (hi - lo) if hi > lo else 0.0
            r["y"] = math.log(r["cpu"] / r["ref"]); r["arm"] = arm; r["wk"] = wk; r["rid"] = (tag, arm, rnd)
        rounds.append(rows)
    rep = {}
    flat = [r for rd in rounds for r in rd]
    rep["corr_F_M"] = at.corr([r["F"] for r in flat], [r["M"] for r in flat])
    rep["mean_M"] = statistics.fmean(r["M"] for r in flat)
    for xs in (["M", "A", "H"], ["F", "M", "A", "H"]):
        d = wi.demean(flat, ["y"] + xs, lambda r: (r["block"], r["arm"]))
        beta = at.wls([[r[k + "_d"] for k in xs] for r in d], [r["y_d"] for r in d], [r["ref"] for r in d])
        rng = random.Random(at.SEED); bs = []
        for _ in range(200):
            pick = [rounds[rng.randrange(len(rounds))] for _ in rounds]
            fl = [r for rd in pick for r in rd]
            dd = wi.demean(fl, ["y"] + xs, lambda r: (r["block"], r["arm"]))
            bs.append(at.wls([[r[k + "_d"] for k in xs] for r in dd], [r["y_d"] for r in dd], [r["ref"] for r in dd]))
        rep["FE_" + "+".join(xs)] = {"beta": beta, "lo": [sorted(b[i] for b in bs)[5] for i in range(len(xs))], "hi": [sorted(b[i] for b in bs)[194] for i in range(len(xs))]}
        print(xs, rep["FE_" + "+".join(xs)], file=sys.stderr)
    json.dump(rep, sys.stdout, indent=1); print()

if __name__ == "__main__":
    main()
