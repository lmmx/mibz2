#!/usr/bin/env python3
"""Frozen scorer for bench-ten-worker-memory-traffic-i9 (PREDICTIONS.md).

  score.py counts.jsonl
  score.py --selftest

Every gate is closed by default: a record, field or percentage that is absent fails it. Nothing is
inferred from a value that is missing.
"""

import json
import math
import os
import statistics
import sys
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plan

SCALE = {
    "B": 1.0,
    "KiB": 1024.0,
    "MiB": 1024.0**2,
    "GiB": 1024.0**3,
    "KB": 1e3,
    "MB": 1e6,
    "GB": 1e9,
}
KEEP = 5 / 6  # the share of each cell's registered rounds that must have every arm
MIN_ENABLED = 99.0
MAIN = ("default", "x4", 10)


def t_crit(df):
    """Two-sided 95% Student t, by bisection on the density's integral (no table to run off the end of)."""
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


def ci_mean(xs):
    m = statistics.mean(xs)
    hw = t_crit(len(xs) - 1) * statistics.stdev(xs) / math.sqrt(len(xs))
    return m, m - hw, m + hw


def ci_ratio(pairs):
    """[(base, cand)] -> geometric mean of cand / base with its 95% interval."""
    return tuple(math.exp(v) for v in ci_mean([math.log(c / b) for b, c in pairs]))


def counts(row):
    """{event: value} of one perf row, or a string saying why it cannot be used."""
    out = {}
    for line in row.get("perf_lines") or []:
        p = line.strip().split(",")
        if line.startswith("#") or len(p) < 3 or not p[2]:
            continue
        try:
            val = float(p[0]) * SCALE.get(p[1], 1.0)
        except ValueError:
            return f"{p[2]}: {p[0]}"
        if "data_" in p[2] and p[1] not in SCALE:
            return f"{p[2]}: unit {p[1]!r}"
        if not math.isfinite(val) or val < 0:
            return f"{p[2]}: count {p[0]}"
        if len(p) < 5 or not p[4].strip():
            return f"{p[2]}: no enabled percentage"
        try:
            on = float(p[4])
        except ValueError:
            return f"{p[2]}: enabled percentage {p[4]!r}"
        if not on >= MIN_ENABLED:
            return f"{p[2]}: enabled {on}%"
        if p[2] in out:
            return f"{p[2]}: twice"
        out[p[2]] = val
    return out or "no counters"


def imc_bytes(row):
    """(read, written) bytes, or a string."""
    c = counts(row)
    if isinstance(c, str):
        return c
    r = [v for k, v in c.items() if "data_reads" in k]
    w = [v for k, v in c.items() if "data_writes" in k]
    if len(r) != 1 or len(w) != 1:
        return "not one read and one write counter"
    if not (r[0] > 0 and w[0] > 0):
        return f"nothing counted: {r[0]:g} bytes read, {w[0]:g} written"
    return r[0], w[0]


def number(v, positive=True):
    return (
        isinstance(v, (int, float))
        and not isinstance(v, bool)
        and math.isfinite(v)
        and (v > 0 or not positive)
    )


def gates(rows):
    """(reasons it is invalid, {cell: {round: {arm: row}}})"""
    why = []
    grid = plan.grid()
    cells = {k: defaultdict(dict) for k in grid}
    m = [r for r in rows if r.get("phase") == "machine"]
    if len(m) != 1:
        why.append(f"{len(m)} machine records, not one")
    for r in m:
        if r.get("smoke") is not False:
            why.append("not a full run")
        if r.get("anon_huge_kb") != 0 or isinstance(r.get("anon_huge_kb"), bool):
            why.append(f"machine AnonHugePages is {r.get('anon_huge_kb')!r} kB, not 0")
        if "[madvise]" not in (r.get("thp") or "") and "[never]" not in (r.get("thp") or ""):
            why.append(f"transparent huge pages: {r.get('thp')!r}")

    seen = defaultdict(list)
    for r in rows:
        ph = r.get("phase")
        if ph in ("machine", "warm"):
            continue
        name = f"{ph} {r.get('group') or ''} {r.get('build')} {r.get('arm')} {r.get('corpus')} {r.get('threads')}T round {r.get('round')}"
        if ph == "verify":
            seen[(r.get("build"), r.get("arm"), r.get("corpus"))].append(r)
            continue
        key = (ph, r.get("group"), r.get("build"), r.get("corpus"), r.get("threads"))
        if key not in grid or r.get("arm") not in grid[key][0]:
            why.append(f"unregistered: {name}")
            continue
        if r.get("failed") is not None:
            # A decode has no reason to fail; perf may, and then its pair is missing.
            if ph == "time":
                why.append(f"failed: {name}: {r['failed']}")
            continue
        if not number(r.get("call_ms")) or not number(r.get("maxrss_kb")):
            why.append(f"no time or peak memory: {name}")
            continue
        if not number(r.get("user_us")):
            why.append(f"no CPU time: {name}")
            continue
        if r.get("output_bytes") != plan.CORPORA[r["corpus"]][0]:
            why.append(f"wrong length {r.get('output_bytes')}: {name}")
        if r.get("anon_huge_kb") != 0 or isinstance(r.get("anon_huge_kb"), bool):
            why.append(f"AnonHugePages {r.get('anon_huge_kb')!r} kB: {name}")
        got = cells[key][r.get("round")]
        if r["arm"] in got:
            why.append(f"twice: {name}")
        got[r["arm"]] = r

    for key in plan.verifications():
        v = seen.pop(key, [])
        length, fnv = plan.CORPORA[key[2]]
        if len(v) != 1:
            why.append(f"{len(v)} verifications of {' '.join(key)}, not one")
        elif v[0].get("fnv64") != fnv or v[0].get("output_bytes") != length:
            why.append(f"wrong output: {' '.join(key)}")
    if seen:
        why.append(f"unregistered verifications: {sorted(map(str, seen))}")

    for key, (arms, n) in grid.items():
        if key[0] == "count":
            continue  # diagnostic: an unusable group is reported, never read
        if key[0] == "imc":
            for rnd, by in cells[key].items():
                for arm, r in by.items():
                    b = imc_bytes(r)
                    if isinstance(b, str):
                        why.append(f"memory counters, {arm} {key[4]}T round {rnd}: {b}")
        whole = sum(all(a in by for a in arms) for by in cells[key].values())
        if whole < math.ceil(KEEP * n):
            why.append(f"{' '.join(str(k) for k in key if k)}: {whole} complete rounds of {n}")
    return why, cells


def pairs(cell, a, b, f):
    return [(f(by[a]), f(by[b])) for _, by in sorted(cell.items()) if a in by and b in by]


def summary(cells):
    """Everything that is measured; the rule reads from this."""
    out = {"wall": {}, "maxrss_ratio": {}, "user_core_ms": {}, "median_ms": {}}
    for key, (arms, _) in plan.grid().items():
        if key[0] != "time":
            continue
        name = f"{key[2]} {key[3]} {key[4]}T"
        for a in arms:
            out["median_ms"][f"{name} {a}"] = statistics.median(
                by[a]["call_ms"] for by in cells[key].values() if a in by
            )
        if arms != plan.PAIR:
            continue
        out["wall"][name] = ci_ratio(pairs(cells[key], *arms, lambda r: r["call_ms"]))
        rss = pairs(cells[key], *arms, lambda r: r["maxrss_kb"])
        out["maxrss_ratio"][name] = statistics.median(c for _, c in rss) / statistics.median(
            b for b, _ in rss
        )
        cpu = pairs(cells[key], *arms, lambda r: r["user_us"] / 1e3)
        out["user_core_ms"][name] = ci_mean([c - b for b, c in cpu])
    ten, eight = (cells[("imc", None, "default", "x4", t)] for t in (10, 8))
    gb = lambda r: sum(imc_bytes(r)) / 1e9  # noqa: E731
    out["dram_gb"] = {}
    for arm, cell, t in [(a, ten, 10) for a in plan.IMC_ARMS] + [("base", eight, 8)]:
        got = [imc_bytes(by[arm]) for by in cell.values() if arm in by]
        out["dram_gb"][f"{arm} {t}T"] = {
            "read": statistics.median(r for r, _ in got) / 1e9,
            "written": statistics.median(w for _, w in got) / 1e9,
            "total": statistics.median(r + w for r, w in got) / 1e9,
        }
    delta = lambda a, b: ci_mean([1e3 * (y - x) for x, y in pairs(ten, a, b, gb)])  # noqa: E731
    out["dram_delta_mb"] = {
        "A2 - base": delta("base", "A2"),
        "base - v0.5.38": delta("v0.5.38", "base"),
    }
    out["core_counters"] = {}
    for g in plan.COUNT_GROUPS:
        cell = cells[("count", g, "default", "x4", 10)]
        rows = [(rnd, a, counts(r)) for rnd, by in sorted(cell.items()) for a, r in by.items()]
        bad = [f"round {rnd} {a}: {c}" for rnd, a, c in rows if isinstance(c, str)]
        if bad or len(rows) < 2 * math.ceil(KEEP * plan.COUNT_ROUNDS):
            out["core_counters"][g] = {"UNUSABLE": bad or f"{len(rows)} rows"}
            continue
        ev = rows[0][2].keys()
        out["core_counters"][g] = {
            e: {
                a: statistics.median(c.get(e, math.nan) for _, x, c in rows if x == a)
                for a in plan.PAIR
            }
            for e in ev
        }
    return out


def research_verdict(s):
    """The four outcomes frozen in #4104's first registration, thresholds unchanged."""
    _, tlo, thi = s["wall"]["default x4 10T"]
    _, dlo, dhi = s["dram_delta_mb"]["A2 - base"]
    _, xlo, xhi = s["wall"]["default text 10T"]
    rss = s["maxrss_ratio"]["default x4 10T"]
    if tlo > 1.005 or rss > 1.020 or xlo > 1.020:
        return "STOP"
    if thi < 0.990 and (dhi < -25.0 or (thi < 0.975 and dhi <= 25.0)) and xhi <= 1.020:
        return "ADOPT_CANDIDATE"
    if dhi < -25.0 and tlo <= 1.010 and thi >= 0.990:
        return "TRAFFIC_ONLY"
    if thi < 0.990 and dlo <= 25.0 and dhi >= -25.0 and xhi <= 1.020:
        return "TIME_ONLY"
    return "STOP"


def production(s):
    """PERFORMANCE-POLICY section 2 as this run can read it: (PASS | NO_GAIN | OWNER, reasons)."""
    w = s["wall"]
    owner, no = [], []
    show = lambda n: f"{n} {w[n][0]:.4f} [{w[n][1]:.4f}, {w[n][2]:.4f}]"  # noqa: E731
    if not w["default x4 10T"][2] < 1.0:
        no.append("no gain beyond noise: " + show("default x4 10T"))
    if not w["jcc32 x4 10T"][0] < 1.0:
        no.append("the other code layout does not point the same way: " + show("jcc32 x4 10T"))
    for n, (point, lo, _) in w.items():
        if lo > 1.0 and n.split()[1] in plan.WIKIDATA:
            owner.append("a Wikidata loss beyond noise: " + show(n))
        elif lo > 1.0 and point > 1.015:
            owner.append("a guard loss above 1.5% beyond noise: " + show(n))
    owner += [f"peak memory {v:.3f} of base: {n}" for n, v in s["maxrss_ratio"].items() if v > 1.10]
    return ("OWNER" if owner else "NO_GAIN" if no else "PASS"), owner + no


def score(rows):
    why, cells = gates(rows)
    if why:
        return {"verdict": "INVALID", "reasons": why[:40], "reason_count": len(why)}
    s = summary(cells)
    p, reasons = production(s)
    return {"verdict": research_verdict(s), "production": p, "production_reasons": reasons, **s}


def main():
    if sys.argv[1:] == ["--selftest"]:
        import test_score

        test_score.main()
        return
    with open(sys.argv[1]) as f:
        rows = [json.loads(line) for line in f if line.strip()]
    print(json.dumps(score(rows), indent=2))


if __name__ == "__main__":
    main()
