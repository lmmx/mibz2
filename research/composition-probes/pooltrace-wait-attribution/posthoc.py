#!/usr/bin/env python3
"""Post-registration robustness checks (labelled as such): reverse causality from a slow
head-of-line block, and F measured at decode start. Same inputs as attribute.py."""
import json, math, random, statistics, sys
sys.path.insert(0, __import__("os").path.dirname(__file__))
import attribute as at

BOOT = 400

def fit(rounds, fkey, rng):
    rows = [r for rd in rounds for r in rd[1]]
    X = [[1.0, r[fkey], r["A"], r["H"]] for r in rows]
    y = [math.log(r["cpu"] / r["ref"]) for r in rows]
    w = [r["ref"] for r in rows]
    beta = at.wls(X, y, w)
    bs = []
    for _ in range(BOOT):
        pick = [rounds[rng.randrange(len(rounds))] for _ in rounds]
        rr = [r for rd in pick for r in rd[1]]
        bs.append(at.wls([[1.0, r[fkey], r["A"], r["H"]] for r in rr], [math.log(r["cpu"] / r["ref"]) for r in rr], [r["ref"] for r in rr]))
    lo = [sorted(b[i] for b in bs)[int(0.025 * BOOT)] for i in range(4)]
    hi = [sorted(b[i] for b in bs)[int(0.975 * BOOT) - 1] for i in range(4)]
    return beta, lo, hi, len(rows)

def delta(rounds, bF, fkey):
    return statistics.median(sum(r["cpu"] * (1 - math.exp(-bF * r[fkey])) for r in rows) / 1e6 / wk for wk, rows in rounds)

def main():
    tl, ptrace, p8a, p8b = sys.argv[1:5]
    ref = at.reference(tl)
    def build(raw):
        out = []
        for tag, arm, wk, rnd, timeline, wall in raw:
            rows = [r for r in at.features(at.worker_blocks(timeline), ref) if r["ref"] >= at.MIN_REF_NS]
            out.append((wk, rows, tag, arm))
        return out
    fit_r = build(at.load(ptrace, "pooltrace") + at.load(p8a, "pool8a"))
    held_r = build(at.load(p8b, "pool8b"))
    rng = random.Random(at.SEED)
    allrows = [r for rd in fit_r for r in rd[1]]
    hols = [r["hol"] for r in allrows]
    rep = {"hol_share_blocks_any": sum(h > 0 for h in hols) / len(hols), "hol_mean_frac": statistics.fmean(hols)}
    # mean excess on HOL vs non-HOL blocks
    def ex(rows):
        return sum(r["cpu"] for r in rows) / sum(r["ref"] for r in rows)
    rep["excess_hol"] = ex([r for r in allrows if r["hol"] > 0])
    rep["excess_nonhol"] = ex([r for r in allrows if r["hol"] == 0])
    variants = {
        "F_all": (fit_r, held_r, "F"),
        "F_nonhol": ([(w, [r for r in rows if r["hol"] == 0]) + tuple(rest) for (w, rows, *rest) in fit_r], [(w, [r for r in rows if r["hol"] == 0]) + tuple(rest) for (w, rows, *rest) in held_r], "F"),
        "F0_all": (fit_r, held_r, "F0"),
        "F0_nonhol": ([(w, [r for r in rows if r["hol"] == 0]) + tuple(rest) for (w, rows, *rest) in fit_r], [(w, [r for r in rows if r["hol"] == 0]) + tuple(rest) for (w, rows, *rest) in held_r], "F0"),
        "FW_nonhol": ([(w, [r for r in rows if r["hol"] == 0]) + tuple(rest) for (w, rows, *rest) in fit_r], [(w, [r for r in rows if r["hol"] == 0]) + tuple(rest) for (w, rows, *rest) in held_r], "FW"),
    }
    for name, (fr, hr, fkey) in variants.items():
        beta, lo, hi, n = fit(fr, fkey, rng)
        # delta always applied over ALL held-out blocks (removal of hold affects every block)
        hall = [(w, rows) for (w, rows, *_ ) in held_r]
        rep[name] = {"n": n, "beta[c,F,A,H]": beta, "lo": lo, "hi": hi,
                     "heldout_delta_ms_all_blocks": [delta(hall, beta[1], fkey), delta(hall, lo[1], fkey), delta(hall, hi[1], fkey)]}
    # within-arm (9W only, pooltrace+pool8a) to remove the 8-vs-9 contrast
    nine = [rd for rd in fit_r if rd[0] == 9]
    beta, lo, hi, n = fit([(w, [r for r in rows if r["hol"] == 0]) + tuple(rest) for (w, rows, *rest) in nine], "F0", rng)
    rep["F0_nonhol_9W_only"] = {"n": n, "beta": beta, "lo": lo, "hi": hi}
    json.dump(rep, sys.stdout, indent=1); print()

if __name__ == "__main__":
    main()
