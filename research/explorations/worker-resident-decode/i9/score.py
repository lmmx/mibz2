#!/usr/bin/env python3
"""Score a bench-worker-resident-decode-i9 bundle: python3 score.py RUN_DIR [REPS]

Per (build, arm, consumer, threads, rep): the repeat calls (1..CALLS-1) of the CALLS-call
process give wall, CPU, minor faults and the drain's counts (medians); core counters and
memory-controller bytes per repeat call are (CALLS-call - 1-call) / (CALLS-1), the
memory-controller bytes less the idle rate (idle.imc) over the extra calls' wall. Cells take the
median over reps; ratios are paired within a rep, then the median over reps.

The frozen rule (README.md beside this file), the claim's: per consumer, KEEP if resident
(`res:2`) / decode-then-consume (`base`) wall at 10 workers is at most 0.915 in both builds,
else that consumer FAILS; the claim is KILLED if no consumer is kept. A consumer that failed at
the VM stage (iteration 4: `none` and `tok`, ../README.md "Verdicts") is reported but can never
be kept here. VOID if any planned cell
is missing or failed. Everything else is reported.
"""

import json
import math
import re
import statistics
import sys
from collections import defaultdict
from pathlib import Path

FLOOR = 0.915
ARMS = ["base", "lent", "resw2", "resw4", "resw0", "resofw2"]
CONSUMERS = ["none", "hash", "nl", "tok"]
BUILDS = ["default", "jcc32"]
THREADS = [1, 4, 7, 10]
REPS = 3
# consumers already failed at the VM stage (early kill): reported, never kept
VM_FAILED = {"none", "tok"}
BYTES = 838_800_784
UNIT = {"": 1.0, "B": 1.0, "KiB": 1024.0, "MiB": 1024.0**2, "GiB": 1024.0**3, "msec": 1.0}
MULTIPLEXED = []


def perf(path: Path) -> dict:
    out = {}
    if not path.exists():
        return out
    for line in path.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        f = line.split(",")
        if len(f) < 3 or f[0].startswith("<"):
            continue
        try:
            v = float(f[0])
        except ValueError:
            continue
        scale = UNIT.get(f[1], 1.0)
        if "data_" in f[2] and f[1] == "":
            scale = 64.0  # memory-controller counts without a scale are 64-byte lines
        out[f[2]] = v * scale
        if len(f) >= 5:
            try:
                if float(f[4]) < 99.9:
                    MULTIPLEXED.append(f"{path.name}:{f[2]} {f[4]}%")
            except ValueError:
                pass
    return out


def main() -> None:
    run = Path(sys.argv[1])
    reps = int(sys.argv[2]) if len(sys.argv) > 2 else REPS
    cells = run / "cells"
    names = sorted(p.name for p in cells.glob("*.jsonl"))
    if not names:
        print("OUTCOME VOID: no cells")
        return
    calls = max(int(re.search(r"-c(\d+)\.jsonl$", n).group(1)) for n in names)
    idle = perf(cells / "idle.imc")
    idle_rate = sum(v for k, v in idle.items() if "data_" in k) / 5.0 if idle else 0.0
    print(f"idle memory-controller rate: {idle_rate / 1e9:.3f} GB/s (subtracted over the extra calls' wall)")
    rows = defaultdict(dict)
    bad = []
    for n in names:
        m = re.match(r"(\w+)-(\w+)-(\w+)-t(\d+)-r(\d+)-c(\d+)\.jsonl$", n)
        if not m:
            bad.append(n)
            continue
        b, a, c, t, r, k = m.group(1), m.group(2), m.group(3), int(m.group(4)), int(m.group(5)), int(m.group(6))
        js = [json.loads(x) for x in (cells / n).read_text().splitlines() if x.strip()]
        if len(js) != k or not all(j["ok"] for j in js):
            bad.append(n)
            continue
        if k != calls:
            continue
        rep = js[1:]
        med = lambda f: statistics.median(f(j) for j in rep)
        drained = lambda j: j["by_owner"] + j["by_other"] + j["by_caller"]
        d = {
            "wall": med(lambda j: j["wall_ms"]),
            "cpu": med(lambda j: j["user_ms"] + j["sys_ms"]),
            "sys": med(lambda j: j["sys_ms"]),
            "flt": med(lambda j: j["minflt"]),
            "owner": med(lambda j: j["by_owner"] / drained(j) if drained(j) else float("nan")),
        }
        stem = n[: -len(f"-c{calls}.jsonl")]
        p6, p1 = perf(cells / f"{stem}-c{calls}.perf"), perf(cells / f"{stem}-c1.perf")
        i6, i1 = perf(cells / f"{stem}-c{calls}.imc"), perf(cells / f"{stem}-c1.imc")
        for key in ("llc_miss", "llc_ref", "load_l3_miss", "instructions", "cycles"):
            if key in p6 and key in p1:
                d[key] = (p6[key] - p1[key]) / (calls - 1)
        imc = [x for x in i6 if "data_" in x]
        if imc and all(x in i1 for x in imc):
            extra_s = sum(j["wall_ms"] for j in rep) / 1e3
            d["imc"] = (sum(i6[x] - i1[x] for x in imc) - idle_rate * extra_s) / (calls - 1)
        rows[(b, a, c, t)][r] = d
    missing = [f"{b}-{a}-{c}-t{t}" for b in BUILDS for a in ARMS for c in CONSUMERS for t in THREADS
               if len(rows.get((b, a, c, t), {})) != reps]
    # the 1-call processes too: each planned one present (a failed one is already in `bad`)
    missing += [f"{b}-{a}-{c}-t{t}-r{r}-c1" for b in BUILDS for a in ARMS for c in CONSUMERS for t in THREADS
                for r in range(1, reps + 1) if not (cells / f"{b}-{a}-{c}-t{t}-r{r}-c1.jsonl").exists()]
    if bad or missing:
        print(f"OUTCOME VOID: failed {bad[:10]}, incomplete {missing[:10]} ({len(bad)} failed, {len(missing)} incomplete)")
        return
    if MULTIPLEXED:
        print(f"warning: events counted less than all the time: {MULTIPLEXED[:10]} ({len(MULTIPLEXED)} in all)")

    def cell(b, a, c, t, k):
        v = [d[k] for d in rows.get((b, a, c, t), {}).values() if k in d and not math.isnan(d[k])]
        return statistics.median(v) if v else float("nan")

    def ratio(b, a1, a2, c, t, k="wall"):
        r1, r2 = rows.get((b, a1, c, t), {}), rows.get((b, a2, c, t), {})
        v = [r1[r][k] / r2[r][k] for r in r1 if r in r2 and k in r1[r] and k in r2[r]]
        return statistics.median(v) if v else float("nan")

    print("build  arm      consumer T  wall_ms  GB/s   cpu_ms  sys_ms  faults  owner  Ir/B   LLCmiss/KB  IMC B/B")
    for b in BUILDS:
        for c in CONSUMERS:
            for a in ARMS:
                for t in THREADS:
                    g = lambda k: cell(b, a, c, t, k)
                    print(f"{b:6} {a:8} {c:8} {t:2} {g('wall'):8.1f} {BYTES / g('wall') / 1e6:6.2f} {g('cpu'):8.1f} {g('sys'):7.1f}"
                          f" {g('flt'):7.0f} {g('owner'):6.3f} {g('instructions') / BYTES:6.2f} {g('llc_miss') / BYTES * 1024:11.2f} {g('imc') / BYTES:8.3f}")
    print()
    print("paired wall ratios against decode-then-consume (`base`), median over reps")
    for b in BUILDS:
        for c in CONSUMERS:
            for t in THREADS:
                print(f"{b:6} {c:4} T{t:<2} " + "  ".join(f"{a}/base {ratio(b, a, 'base', c, t):.4f}" for a in ARMS[1:]))
    print()
    print("scaling efficiency (throughput at T / (T x throughput at 1))")
    for b in BUILDS:
        for c in CONSUMERS:
            for a in ("base", "resw2", "lent"):
                one = 1 / cell(b, a, c, 1, "wall")
                print(f"{b:6} {c:4} {a:6} " + " ".join(f"T{t}:{(1 / cell(b, a, c, t, 'wall')) / (t * one):.3f}" for t in THREADS))
    print()
    print("memory-controller bytes per output byte at 10 workers (prediction: resident <= 0.5, base >= 1.5)")
    for b in BUILDS:
        for c in CONSUMERS:
            print(f"{b:6} {c:4} res {cell(b, 'resw2', c, 10, 'imc') / BYTES:.3f}  base {cell(b, 'base', c, 10, 'imc') / BYTES:.3f}")
    print()
    kept, failed = [], []
    for c in CONSUMERS:
        v = {b: ratio(b, "resw2", "base", c, 10) for b in BUILDS}
        ok = all(x <= FLOOR for x in v.values()) and not any(math.isnan(x) for x in v.values())
        note = " [failed at the VM stage]" if c in VM_FAILED else ""
        (kept if ok and c not in VM_FAILED else failed).append(f"{c} ({', '.join(f'{b} {x:.4f}' for b, x in v.items())}){note}")
    print(f"consumers kept: {kept}; failed: {failed}")
    print(f"OUTCOME {'KEEP' if kept else 'KILL'}: resident/decode-then-consume wall at 10 workers (rule <= {FLOOR} in both builds, per consumer): kept {len(kept)} of {len(CONSUMERS)}: " + "; ".join(kept + failed))


if __name__ == "__main__":
    main()
