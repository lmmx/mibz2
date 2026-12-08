#!/usr/bin/env python3
"""Post-registration check (labelled): within-block fixed effects. Each block's excess is
compared only with the same block's excess in other rounds, so block content cannot confound
F. Also F and FW together. Same inputs as attribute.py; writes JSON."""
import json, math, random, statistics, sys, os, collections
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import attribute as at

def demean(rows, keys, group):
    g = collections.defaultdict(list)
    for r in rows:
        g[group(r)].append(r)
    out = []
    for rs in g.values():
        if len(rs) < 2:
            continue
        m = {k: statistics.fmean(r[k] for r in rs) for k in keys}
        for r in rs:
            out.append({**r, **{k + "_d": r[k] - m[k] for k in keys}})
    return out

def main():
    tl, ptrace, p8a, p8b = sys.argv[1:5]
    ref = at.reference(tl)
    rounds = []
    for tag, arm, wk, rnd, timeline, wall in at.load(ptrace, "pooltrace") + at.load(p8a, "pool8a") + at.load(p8b, "pool8b"):
        rows = [r for r in at.features(at.worker_blocks(timeline), ref) if r["ref"] >= at.MIN_REF_NS]
        for r in rows:
            r["y"] = math.log(r["cpu"] / r["ref"]); r["arm"] = arm; r["rid"] = (tag, arm, rnd); r["wk"] = wk
        rounds.append(rows)
    rep = {}
    def fitfe(rows, xs, group):
        d = demean(rows, ["y"] + xs, group)
        X = [[r[k + "_d"] for k in xs] for r in d]
        return at.wls(X, [r["y_d"] for r in d], [r["ref"] for r in d]), len(d)
    rng = random.Random(at.SEED)
    for name, xs in (("F", ["F", "A", "H"]), ("F0", ["F0", "A", "H"]), ("F+FW", ["F", "FW", "A", "H"])):
        for scope in ("all", "9W"):
            rs = [rd for rd in rounds if scope == "all" or rd[0]["wk"] == 9]
            flat = [r for rd in rs for r in rd]
            beta, n = fitfe(flat, xs, lambda r: (r["block"], r["arm"]))
            bs = []
            for _ in range(200):
                pick = [rs[rng.randrange(len(rs))] for _ in rs]
                # relabel resampled rounds so duplicates stay distinct observations
                fl = [r for rd in pick for r in rd]
                bs.append(fitfe(fl, xs, lambda r: (r["block"], r["arm"]))[0])
            lo = [sorted(b[i] for b in bs)[5] for i in range(len(xs))]
            hi = [sorted(b[i] for b in bs)[194] for i in range(len(xs))]
            # implied ms over the held-out pool8b rounds for this scope, removing the hold only
            held = [rd for rd in rs if rd[0]["rid"][0] == "pool8b"]
            def dms(bF, k):
                return statistics.median(sum(r["cpu"] * (1 - math.exp(-bF * r[k])) for r in rd) / 1e6 / rd[0]["wk"] for rd in held)
            k0 = xs[0]
            rep[f"FE_{name}_{scope}"] = {"xs": xs, "n": n, "beta": beta, "lo": lo, "hi": hi,
                "delta_ms_pool8b": [dms(beta[0], k0), dms(lo[0], k0), dms(hi[0], k0)]}
            print(name, scope, rep[f"FE_{name}_{scope}"], file=sys.stderr)
    json.dump(rep, sys.stdout, indent=1); print()

if __name__ == "__main__":
    main()
