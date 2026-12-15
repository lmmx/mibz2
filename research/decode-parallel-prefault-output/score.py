"""Score a whole-output-prefault bundle: verify_grid, then paired ratios by the frozen rule."""
import json, statistics, sys, glob, os
sys.path.insert(0, os.path.join(os.environ.get("REPO", "/home/user/mibz2"), "bench"))
import coop_measure as cm
import coop_decoder as cd

d = sys.argv[1]
plan = json.load(open(os.path.join(d, "plan.json")))
recs = [json.load(open(p)) for p in sorted(glob.glob(os.path.join(d, "batch-[0-9]*.json")))]
samples = cm.verify_grid(plan, recs)
print("verify_grid: ok;", len(samples), "runs; effort",
      round(sum(r.get("effort_seconds", 0) for r in recs), 1), "s")
hashes = {}
for b, rec in enumerate(recs):
    for s in rec["samples"]:
        hashes.setdefault(s["file"], set()).add(s["hash"])
print("hashes:", {k.split("/")[-1]: sorted(v) for k, v in hashes.items()})
REF, CAND = "mibz2-whole-append", "mibz2-whole"
cells = {}
for b, rec in enumerate(recs):
    for s in rec["samples"]:
        cells.setdefault((s["file"], s["threads"]), {}).setdefault((b, s["round"]), {})[s["arm"]] = s
out = {}
print("| file | threads | wall ratio (median) | geo mean [95%] | wins | wall ms (append, whole) | CPU ratio geo [95%] | VmHWM delta MiB (median, max) |")
print("|---|---|---|---|---|---|---|---|")
for (f, t), pairs in sorted(cells.items(), key=lambda kv: (kv[0][0], -kv[0][1])):
    ps = [p for p in pairs.values() if REF in p and CAND in p]
    w = [p[CAND]["wall"] / p[REF]["wall"] for p in ps]
    c = [p[CAND]["cpu"] / p[REF]["cpu"] for p in ps]
    ra_k = [p[REF]["rss_kb"] / 1024 for p in ps]; rc_k = [p[CAND]["rss_kb"] / 1024 for p in ps]
    dmed_, dmax_ = statistics.median(rc_k) - statistics.median(ra_k), max(rc_k) - min(ra_k)
    g, lo, hi = cd.geo_ci(w)
    cg, clo, chi = cd.geo_ci(c)
    wins = sum(x < 1 for x in w)
    ra = statistics.median(p[REF]["wall"] for p in ps) * 1000
    rc = statistics.median(p[CAND]["wall"] for p in ps) * 1000
    name = f.split("/")[-1].replace(".bz2", "")
    out[(name, t)] = dict(med=statistics.median(w), g=g, lo=lo, hi=hi, cg=cg, dmed=dmed_, dmax=dmax_)
    print(f"| {name} | {t} | {statistics.median(w):.4f} | {g:.4f} [{lo:.4f}, {hi:.4f}] | {wins}/{len(w)} | {ra:.1f}, {rc:.1f} | {cg:.4f} [{clo:.4f}, {chi:.4f}] | {dmed_:+.1f}, {dmax_:+.1f} |")
W10, W4 = out[("wikidata", 10)], out[("wikidata", 4)]
stop = W10["med"] > 0.98
checks = {
    "W10 median<=0.98 and hi<1": W10["med"] <= 0.98 and W10["hi"] < 1,
    "W4 lo<=1": W4["lo"] <= 1,
    "CPU geo<=1.02 W10": W10["cg"] <= 1.02,
    "CPU geo<=1.02 W4": W4["cg"] <= 1.02,
    "VmHWM<=+48 MiB all cells": all(v["dmax"] <= 48 for v in out.values()),
    "guards wall point<=1.05": all(v["g"] <= 1.05 for k, v in out.items() if k[0] != "wikidata"),
}
for k, v in checks.items():
    print(("PASS " if v else "FAIL ") + k)
print("VERDICT:", "STOP" if stop else ("PASS" if all(checks.values()) else "RESCUE SPENT (short of PASS)"))
