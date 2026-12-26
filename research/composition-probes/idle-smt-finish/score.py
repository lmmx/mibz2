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
TAKEN = (
    0.5  # of the blocks: what the finishers of an arm must have done on Wikidata, in the median run
)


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
    p, f, pinned = plan.SMT_SHAPE[r["arm"]]
    wikidata = r["corpus"] in plan.WIKIDATA
    # (the shipped budget gives inputs that compress little fewer workers; pinned arms are Wikidata's)
    if not number(r.get("planners")) or not 1 <= r["planners"] <= p:
        bad.append(f"{r.get('planners')} planners")
    if wikidata and r.get("planners") != p:
        bad.append(f"{r.get('planners')} planners of {p}")
    if (r.get("finishers"), r.get("pinned")) != (f, pinned):
        bad.append(f"finishers, pinned {r.get('finishers')}, {r.get('pinned')}")
    fields = ("blocks", "planned", "plan_ns", "finish_ns", "peak_buffers", "peak_bytes")
    if not all(number(r.get(k)) and r[k] > 0 for k in fields):
        return [*bad, "no account of its work"]
    if r["planned"] != r["blocks"]:
        bad.append(f"{r['planned']} plans for {r['blocks']} blocks")
    # (each planner may be in a block when the limit is met, and none of these files' holds 2 MiB)
    if r["peak_buffers"] > plan.WINDOW or r["peak_bytes"] > plan.HELD + (p << 21):
        bad.append(f"{r['peak_buffers']} buffers, {r['peak_bytes']} bytes at once")
    done, took = r.get("finished_by_finishers"), r.get("finishers_ns")
    least = 1 if f and wikidata and r["arm"] not in plan.CONTROL_ONLY else 0
    if not number(done) or not (least <= done if f else done == 0):
        bad.append(f"finishers finished {done} of {r['blocks']}")
    elif not number(took) or bool(took) != bool(done) or not 0 <= took <= r["finish_ns"]:
        bad.append(f"finishers took {took} ns of {r['finish_ns']}")
    return bad


def idle(cell, arm):
    """Whether the arm has finishers and, in the median run, they did too little to test them."""
    if arm == "ship" or not plan.SMT_SHAPE[arm][1]:
        return False
    return median(cell, arm, lambda r: r["finished_by_finishers"] / r["blocks"]) < TAKEN


def busy_core(by):
    """(what a core does with both threads busy, one thread alone being 1; its planners' share of the call)

    With `work` a round's planning and finishing in `pin0`, and in `sib10` `planners` and `finishers` the time
    each role was busy: beside a finish the core works at the rate sought, else at 1, so
    work = (planners - finishers) + rate * finishers. It assumes that a planner is busy beside every finish.
    Where some are not, the answer is too high, which the second value shows.
    """
    alone, pair = by["pin0"], by["sib10"]
    work = alone["plan_ns"] + alone["finish_ns"]
    finishers = pair["finishers_ns"]
    planners = pair["plan_ns"] + pair["finish_ns"] - finishers
    share = planners / (plan.CORES * pair["call_ms"] * 1e6)
    return (work - planners + finishers) / finishers, share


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
        whole = {r: by for r, by in cells[key].items() if len(by) == len(arms)}
        if len(whole) < math.ceil(KEEP * n):
            why.append(f"{' '.join(key)}: {len(whole)} complete rounds of {n}")
        cells[key] = whole
    if grid == "smt" and not why:
        for key, cell in cells.items():
            for arm in spec[key][0] if key[1] in plan.WIKIDATA else ():
                if arm not in plan.CONTROL_ONLY and idle(cell, arm):
                    why.append(f"{' '.join(key)} {arm}: its finishers did under half of the work")
    return why, cells


def show(name, v):
    return f"{name} {v[0]:.4f} [{v[1]:.4f}, {v[2]:.4f}]"


def compare(cell, *pairs, field="call_ms"):
    """The mean over `pairs` of log(second / first), round by round"""
    log = lambda by, a, b: math.log(by[b][field] / by[a][field])  # noqa: E731
    return ratio([statistics.mean(log(by, a, b) for a, b in pairs) for by in cell.values()])


def median(cell, arm, f):
    return statistics.median(f(by[arm]) for by in cell.values())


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
    plans, writes = {"field": "plan_ns"}, {"field": "finish_ns"}
    out["controls"] = {
        "the finishers, unpinned (free8/free0)": compare(cell, ("free0", "free8")),
        "the finishers, unpinned (free10/free0)": compare(cell, ("free0", "free10")),
        "the finishers, same cores (sib8/pin0)": compare(cell, ("pin0", "sib8")),
        "the finishers, same cores (sib10/pin0)": compare(cell, ("pin0", "sib10")),
        "two roles, no second CPU (cores10/pin0)": compare(cell, ("pin0", "cores10")),
        "the second CPUs (sib10/cores10)": compare(cell, ("cores10", "sib10")),
        "placement (free8/sib8)": compare(cell, ("sib8", "free8")),
        "placement (free10/sib10)": compare(cell, ("sib10", "free10")),
        "two cores left alone (sib8/sib10)": compare(cell, ("sib10", "sib8")),
        "the new pool without finishers (free0/ship)": compare(cell, ("ship", "free0")),
        "pinning alone (pin0/free0)": compare(cell, ("free0", "pin0")),
        "planning beside a finisher (sib10/pin0 plan time)": compare(
            cell, ("pin0", "sib10"), **plans
        ),
        "finishing beside a planner (sib10/pin0 finish time)": compare(
            cell, ("pin0", "sib10"), **writes
        ),
    }
    if idle(cell, "cores10"):
        out["controls"] |= {k: None for k in out["controls"] if "cores10" in k}  # not read
    rates, shares = zip(*(busy_core(by) for by in cell.values()), strict=True)
    m = statistics.mean(rates)
    hw = t_crit(len(rates) - 1) * statistics.stdev(rates) / math.sqrt(len(rates))
    out["two_threads_of_a_core"] = {
        "rate": (m, m - hw, m + hw),
        "planners_busy": statistics.median(shares),
    }
    out["peak_bytes"] = {
        a: max(by[a]["peak_bytes"] for by in cell.values()) for a in plan.EIGHT[1:]
    }

    def guards(arm):
        walls = {
            k: compare(c, ("ship", arm)) for k, c in cells.items() if arm in next(iter(c.values()))
        }
        return losses(walls, {k: out["maxrss_ratio"][f"{' '.join(k)} {arm}/ship"] for k in walls})

    # One finisher count is read for each placement: the faster on x4 in the default build.
    faster = lambda arms, a: min(arms, key=lambda x: compare(cell, (a, x))[0])  # noqa: E731
    free, sib = faster(("free8", "free10"), "ship"), faster(("sib8", "sib10"), "pin0")
    out["read"] = [free, sib]
    out["losses"] = guards(free)
    material = lambda keys, a, b: all(compare(cells[k], (a, b))[2] < MATERIAL for k in keys)  # noqa: E731
    # (against `free0` too: a gain of the new pool itself would be a ten-worker matter)
    if material(both, "ship", free) and material(both[:1], "free0", free):
        verdict = "OWNER" if out["losses"] else "PURSUE"
    elif material(both, "ship", sib) and material(both, "pin0", sib):
        verdict = "NEEDS_PINNING"
    elif min(compare(cell, ("ship", free))[0], compare(cell, ("pin0", sib))[0]) >= NOTHING:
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
