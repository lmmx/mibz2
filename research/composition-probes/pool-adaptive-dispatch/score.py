"""Score bench-pool-adaptive-dispatch-i9 by the frozen production rule (README.md).

Usage: python3 score.py BUNDLE_DIR   (the extracted final bundle: plan.json, batch-*.json)

Pairing, statistics and verdict lines are those of #3317's frozen screen
(research/composition-probes/pool-osf-production-dispatch/score.py, itself #3294's), with the
arms and corpora renamed: ratio mibz2-dp-gated-10-8388608 / mibz2-dp-stream, paired by batch
and global round, coop_decoder.geo_ci. text-x8 is primary (text). The verdict lines are PERFORMANCE-POLICY §2 rules 1-4 and §2d, in the
README's order. Cells where the registered dispatch keeps the stream decoder (4 threads; text
and random below the gate) are A/A controls and are scored like every other cell.
"""
import glob
import json
import os
import statistics
import sys

REPO = os.environ.get("REPO", os.path.abspath(os.path.join(os.path.dirname(__file__), "../../..")))
sys.path.insert(0, os.path.join(REPO, "bench"))
import coop_measure as cm  # noqa: E402
import coop_decoder as cd  # noqa: E402

REF, CAND = "mibz2-dp-stream", "mibz2-dp-gated-10-8388608"
PRIMARY = ("wikidata", "text", "text-x8")
EXPECT = {
    "wikidata": "a8830caee5c511a6",
    "text": "fc777964fd9417b8",
    "text-x8": "826eacf18008d332",
    "random": "bb2c86aa2b3fdab2",
}
RECIPE = os.path.join(REPO, "bench/cooperative/bench-pool-adaptive-dispatch-i9.json")


def cells_of(recs):
    cells = {}
    for b, rec in enumerate(recs):
        for s in rec["samples"]:
            name = s["file"].split("/")[-1].replace(".bz2", "")
            cells.setdefault((name, s["threads"]), {}).setdefault((b, s["round"]), {})[s["arm"]] = s
    return cells


def stats(pairs):
    ps = [p for p in pairs.values() if REF in p and CAND in p]
    w = [p[CAND]["wall"] / p[REF]["wall"] for p in ps]
    c = [p[CAND]["cpu"] / p[REF]["cpu"] for p in ps]
    ra = [p[REF]["rss_kb"] / 1024 for p in ps]
    rc = [p[CAND]["rss_kb"] / 1024 for p in ps]
    g, lo, hi = cd.geo_ci(w)
    cg, clo, chi = cd.geo_ci(c)
    return dict(
        n=len(ps), med=statistics.median(w), g=g, lo=lo, hi=hi, cg=cg, clo=clo, chi=chi,
        wins=sum(x < 1 for x in w),
        ref_ms=statistics.median(p[REF]["wall"] for p in ps) * 1000,
        cand_ms=statistics.median(p[CAND]["wall"] for p in ps) * 1000,
        rss_ratio=statistics.median(rc) / statistics.median(ra),
        rss_dmed=statistics.median(rc) - statistics.median(ra),
        rss_dmax=max(rc) - min(ra),
    )


def verdict(out):
    """The README's rule, in order. `out` maps (file, threads) to stats()."""
    prim = {k: v for k, v in out.items() if k[0] in PRIMARY}
    sec = {k: v for k, v in out.items() if k[0] not in PRIMARY}
    gain = lambda v: v["hi"] < 1  # noqa: E731
    loss = lambda v: v["lo"] > 1  # noqa: E731
    notes = []
    if any(loss(v) for v in prim.values()):
        return "BLOCK", notes
    if not any(gain(v) for v in prim.values()):
        return "NOT-ESTABLISHED", notes
    if any(v["g"] > 1.10 for v in sec.values()):
        return "OWNER", notes
    any_prim_loss = any(loss(v) for v in prim.values())
    for (f, t), v in sec.items():
        if 1.05 < v["g"] <= 1.10:
            # the primary gain at that thread count is rule 1's, beyond noise (review 6323285680)
            at_t = [pv for (pf, pt), pv in prim.items() if pt == t and gain(pv)]
            best = max((1 - pv["g"] for pv in at_t), default=0)
            twice = best >= 2 * (v["g"] - 1)
            exc = f == "random" and v["g"] <= 1.06 and bool(at_t) and not any_prim_loss
            if not (twice or exc):
                return "DEFER", notes
            notes.append(f"{f} {t}T secondary loss {v['g']:.4f} accepted ({'2x' if twice else 'random exception'})")
        elif v["g"] > 1:
            notes.append(f"{f} {t}T secondary loss {v['g']:.4f} (<=5%, listed)")
    weigh_mem = [k for k, v in out.items() if v["rss_ratio"] > 1.10]
    for (f, t), v in sorted(prim.items()):
        if gain(v):
            notes.append(
                f"§2d {f} {t}T: conservative wall reduction {1 - v['hi']:.4f} vs conservative CPU increase {v['chi'] - 1:+.4f}"
            )
    for (f, t), v in sorted(out.items()):
        if not gain(v) and v["clo"] > 1:
            notes.append(f"§2d {f} {t}T: CPU up beyond noise ({v['cg']:.4f} [{v['clo']:.4f}, {v['chi']:.4f}]) without a wall gain")
    if weigh_mem:
        return "WEIGH-MEMORY", notes + [f"VmHWM ratio > 1.10 at {sorted(weigh_mem)}"]
    return "SCREEN-PASS", notes


def main(d):
    plan = json.load(open(os.path.join(d, "plan.json")))
    reg = json.load(open(RECIPE))
    if json.dumps(plan, sort_keys=True) != json.dumps(reg, sort_keys=True):
        print("INVALID: plan.json differs from the registered recipe")
        return 2
    recs = [json.load(open(p)) for p in sorted(glob.glob(os.path.join(d, "batch-[0-9]*.json")))]
    if len(recs) != plan["batches"]:
        print(f"INVALID: {len(recs)} of {plan['batches']} batches")
        return 2
    samples = cm.verify_grid(plan, recs)
    print("verify_grid: ok;", len(samples), "runs; effort",
          round(sum(r.get("effort_seconds", 0) for r in recs), 1), "s")
    for rec in recs:
        for s in rec["samples"]:
            name = s["file"].split("/")[-1].replace(".bz2", "")
            if not s["hash"].startswith(EXPECT[name]):
                print(f"INVALID: {name} hash {s['hash']} != {EXPECT[name]}")
                return 2
    out = {k: stats(v) for k, v in cells_of(recs).items()}
    print("| file | threads | wall ratio (median) | geo mean [95%] | wins | wall ms (shipped, candidate) "
          "| CPU ratio geo [95%] | VmHWM ratio (medians); delta MiB (median, max) |")
    print("|---|---|---|---|---|---|---|---|")
    for (f, t), v in sorted(out.items(), key=lambda kv: (kv[0][0], kv[0][1])):
        print(f"| {f} | {t} | {v['med']:.4f} | {v['g']:.4f} [{v['lo']:.4f}, {v['hi']:.4f}] | {v['wins']}/{v['n']} "
              f"| {v['ref_ms']:.1f}, {v['cand_ms']:.1f} | {v['cg']:.4f} [{v['clo']:.4f}, {v['chi']:.4f}] "
              f"| {v['rss_ratio']:.4f}; {v['rss_dmed']:+.1f}, {v['rss_dmax']:+.1f} |")
    v, notes = verdict(out)
    for n in notes:
        print("-", n)
    print("VERDICT:", v)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
