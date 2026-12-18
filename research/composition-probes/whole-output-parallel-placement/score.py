"""Score bench-whole-output-placement-i9 by the frozen production rule (README.md, Registration).

Usage: python3 score.py BUNDLE_DIR   (the extracted final bundle: plan.json, batch-*.json)

Pairing and statistics are #3294's screen's (research/composition-probes/whole-output-first-
touch-production/score.py): ratio candidate / reference paired by batch and global round,
coop_decoder.geo_ci 95% intervals. Candidate `mibz2-whole` (this change's decode_parallel),
reference `mibz2-whole-firsttouch` (#3294's assembly, verbatim, in the same ab build).

Two boundaries, both scored: `api` (ab's api_s span: the public decode_parallel call's return,
every production cost inside it) is the primary measure; `wall` (the file read, the call and a
hash of every output byte, ab's region) is scored too, so a loss outside the API boundary is
never hidden. Rule 2 is the shared workload-weighted definition, bench/primary_tradeoff.assess.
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
import primary_tradeoff as pt  # noqa: E402

REF, CAND = "mibz2-whole-firsttouch", "mibz2-whole"
PRIMARY = ("wikidata", "text")
EXPECT = {"wikidata": "a8830caee5c511a6", "text": "fc777964fd9417b8", "random": "bb2c86aa2b3fdab2"}
RECIPE = os.path.join(REPO, "bench/cooperative/bench-whole-output-placement-i9.json")
MEASURES = ("api", "wall")


def cells_of(recs):
    cells = {}
    for b, rec in enumerate(recs):
        for s in rec["samples"]:
            name = s["file"].split("/")[-1].replace(".bz2", "")
            cells.setdefault((name, s["threads"]), {}).setdefault((b, s["round"]), {})[s["arm"]] = s
    return cells


def value(s, measure):
    return s["api_s"] if measure == "api" else s["wall"]


def stats(pairs):
    ps = [p for p in pairs.values() if REF in p and CAND in p]
    out = dict(n=len(ps))
    for m in MEASURES:
        r = [value(p[CAND], m) / value(p[REF], m) for p in ps]
        g, lo, hi = cd.geo_ci(r)
        out[m] = dict(
            med=statistics.median(r), g=g, lo=lo, hi=hi, wins=sum(x < 1 for x in r),
            ref_ms=statistics.median(value(p[REF], m) for p in ps) * 1000,
            cand_ms=statistics.median(value(p[CAND], m) for p in ps) * 1000,
        )
    c = [p[CAND]["cpu"] / p[REF]["cpu"] for p in ps]
    out["cg"], out["clo"], out["chi"] = cd.geo_ci(c)
    ra = [p[REF]["rss_kb"] / 1024 for p in ps]
    rc = [p[CAND]["rss_kb"] / 1024 for p in ps]
    out["rss_ratio"] = statistics.median(rc) / statistics.median(ra)
    out["rss_dmed"] = statistics.median(rc) - statistics.median(ra)
    out["rss_dmax"] = max(rc) - min(ra)
    return out


def verdict(out):
    """The README's rule, in order. `out` maps (file, threads) to stats()."""
    prim = {k: v for k, v in out.items() if k[0] in PRIMARY}
    sec = {k: v for k, v in out.items() if k[0] not in PRIMARY}
    gain = lambda v, m="api": v[m]["hi"] < 1  # noqa: E731
    loss = lambda v, m="api": v[m]["lo"] > 1  # noqa: E731
    notes = []
    # rule 1: a primary gain beyond noise at the API boundary
    if not any(gain(v) for v in prim.values()):
        return "NOT-ESTABLISHED", notes
    # rule 2, workload-weighted, at both boundaries
    for m in MEASURES:
        cells = [dict(corpus=f, threads=t, point=v[m]["g"], lo=v[m]["lo"], hi=v[m]["hi"]) for (f, t), v in prim.items()]
        status, lines = pt.assess(cells)
        notes += [f"rule 2 ({m}): {status}"] + [f"  {x}" for x in lines]
        if status == "owner":
            return "OWNER", notes
    # rule 3: bounded secondary losses (API boundary; wall listed)
    any_prim_loss = any(loss(v) for v in prim.values())
    for (f, t), v in sorted(sec.items()):
        g = v["api"]["g"]
        if g > 1.10:
            return "OWNER", notes + [f"{f} {t}T secondary loss {g:.4f} > 1.10"]
        if 1.05 < g <= 1.10:
            at_t = [pv for (pf, pt_), pv in prim.items() if pt_ == t and gain(pv)]
            best = max((1 - pv["api"]["g"] for pv in at_t), default=0)
            twice = best >= 2 * (g - 1)
            exc = f == "random" and g <= 1.06 and bool(at_t) and not any_prim_loss
            if not (twice or exc):
                return "DEFER", notes + [f"{f} {t}T secondary loss {g:.4f} not covered"]
            notes.append(f"{f} {t}T secondary loss {g:.4f} accepted ({'2x' if twice else 'random exception'})")
        elif g > 1:
            notes.append(f"{f} {t}T secondary loss {g:.4f} (<=5%, listed)")
    # §2d: CPU weighed, reported
    for (f, t), v in sorted(out.items()):
        if gain(v):
            notes.append(f"§2d {f} {t}T: conservative API reduction {1 - v['api']['hi']:.4f} vs conservative CPU increase {v['chi'] - 1:+.4f}")
        elif v["clo"] > 1:
            notes.append(f"§2d {f} {t}T: CPU up beyond noise ({v['cg']:.4f} [{v['clo']:.4f}, {v['chi']:.4f}]) without an API gain")
    # rule 4: memory weighed; growth > 10% accepted by rule with a substantial primary gain and
    # at most 64 MiB absolute (the allocation is bounded by construction: README)
    grown = {k: v for k, v in out.items() if v["rss_ratio"] > 1.10}
    if grown:
        substantial = any(gain(v) and v["api"]["g"] <= 0.95 for v in prim.values())
        worst = max(v["rss_dmax"] for v in grown.values())
        line = f"VmHWM ratio > 1.10 at {sorted(grown)}; largest growth {worst:+.1f} MiB"
        if substantial and worst <= 64:
            notes.append(line + ": accepted by rule 4")
        else:
            return "WEIGH-MEMORY", notes + [line]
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
            if not isinstance(s.get("api_s"), (int, float)) or s["api_s"] <= 0:
                print(f"INVALID: {name} {s['arm']} {s['threads']}T round {s['round']}: no api_s span")
                return 2
    out = {k: stats(v) for k, v in cells_of(recs).items()}
    print("| file | threads | API ratio geo [95%] | wins | API ms (ref, cand) | API GB/s (cand) "
          "| wall ratio geo [95%] | wall ms (ref, cand) | CPU ratio geo [95%] | VmHWM ratio; delta MiB (median, max) |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    for (f, t), v in sorted(out.items()):
        a, w = v["api"], v["wall"]
        print(f"| {f} | {t} | {a['g']:.4f} [{a['lo']:.4f}, {a['hi']:.4f}] | {a['wins']}/{v['n']} "
              f"| {a['ref_ms']:.1f}, {a['cand_ms']:.1f} | {{gbps}} "
              f"| {w['g']:.4f} [{w['lo']:.4f}, {w['hi']:.4f}] | {w['ref_ms']:.1f}, {w['cand_ms']:.1f} "
              f"| {v['cg']:.4f} [{v['clo']:.4f}, {v['chi']:.4f}] "
              f"| {v['rss_ratio']:.4f}; {v['rss_dmed']:+.1f}, {v['rss_dmax']:+.1f} |".replace(
                  "{gbps}", f"{OUT_BYTES.get(f, 0) / (a['cand_ms'] / 1000) / 1e9:.2f}" if f in OUT_BYTES else "-"))
    v, notes = verdict(out)
    for n in notes:
        print("-", n)
    print("VERDICT:", v)
    return 0


# decoded bytes per corpus, for throughput (Wikidata from bench/wikidata.json)
OUT_BYTES = {"wikidata": 209700196}

if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
