"""Read the original grid. No inference from a partial, VM or failed comparison."""

import argparse
import json
import math
import random
import re
import statistics as st
from pathlib import Path

import stage
from stage import ALL, ARMS, build, ideal, runner, study


def need(condition, why):
    """Fail even under Python optimisation if a registration condition is false."""
    if not condition:
        raise ValueError(why)


def positive(x):
    """Require a positive finite real measurement, excluding booleans."""
    return type(x) in (float, int) and math.isfinite(x) and x > 0


def load(p):
    """Read one recorded JSON value."""
    return json.loads(p.read_text())


def ratio(a, b):
    """Return the paired 95% interval with its geometric mean in the middle."""
    # candidate / baseline
    need(len(a) == len(b) == 24, "incomplete pairs")
    v = [math.log(x / y) for x, y in zip(a, b)]
    m = st.mean(v)
    e = 2.069 * st.stdev(v) / math.sqrt(len(v))
    return [math.exp(z) for z in (m - e, m, m + e)]


def measurements(rows, i, physical_run):
    """Check the complete, ordered two-arm grid before extracting metrics."""
    rounds = 24 if physical_run else 2
    need(len(rows) == rounds * 2, "row count")
    values = {name: [] for name in ARMS[i]}
    for r in range(rounds):
        order = list(ARMS[i])
        random.Random((15122026 + i) * 1000 + r).shuffle(order)
        threads = 2 if not i else (10 if physical_run else 3)
        for j, name in enumerate(order):
            a = rows[2 * r + j]
            need([a["order"], a["position"], a["round"]] == [j, 2 * r + j, r], "pair index")
            need(a["arm"] == a["observed"] == name, "role mismatch")
            need(a["termination"] == "success", "failed run")
            need(
                (a["requested_threads"], a["workers"], a["window"])
                == (threads, threads - 1, 4 * (threads - 1)),
                "route",
            )
            _, _, n, digest = study.INPUTS[("vm", "i9")[i]]
            need(a["out"] == n and a["hash"] == digest and a["loans"] == (431, 1724)[i], "output")
            v = {
                "wall": a["wall"],
                "rss": a["child_peak_kib"],
                "wait4": a["maxrss_kib"],
                "cpu": a["user_s"] + a["sys_s"],
            }
            if i == 0:
                c = a["counters"]
                need(
                    c[1:] == [233, 233, 755021, 209697662, 1802974, 2668970, 26567581],
                    "endpoint totals",
                )
                need(positive(c[0]) and c[0] * 1e-9 <= a["wall"], "endpoint duration")
                v["endpoint"] = c[0] * 1e-9
            else:
                need("counters" not in a, "instrumented transfer")
            if physical_run:
                p = a["perf"]
                need(p["scope"] == "timed-pass", "counter scope")
                for k in runner.PERF_EVENTS.split(","):
                    b = p["events"][k]
                    need(
                        positive(b["enabled_pct"])
                        and 95 <= b["enabled_pct"] <= 100
                        and positive(b["value"]),
                        "counter",
                    )
                    v[k] = b["value"]
                v["clock"] = v["cycles"] / v["ref-cycles"]
            else:
                need(a["perf"] is None, "unexpected VM counters")
            need(all(map(positive, v.values())), "invalid measurement")
            values[name].append(v)
    return values


def analyse(rows, i, is_i9):
    """Report both means, testing physical drift before releasing intervals."""
    values = measurements(rows, i, is_i9)
    a, b = ARMS[i]
    result = {}
    for k in values[a][0]:
        stock = [v[k] for v in values[a]]
        gap = [v[k] for v in values[b]]
        result[k] = {"stock": st.geometric_mean(stock), "gap": st.geometric_mean(gap)}
        if is_i9:
            result[k]["interval"] = ratio(gap, stock)
            if k == ("endpoint", "wall")[i]:
                drift = st.geometric_mean(stock[12:]) / st.geometric_mean(stock[:12])
                need(0.90 <= drift <= 1.10, "stock drift")
                result[k]["stock_drift"] = drift
            if k == "clock":
                need(0.98 <= result[k]["interval"][1] <= 1.02, "clock drift")
    return result


def decide(a, b):
    """Apply the two tests in order and retain an adverse transfer result."""
    lo, _, hi = a["endpoint"]["interval"]
    wl, _, wh = b["wall"]["interval"]
    if wl > 1:
        return "STOP transfer harm"
    if lo >= 1:
        return "STOP local saving ruled out"
    if hi >= 1:
        return "UNRESOLVED local premise"
    if wh >= 1 or b["rss"]["interval"][2] > 1.05:
        return "LOCAL only"
    return "ADVANCE to separate adoption evaluation"


def read(out: Path, head: str, is_i9: bool):
    """Validate the identity and both raw comparison grids, then apply the rule."""
    need(re.fullmatch("[0-9a-f]{40}", head), "head")
    a = load(out / "attempt.json")
    need(a["physical"] is is_i9 and a["binaries_rechecked"] is True, "mode")
    need(positive(a["elapsed"]) and a["elapsed"] < 890, "duration")
    git = a["checkout"]
    need(git["head"] == head and git["performance_fingerprint"] == build.PERFORMANCE, "pin")
    need(not is_i9 or git["dirty"] is False, "dirty checkout")
    identity = load(out / "build.json")
    need(identity["source"] == stage.BASE and identity["dependencies"] == stage.PINS, "source")
    need(identity["rustc"].startswith("rustc 1.99.1 "), "compiler")
    binaries = identity["executables"]
    need(
        set(binaries) == set(ALL) | {"dispatch"} and len(set(binaries.values())) == 5, "executables"
    )
    need(all(re.fullmatch("[0-9a-f]{64}", v) for v in binaries.values()), "digest")
    for name in ALL:
        s = load(out / f"stress-{name}.json")
        need(
            s["stdout"] == "checked 132 reader/error cases\n"
            and s["rc"] == 0
            and not s["timed_out"],
            "errors",
        )
    host = load(out / "host.json")
    need(host["require_i9"] is is_i9, "host identity")
    cores = ideal.parse_lscpu_e((out / "lscpu-e.txt").read_text())
    allowed = set(host["cpus_allowed"])
    if is_i9:
        need("i9-10900K" in (out / "lscpu.txt").read_text(), "machine")
        need(len(cores) == 10 and len(allowed) == 20 and set(sum(cores, [])) == allowed, "cpus")
        need(host["cpu_quota"]["state"] != "limited", "quota")
    cores = [sorted(set(c) & allowed) for c in cores if set(c) & allowed]
    result = {}
    for i, name in enumerate(stage.NAMES):
        d = out / name
        p = load(d / "plan.json")
        need(p == stage.plan(i, is_i9, p["corpus_path"], cores), "plan")
        summary = load(d / "summary.json")
        need(
            summary["failed"] == 0
            and summary["total"] == 2 * p["rounds"]
            and summary["rounds"] == p["rounds"],
            "incomplete",
        )
        rows = [json.loads(x) for x in (d / "raw_runs.jsonl").read_text().splitlines()]
        result[name] = analyse(rows, i, is_i9)
    result["decision"] = (
        decide(result["single"], result["transfer"]) if is_i9 else "VM REHEARSAL ONLY"
    )
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("dir", type=Path)
    parser.add_argument("--expect-head", required=True)
    parser.add_argument("--vm", action="store_true")
    args = parser.parse_args()
    data = read(args.dir, args.expect_head, not args.vm)
    if (args.dir / "score.json").exists():
        need(load(args.dir / "score.json") == data, "score changed")
    print(json.dumps(data, indent=2))
