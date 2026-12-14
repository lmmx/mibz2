"""Score bench-release-0526-decode-parallel-i9 by its frozen rule (README.md).

Usage: python3 score.py BUNDLE_DIR   (the extracted final bundle: plan.json, batch-*.json)

Pairing and statistics are #3294's (whole-output-first-touch-production/score.py): paired by
batch and global round, coop_decoder.geo_ci. Three comparisons from one run:
  RELEASE   mibz2-dp-pool-from-10 / mibz2-whole-append, every cell: the composed production
            decode_parallel against 0.5.25's shipped body (PERFORMANCE-POLICY §2 rules 2-4).
  CONTROL   mibz2-dp-pool-from-10 / mibz2-dp-stream below 10 threads: the same code (A/A).
  DISPATCH  mibz2-dp-pool-from-10 / mibz2-dp-stream from 10 threads: the pool against the
            stream path with first-touch (the incremental §5c reading of the dispatch line).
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

REF, CAND, STREAM = "mibz2-whole-append", "mibz2-dp-pool-from-10", "mibz2-dp-stream"
FROM = 10
PRIMARY = ("wikidata", "text")
EXPECT = {"wikidata": "a8830caee5c511a6", "text": "fc777964fd9417b8", "random": "bb2c86aa2b3fdab2"}
RECIPE = os.path.join(REPO, "bench/cooperative/bench-release-0526-decode-parallel-i9.json")
SUBSTANTIAL, RSS_REPORT, RSS_MIB = 0.95, 1.10, 64.0  # PERFORMANCE-POLICY §2 rule 4 (14 Dec 2026)


def cells_of(recs):
    cells = {}
    for b, rec in enumerate(recs):
        for s in rec["samples"]:
            name = s["file"].split("/")[-1].replace(".bz2", "")
            cells.setdefault((name, s["threads"]), {}).setdefault((b, s["round"]), {})[s["arm"]] = s
    return cells


def stats(pairs, ref, cand):
    ps = [p for p in pairs.values() if ref in p and cand in p]
    w = [p[cand]["wall"] / p[ref]["wall"] for p in ps]
    c = [p[cand]["cpu"] / p[ref]["cpu"] for p in ps]
    ra = [p[ref]["rss_kb"] / 1024 for p in ps]
    rc = [p[cand]["rss_kb"] / 1024 for p in ps]
    g, lo, hi = cd.geo_ci(w)
    cg, clo, chi = cd.geo_ci(c)
    return dict(
        n=len(ps), med=statistics.median(w), g=g, lo=lo, hi=hi, cg=cg, clo=clo, chi=chi,
        wins=sum(x < 1 for x in w),
        ref_ms=statistics.median(p[ref]["wall"] for p in ps) * 1000,
        cand_ms=statistics.median(p[cand]["wall"] for p in ps) * 1000,
        rss_ratio=statistics.median(rc) / statistics.median(ra),
        rss_dmed=statistics.median(rc) - statistics.median(ra),
    )


def release_verdict(out):
    """§3.5's rule for decode_parallel: no primary loss beyond noise at any cell (a gain is not
    required), rule 3 on secondaries, rule 4 as amended. `out` maps (file, threads) to stats()."""
    prim = {k: v for k, v in out.items() if k[0] in PRIMARY}
    sec = {k: v for k, v in out.items() if k[0] not in PRIMARY}
    gain = lambda v: v["hi"] < 1  # noqa: E731
    loss = lambda v: v["lo"] > 1  # noqa: E731
    notes = []
    blocked = [k for k, v in prim.items() if loss(v)]
    if blocked:
        return "FAIL", [f"primary wall regression beyond noise at {sorted(blocked)}"]
    for (f, t), v in sorted(sec.items()):
        if v["g"] > 1.10:
            return "FAIL", [f"{f} {t}T secondary loss {v['g']:.4f} > 10% (owner-reserved)"]
        if 1.05 < v["g"] <= 1.10:
            at_t = [pv for (pf, pt), pv in prim.items() if pt == t and gain(pv)]
            best = max((1 - pv["g"] for pv in at_t), default=0)
            exc = f == "random" and v["g"] <= 1.06 and bool(at_t)
            if not (best >= 2 * (v["g"] - 1) or exc):
                return "FAIL", [f"{f} {t}T secondary loss {v['g']:.4f} without a 2x primary gain at {t}T"]
            notes.append(f"{f} {t}T secondary loss {v['g']:.4f} accepted")
        elif v["g"] > 1:
            notes.append(f"{f} {t}T secondary loss {v['g']:.4f} (<=5%, listed)")
    substantial = [k for k, v in prim.items() if gain(v) and v["g"] <= SUBSTANTIAL]
    for (f, t), v in sorted(out.items()):
        if v["rss_ratio"] > RSS_REPORT:
            if v["rss_dmed"] > RSS_MIB or not substantial:
                return "WEIGH", notes + [
                    f"{f} {t}T peak RSS {v['rss_ratio']:.4f} ({v['rss_dmed']:+.1f} MiB) outside rule 4's "
                    "accepted-by-rule envelope: the release holder's recorded weighing before publication, "
                    "not a revert (review 6328519146)"]
            notes.append(f"{f} {t}T peak RSS {v['rss_ratio']:.4f} ({v['rss_dmed']:+.1f} MiB), accepted by rule 4")
    for (f, t), v in sorted(prim.items()):
        if gain(v) and v["chi"] > 1:
            notes.append(f"§2d {f} {t}T: wall reduction {1 - v['hi']:.4f} vs CPU increase {v['chi'] - 1:+.4f}")
    return "PASS", notes


def dispatch_verdict(out):
    """The dispatch line (README): from 10 threads the pool against stream-with-first-touch."""
    worse = [k for k, v in out.items() if k[0] in PRIMARY and k[1] >= FROM and v["lo"] > 1]
    if worse:
        return "NARROW", [f"the stream path with first-touch is faster beyond noise at {sorted(worse)}"]
    return "HOLDS", []


def control_note(out):
    off = [k for k, v in out.items() if k[1] < FROM and not (v["lo"] <= 1 <= v["hi"])]
    return f"A/A control below {FROM} threads excludes parity at {sorted(off)}" if off else \
        f"A/A control below {FROM} threads spans parity at every cell"


def table(title, out):
    print(f"\n{title}\n")
    print("| file | threads | wall ratio (median) | geo mean [95%] | wins | wall ms (ref, cand) "
          "| CPU ratio geo [95%] | VmHWM ratio; delta MiB |")
    print("|---|---|---|---|---|---|---|---|")
    for (f, t), v in sorted(out.items()):
        print(f"| {f} | {t} | {v['med']:.4f} | {v['g']:.4f} [{v['lo']:.4f}, {v['hi']:.4f}] | {v['wins']}/{v['n']} "
              f"| {v['ref_ms']:.1f}, {v['cand_ms']:.1f} | {v['cg']:.4f} [{v['clo']:.4f}, {v['chi']:.4f}] "
              f"| {v['rss_ratio']:.4f}; {v['rss_dmed']:+.1f} |")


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
    print("verify_grid: ok;", len(samples), "runs")
    for rec in recs:
        for s in rec["samples"]:
            name = s["file"].split("/")[-1].replace(".bz2", "")
            if not s["hash"].startswith(EXPECT[name]):
                print(f"INVALID: {name} hash {s['hash']} != {EXPECT[name]}")
                return 2
    cells = cells_of(recs)
    rel = {k: stats(v, REF, CAND) for k, v in cells.items()}
    vs = {k: stats(v, STREAM, CAND) for k, v in cells.items()}
    table(f"RELEASE: {CAND} / {REF}", rel)
    table(f"CONTROL and DISPATCH: {CAND} / {STREAM}", vs)
    print("\n-", control_note(vs))
    dv, dnotes = dispatch_verdict(vs)
    for n in dnotes:
        print("-", n)
    print("DISPATCH:", dv)
    rv, notes = release_verdict(rel)
    for n in notes:
        print("-", n)
    print("VERDICT:", rv)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
