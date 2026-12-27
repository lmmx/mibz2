#!/usr/bin/env python3
"""Frozen scorer of bench-frame-pool-i9 (REGISTRATION.md).

  score.py runs.jsonl
  score.py --selftest

Every gate is closed by default: a record, field or percentage that is absent fails it, and nothing
is inferred from a missing value. The runner calls `gate` on the same records before it times
anything, so the stop rule exists once.
"""

import functools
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
KEEP = 5 / 6  # the share of each cell's registered rounds that must be complete
MIN_ENABLED = 99.0


@functools.cache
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


def zero(v):
    return isinstance(v, int) and not isinstance(v, bool) and v == 0


def name(r):
    return " ".join(str(r.get(k)) for k in ("phase", "layout", "arm", "file", "round"))


def faults_of_run(r, builds):
    """What is wrong with one decode's record, whatever phase it is from."""
    if r.get("failed") is not None:
        return [f"failed: {name(r)}: {r['failed']}"]
    bad = []
    if r.get("exe_sha256") != builds[f"{r['layout']}/{r['arm']}"]:
        bad.append(f"not its arm's build: {name(r)}")
    size, digest, _ = plan.FILES[r["file"]]
    if r.get("output_bytes") != size or r.get("hash") != digest:
        bad.append(f"wrong output: {name(r)}")
    if r.get("threads") != plan.THREADS:
        bad.append(f"{r.get('threads')} threads: {name(r)}")
    if r["phase"] == "route":
        if r.get("fallback") is not False:
            bad.append(f"the direct route falls back: {name(r)}")
        if r.get("workers") != plan.THREADS:
            bad.append(f"{r.get('workers')} workers, not {plan.THREADS}: {name(r)}")
        return bad
    for f in ("api_ms", "peak_kb", "minflt"):
        if not number(r.get(f)):
            bad.append(f"no {f}: {name(r)}")
    if not zero(r.get("anon_huge_kb")):
        bad.append(f"AnonHugePages {r.get('anon_huge_kb')!r} kB: {name(r)}")
    return bad


def grid():
    """{(phase, layout, file): registered rounds}"""
    g = {("gate", "default", "x4"): plan.GATE_ROUNDS}
    for x in plan.LAYOUTS:
        for f, (_, _, n) in plan.FILES.items():
            g |= {("check", x, f): 1, ("route", x, f): 1, ("warm", x, f): 1, ("time", x, f): n}
    return g


def read(rows):
    """(reasons it is invalid, {(phase, layout, file): {round: {arm: row}}})"""
    why, g = [], grid()
    cells = {k: defaultdict(dict) for k in g}
    m = [r for r in rows if r.get("phase") == "machine"]
    if len(m) != 1:
        why.append(f"{len(m)} machine records, not one")
    builds = (m[0].get("builds") if m else None) or {}
    want = [f"{x}/{a}" for x in plan.LAYOUTS for a in plan.ARMS]
    if (
        sorted(builds) != sorted(want)
        or not all(builds.values())
        or len(set(builds.values())) != len(want)
    ):
        why.append("the builds are not six different files, one for each arm and layout")
        builds = dict.fromkeys(want, "unknown")
    for r in m:
        if r.get("smoke") is not False:
            why.append("not a full run")
        if not zero(r.get("anon_huge_kb")):
            why.append(f"machine AnonHugePages is {r.get('anon_huge_kb')!r} kB, not 0")
        if "[madvise]" not in (r.get("thp") or "") and "[never]" not in (r.get("thp") or ""):
            why.append(f"transparent huge pages: {r.get('thp')!r}")
    for r in rows:
        if r.get("phase") in ("machine", "end"):
            continue
        key, rnd = (r.get("phase"), r.get("layout"), r.get("file")), r.get("round")
        known = key in g and r.get("arm") in plan.ARMS
        if not known or type(rnd) is not int or not 0 <= rnd < g[key]:
            why.append(f"unregistered: {name(r)}")
            continue
        why += faults_of_run(r, builds)
        if r["arm"] in cells[key][rnd]:
            why.append(f"twice: {name(r)}")
        cells[key][rnd][r["arm"]] = r
    for key in g:
        if key[0] in ("check", "route") and set(cells[key][0]) != set(plan.ARMS):
            why.append(f"{' '.join(key)}: not every arm was checked")
    return why, cells


def difference(pairs):
    m, lo, hi = ci_mean([b - a for a, b in pairs])
    return {"mean": m, "low": lo, "high": hi}


def gate(rows):
    """The early stop: OPEN, CLOSED or INVALID, from the counted rounds. A counter that did not count
    is INVALID, never a closed gate; and no time is looked at."""
    why, cells = read([r for r in rows if r.get("phase") in ("machine", "check", "route", "gate")])
    whole = {}
    for rnd, by in sorted(cells[("gate", "default", "x4")].items()):
        got = {a: imc_bytes(r) for a, r in by.items()}
        why += [
            f"memory counters, {a} round {rnd}: {b}" for a, b in got.items() if isinstance(b, str)
        ]
        if set(got) == set(plan.ARMS) and not any(isinstance(b, str) for b in got.values()):
            whole[rnd] = {a: (*got[a], by[a].get("minflt")) for a in got}
    if len(whole) < math.ceil(KEEP * plan.GATE_ROUNDS):
        why.append(f"gate: {len(whole)} complete rounds of {plan.GATE_ROUNDS}")
    if why:
        return {"decision": "INVALID", "reasons": why[:40], "reason_count": len(why)}
    out = {"rounds": len(whole), "median_gb": {}}
    for a in plan.ARMS:
        out["median_gb"][a] = {
            k: statistics.median(w[a][i] for w in whole.values()) / 1e9
            for i, k in enumerate(("read", "written"))
        }
    for a, b in (("base", "frames"), ("base", "lazy-pages"), ("lazy-pages", "frames")):
        out[f"{b} - {a}"] = {
            k: difference([(w[a][i] / d, w[b][i] / d) for w in whole.values()])
            for i, (k, d) in enumerate((("reads MB", 1e6), ("writes MB", 1e6), ("faults", 1)))
        }
    f = out["frames - base"]
    tests = {
        "reads wholly below zero": f["reads MB"]["high"] < 0,
        f"reads {plan.GATE_READS_MB:g} MB or lower": f["reads MB"]["mean"] <= plan.GATE_READS_MB,
        f"faults {plan.GATE_FAULTS:g} or lower": f["faults"]["mean"] <= plan.GATE_FAULTS,
    }
    return {"decision": "OPEN" if all(tests.values()) else "CLOSED", "tests": tests, **out}


def times(cells):
    """({"file": {(a, b): ratios}}, medians, reasons a cell is short)"""
    ratio, median, why = {}, {}, []
    for f, (_, _, n) in plan.FILES.items():
        both = [cells[("time", x, f)] for x in plan.LAYOUTS]
        whole = [r for r in range(n) if all(set(c.get(r, {})) == set(plan.ARMS) for c in both)]
        if len(whole) < math.ceil(KEEP * n):
            why.append(f"time {f}: {len(whole)} complete rounds of {n}")
            continue
        ratio[f] = {}
        for a, b in (("base", "frames"), ("base", "lazy-pages"), ("lazy-pages", "frames")):
            logs = [[math.log(c[r][b]["api_ms"] / c[r][a]["api_ms"]) for r in whole] for c in both]
            pooled = [statistics.mean(v) for v in zip(*logs, strict=True)]
            ms = [
                statistics.mean(c[r][b]["api_ms"] - c[r][a]["api_ms"] for c in both) for r in whole
            ]
            rss = [[c[r][x]["peak_kb"] for c in both for r in whole] for x in (a, b)]
            ratio[f][f"{b} / {a}"] = {
                "pooled": tuple(math.exp(v) for v in ci_mean(pooled)),
                **{
                    x: tuple(math.exp(v) for v in ci_mean(v))
                    for x, v in zip(plan.LAYOUTS, logs, strict=True)
                },
                "ms": ci_mean(ms),  # of the paired differences, the two layouts averaged by round
                "rounds": len(whole),
                "peak memory": statistics.median(rss[1]) / statistics.median(rss[0]),
            }
        for a in plan.ARMS:
            median[f"{f} {a}"] = {
                x: statistics.median(c[r][a]["api_ms"] for r in whole)
                for x, c in zip(plan.LAYOUTS, both, strict=True)
            }
    return ratio, median, why


def losses(ratio, pair, files):
    """The files on which the second of `pair` loses to the first."""
    out = []
    for f in files:
        point, low, _ = ratio[f][pair]["pooled"]
        if low > 1 and (f in plan.WIKIDATA_GUARDS or point > 1.015):
            out.append(f"{f} is slower beyond noise: {point:.4f} from {low:.4f}")
        if ratio[f][pair]["peak memory"] > 1.05:
            out.append(f"{f} peak memory {ratio[f][pair]['peak memory']:.3f}")
    return out


def against_base(ratio, arm):
    """The reasons `arm` does not pass; none is a pass."""
    x4 = ratio["x4"][f"{arm} / base"]
    no = []
    if not x4["pooled"][2] < 1:
        no.append("x4 is not wholly below 1")
    if not x4["ms"][0] <= -0.5:
        no.append(f"x4 mean {x4['ms'][0]:+.2f} ms, not -0.5 or better")
    no += [f"x4 {x} mean {x4[x][0]:.4f} is not below 1" for x in plan.LAYOUTS if not x4[x][0] < 1]
    return no + losses(ratio, f"{arm} / base", plan.FILES)


def frames_over_lazy(ratio):
    x4 = ratio["x4"]["frames / lazy-pages"]
    no = [] if x4["pooled"][2] < 1 else ["x4 is not wholly below 1"]
    no += [f"x4 {x} mean {x4[x][0]:.4f} is not below 1" for x in plan.LAYOUTS if not x4[x][0] < 1]
    return no + losses(ratio, "frames / lazy-pages", plan.WIKIDATA_GUARDS)


def forecast(g, ratio):
    """Each frozen range against what was measured. It decides nothing."""
    out = {}
    for what, arms in plan.FORECAST.items():
        for arm, (point, low, high) in arms.items():
            f, kind = what.split(" ", 1)
            if kind == "ms":
                if not ratio:
                    continue
                got = ratio[f][f"{arm} / base"]["ms"][0]
            else:
                got = g[f"{arm} - base"][kind]["mean"]
            out[f"{what}, {arm}"] = {
                "forecast": point,
                "range": [low, high],
                "measured": got,
                "inside": low <= got <= high,
            }
    return out


def score(rows):
    why, cells = read(rows)
    # the runner's last record says how many came before it: a run cut short has none
    if not rows or rows[-1] != {"phase": "end", "records": len(rows) - 1}:
        why.append("the run did not reach its end")
    g = gate(rows)
    timed = any(r.get("phase") in ("time", "warm") for r in rows)
    if g["decision"] == "INVALID":
        why += [w for w in g["reasons"] if w not in why]
    if g["decision"] != "OPEN" and timed:
        why.append("timed although the gate was not open")
    if not why and g["decision"] == "CLOSED":
        return {"verdict": "STOP_AT_GATE", "gate": g, "forecast": forecast(g, None)}
    ratio, median, short = times(cells) if not why else ({}, {}, [])
    why += short
    if why:
        return {"verdict": "INVALID", "reasons": why[:40], "reason_count": len(why), "gate": g}
    no = {
        "frames": against_base(ratio, "frames"),
        "lazy-pages": against_base(ratio, "lazy-pages"),
        "frames over lazy-pages": frames_over_lazy(ratio),
    }
    if not no["frames"] and not no["frames over lazy-pages"]:
        verdict = "FRAMES"
    elif not no["lazy-pages"]:
        verdict = "LAZY_PAGES"
    else:
        verdict = "STOP"
    return {
        "verdict": verdict,
        "passes": {k: not v for k, v in no.items()},
        "reasons": no,
        # decides nothing: every file on which the pool loses to #3987 by the guard rule
        "frames losing to lazy-pages": losses(ratio, "frames / lazy-pages", plan.FILES),
        "gate": g,
        "ratios": ratio,
        "median_ms": median,
        "forecast": forecast(g, ratio),
    }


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
