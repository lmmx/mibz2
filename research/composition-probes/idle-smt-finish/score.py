#!/usr/bin/env python3
"""Frozen scorer of both registered runs (PREDICTIONS.md).

  score.py GRID counts.jsonl
  score.py --selftest

Every gate is closed by default: a record or field that is absent, doubled, unregistered or not a finite
number makes the run INVALID, and then nothing is read from it.
"""

import json
import math
import os
import statistics
import sys
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plan

KEEP = 5 / 6  # the share of each cell's registered rounds that must have every arm
RSS_LIMIT = 1.10  # PERFORMANCE-POLICY section 2, rule 4: growth up to here is accepted
GUARD_POINT = 1.015  # the same section's envelope for a guard's loss
MATERIAL = 0.95  # ten more threads for less than 5% is not worth a dispatch rule
NOTHING = 0.98
SHADOW_BLOCKS, SHADOW_BYTES = 0.95, 0.85  # what the shadows must have matched of the finishes


def t_crit(df):
    """Two-sided 95% Student t, by bisection on the density's integral"""
    c = math.exp(math.lgamma((df + 1) / 2) - math.lgamma(df / 2)) / math.sqrt(df * math.pi)

    def upper(x, n=2000):
        h = x / n
        f = [(1 + (i * h) ** 2 / df) ** (-(df + 1) / 2) for i in range(n + 1)]
        return 0.5 - c * h / 3 * (f[0] + f[-1] + 4 * sum(f[1:-1:2]) + 2 * sum(f[2:-1:2]))

    lo, hi = 1.0, 20.0
    for _ in range(50):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if upper(mid) > 0.025 else (lo, mid)
    return (lo + hi) / 2


def ratio(logs):
    """(geometric mean, 95% low, 95% high) of paired log ratios"""
    m = statistics.mean(logs)
    hw = t_crit(len(logs) - 1) * statistics.stdev(logs) / math.sqrt(len(logs))
    return math.exp(m), math.exp(m - hw), math.exp(m + hw)


def number(v):
    return isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v)


def shape_faults(grid, r):
    """What is wrong with a record of an arm that says how it was run"""
    if grid == "lifecycle":
        bad = [] if r.get("threads") == plan.CORES else [f"{r.get('threads')} threads"]
        return bad + (["the tests' entry, not decode_parallel"] if "direct" in r else [])
    if r.get("asked") != plan.CORES:
        return [f"asked for {r.get('asked')}"]
    if r["arm"] == "ship":
        return []
    bad = [] if r.get("pretend") is False else ["pretended pairs of CPUs"]
    p, f, s, pinned = plan.SMT_SHAPE[r["arm"]]
    # (the shipped budget gives inputs that compress little fewer workers; pinned arms are Wikidata's)
    if not number(r.get("planners")) or not 1 <= r["planners"] <= p:
        bad.append(f"{r.get('planners')} planners")
    if r["corpus"] in plan.WIKIDATA and r.get("planners") != p:
        bad.append(f"{r.get('planners')} planners of {p}")
    if (r.get("finishers"), r.get("shadows"), r.get("pinned")) != (f, s, pinned):
        bad.append(
            f"finishers, shadows, pinned {r.get('finishers')}, {r.get('shadows')}, {r.get('pinned')}"
        )
    if not all(number(r.get(k)) and r[k] > 0 for k in ("blocks", "plan_ns", "finish_ns")):
        return [*bad, "no account of its work"]
    return bad


def unmatched(grid, r):
    """Whether a shadow run fell short of the finishes it was to match."""
    if grid != "smt" or r["arm"] != "shadow":
        return False
    return not (
        all(number(r.get(k)) for k in ("shadow_blocks", "shadow_bytes"))
        and r["shadow_blocks"] >= SHADOW_BLOCKS * r["blocks"]
        and r["shadow_bytes"] >= SHADOW_BYTES * r["output_bytes"]
    )


def gates(grid, rows):
    """(why it is invalid, {cell: {round: {arm: row}}})"""
    why, cells = [], {k: defaultdict(dict) for k in plan.GRIDS[grid]["cells"]}
    spec = plan.GRIDS[grid]["cells"]
    m = [r for r in rows if r.get("phase") == "machine"]
    if len(m) != 1:
        why.append(f"{len(m)} machine records, not one")
    for r in m:
        if r.get("smoke") is not False or r.get("grid") != grid:
            why.append(f"not a full run of {grid}")
        if r.get("anon_huge_kb") != 0 or isinstance(r.get("anon_huge_kb"), bool):
            why.append(f"machine AnonHugePages is {r.get('anon_huge_kb')!r} kB, not 0")
        if "[madvise]" not in (r.get("thp") or "") and "[never]" not in (r.get("thp") or ""):
            why.append(f"transparent huge pages: {r.get('thp')!r}")
        if r.get("cpus") != 2 * plan.CORES or len(r.get("cores") or []) != plan.CORES:
            why.append(f"{r.get('cpus')} CPUs on {len(r.get('cores') or [])} cores")

    hashed = defaultdict(list)
    for r in rows:
        phase = r.get("phase")
        if phase in ("machine", "warm"):
            continue
        name = f"{phase} {r.get('build')} {r.get('arm')} {r.get('corpus')} round {r.get('round')}"
        key = (r.get("build"), r.get("corpus"))
        if phase not in ("verify", "time") or key not in spec or r.get("arm") not in spec[key][0]:
            why.append(f"unregistered: {name}")
            continue
        if r.get("failed") is not None:
            why.append(f"failed: {name}: {r['failed']}")
            continue
        length, digest = plan.CORPORA[r["corpus"]]
        if r.get("output_bytes") != length:
            why.append(f"wrong length {r.get('output_bytes')}: {name}")
            continue
        if phase == "verify":
            hashed[(r["build"], r["arm"], r["corpus"])].append(r.get("fnv64") == digest)
            continue
        if r.get("round") not in plan.rounds(grid, spec[key][1]):
            why.append(f"unregistered: {name}")
            continue
        if not all(
            number(r.get(k)) and r[k] > 0 for k in ("call_ms", "maxrss_kb", "user_us")
        ) or not (number(r.get("sys_us")) and r["sys_us"] >= 0):
            why.append(f"no time, peak memory or CPU time: {name}")
            continue
        if r.get("anon_huge_kb") != 0 or isinstance(r.get("anon_huge_kb"), bool):
            why.append(f"AnonHugePages {r.get('anon_huge_kb')!r} kB: {name}")
        faults = shape_faults(grid, r)
        why += [f"{x}: {name}" for x in faults]
        if not faults and unmatched(grid, r):
            continue
        got = cells[key][r["round"]]
        if r["arm"] in got:
            why.append(f"twice: {name}")
        got[r["arm"]] = r
    for key in plan.verifications(grid):
        if hashed[key] != [True]:
            why.append(f"output of {' '.join(key)}: {hashed[key] or 'not hashed'}")
    for key, (arms, every) in spec.items():
        n = len(plan.rounds(grid, every))
        # An incomplete round is left out whole, so that every comparison reads the same rounds.
        # (`shadow` is no part of that: only its own comparisons leave a round out for want of it)
        need = set(arms) - plan.CONTROL_ONLY
        whole = {r: by for r, by in cells[key].items() if need <= set(by)}
        if len(whole) < math.ceil(KEEP * n):
            why.append(f"{' '.join(key)}: {len(whole)} complete rounds of {n}")
        cells[key] = whole
    return why, cells


def show(name, v):
    return f"{name} {v[0]:.4f} [{v[1]:.4f}, {v[2]:.4f}]"


def compare(cell, *pairs, field="call_ms"):
    """The mean over `pairs` of log(second / first), round by round"""
    log = lambda by, a, b: math.log(by[b][field] / by[a][field])  # noqa: E731
    need = {arm for pair in pairs for arm in pair}
    logs = [
        statistics.mean(log(by, a, b) for a, b in pairs) for by in cell.values() if need <= set(by)
    ]
    if len(logs) < 2 and need & plan.CONTROL_ONLY:
        return None  # reported as not read
    return ratio(logs)


def median(cell, arm, f):
    got = [f(by[arm]) for by in cell.values() if arm in by]
    return statistics.median(got) if got or arm not in plan.CONTROL_ONLY else math.nan


def losses(walls, rss):
    """What PERFORMANCE-POLICY section 2 brings to Louis"""
    out = []
    for (_, corpus), v in walls.items():
        if v[1] > 1.0 and (corpus in plan.WIKIDATA or v[0] > GUARD_POINT):
            out.append("a loss beyond noise: " + show(corpus, v))
    return out + [f"peak memory {v:.3f}: {c}" for (_, c), v in rss.items() if v > RSS_LIMIT]


FACTORS = {
    "life": (("base", "life"), ("t16", "life_t16")),
    "t16": (("base", "t16"), ("life", "life_t16")),
}


def lifecycle(cells):
    """The 2 x 2 at ten workers: each change by its effect over both levels of the other"""
    main, other = ("default", "x4"), ("jcc32", "x4")
    rss = lambda c, a, b: (
        median(c, b, lambda r: r["maxrss_kb"]) / median(c, a, lambda r: r["maxrss_kb"])
    )  # noqa: E731
    out = {"factor": {}, "against_base": {}}

    def read(pairs):
        walls = {k: compare(c, *pairs) for k, c in cells.items()}
        mem = {k: max(rss(c, a, b) for a, b in pairs) for k, c in cells.items()}
        bad = losses(walls, mem)
        no = [] if walls[main][2] < 1.0 else ["no gain beyond noise: " + show("x4", walls[main])]
        if not walls[other][0] < 1.0:
            no.append("the other layout does not agree: " + show("jcc32 x4", walls[other]))
        return {
            "reading": "OWNER" if bad else "NO_GAIN" if no else "PASS",
            "reasons": bad + no,
            "wall": {" ".join(k): v for k, v in walls.items()},
            "maxrss_ratio": {" ".join(k): v for k, v in mem.items()},
        }

    for name, pairs in FACTORS.items():
        out["factor"][name] = read(pairs)
    for arm in plan.FOUR[1:]:
        out["against_base"][arm] = read((("base", arm),))
    cell = cells[main]
    out["interaction"] = ratio(
        [
            math.log(by["life_t16"]["call_ms"] * by["base"]["call_ms"])
            - math.log(by["life"]["call_ms"] * by["t16"]["call_ms"])
            for by in cell.values()
        ]
    )
    out["median_ms"] = {
        " ".join(k): {a: median(c, a, lambda r: r["call_ms"]) for a in plan.FOUR}
        for k, c in cells.items()
    }
    out["minor_faults"] = {a: median(cell, a, lambda r: r["minflt"]) for a in plan.FOUR}

    passed = [f for f in FACTORS if out["factor"][f]["reading"] == "PASS"]
    alone = [f for f in passed if out["against_base"][f]["reading"] == "PASS"]
    both = out["against_base"]["life_t16"]
    if len(passed) == 2 and both["reading"] == "PASS":
        # The pair ships only where it is no slower than either half by the point estimate.
        x4 = "default x4"
        best = min(out["against_base"][f]["wall"][x4][0] for f in FACTORS)
        if both["wall"][x4][0] <= best:
            return "ADOPT_BOTH", out
    if alone:
        best = min(alone, key=lambda f: out["against_base"][f]["wall"]["default x4"][0])
        return f"ADOPT_{best.upper()}", out
    # So does a change that passes over both levels of the other while its own arm shows a loss.
    asks = [f for f in FACTORS if out["factor"][f]["reading"] == "OWNER"]
    asks += [f for f in passed if out["against_base"][f]["reading"] == "OWNER"]
    if asks:
        return "OWNER", out
    return "NO_CHANGE", out


def smt(cells):
    """Twenty threads on ten cores. Nothing here is a ten-worker result."""
    out = {"wall": {}, "cpu_time": {}, "maxrss_ratio": {}, "median_ms": {}}
    both = [("default", "x4"), ("jcc32", "x4")]
    cell = cells[both[0]]
    for k, c in cells.items():
        arms = plan.GRIDS["smt"]["cells"][k][0]
        out["median_ms"][" ".join(k)] = {a: median(c, a, lambda r: r["call_ms"]) for a in arms}
        for a in arms[1:]:
            name = f"{' '.join(k)} {a}/ship"
            out["wall"][name] = compare(c, ("ship", a))
            cpu = lambda r: r["user_us"] + r["sys_us"]  # noqa: E731
            out["cpu_time"][name] = median(c, a, cpu) / median(c, "ship", cpu)
            peak = lambda r: r["maxrss_kb"]  # noqa: E731
            out["maxrss_ratio"][name] = median(c, a, peak) / median(c, "ship", peak)
    out["controls"] = {
        "net, same cores (sib10/pin0)": compare(cell, ("pin0", "sib10")),
        "contention alone (shadow/pin0)": compare(cell, ("pin0", "shadow")),
        "two roles, no second CPU (cores10/pin0)": compare(cell, ("pin0", "cores10")),
        "the second CPUs (sib10/cores10)": compare(cell, ("cores10", "sib10")),
        "placement (free10/sib10)": compare(cell, ("sib10", "free10")),
        "the new pool without finishers (free0/ship)": compare(cell, ("ship", "free0")),
        "a planner's work beside a finisher (sib10/pin0 plan time)": compare(
            cell, ("pin0", "sib10"), field="plan_ns"
        ),
        "a planner's work beside a shadow (shadow/pin0 plan time)": compare(
            cell, ("pin0", "shadow"), field="plan_ns"
        ),
        "a block's finish on the sibling (sib10/pin0 finish time)": compare(
            cell, ("pin0", "sib10"), field="finish_ns"
        ),
    }

    def guards(arm):
        walls = {
            k: compare(c, ("ship", arm)) for k, c in cells.items() if arm in next(iter(c.values()))
        }
        return losses(walls, {k: out["maxrss_ratio"][f"{' '.join(k)} {arm}/ship"] for k in walls})

    kept = sum("shadow" in by for by in cell.values())
    out["shadow_rounds"] = {"read": kept, "left out": len(cell) - kept}
    out["free10_losses"] = guards("free10")
    material = lambda a: all(compare(cells[k], ("ship", a))[2] < MATERIAL for k in both)  # noqa: E731
    net = compare(cell, ("pin0", "sib10"))
    if material("free10"):
        verdict = "OWNER" if out["free10_losses"] else "PURSUE"
    elif material("sib10") and all(
        compare(cells[k], ("pin0", "sib10"))[2] < MATERIAL for k in both
    ):
        verdict = "NEEDS_PINNING"
    elif compare(cell, ("ship", "free10"))[0] >= NOTHING and net[0] >= NOTHING:
        verdict = "STOP"
    else:
        verdict = "SMALL"
    return verdict, out


def score(grid, rows):
    why, cells = gates(grid, rows)
    if why:
        return {"verdict": "INVALID", "reasons": why[:40], "reason_count": len(why)}
    verdict, found = {"lifecycle": lifecycle, "smt": smt}[grid](cells)
    return {"verdict": verdict, **found}


def main():
    if sys.argv[1:] == ["--selftest"]:
        import test_score

        test_score.main()
        return
    with open(sys.argv[2]) as f:
        rows = [json.loads(line) for line in f if line.strip()]
    print(json.dumps(score(sys.argv[1], rows), indent=2))


if __name__ == "__main__":
    main()
