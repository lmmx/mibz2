"""Fail-closed paired i9 qualification, separate from the VM screen."""

import hashlib
import json
import re
import sys
from collections import defaultdict
from itertools import permutations
from math import exp, isfinite, log
from pathlib import Path
from statistics import mean, median, stdev

HERE = Path(__file__).resolve().parent
MANIFEST = "8f0f8c517ccaa2ef17aaa003d1e30fc0d176219e89e25b0fea048cff6b6a9f07"
SOURCES = "55f397f7cf6d319fbe14ae02f3f122b8ef0b0668d28645b9198beedd9d07ad1d"
INPUTS = json.loads((HERE / "manifest.json").read_text())
ARMS = ("base", "ring", "coverage", "ring+coverage")
LAYOUTS = ("default", "jcc32")
GUARDS = (
    "x1",
    "d1200",
    "h06",
    "text",
    "records",
    "runs",
    "random",
    "onebyte",
    "pattern",
    "boundary",
    "decoy",
    "mixed",
    "stair",
    "events",
    "lead",
    "alerts",
    "trail",
)
IMC = ("x4", "trail")
# Student 97.5th percentiles at 11, 23 and 47 degrees of freedom, rounded up.
T = {12: 2.201, 24: 2.069, 48: 2.012}


def require(ok, why):
    """Reject incomplete or invalid evidence."""
    if not ok:
        raise ValueError(why)


def gate_plan():
    """Yield mandatory direct checks and paired memory measurements."""
    for layout in LAYOUTS:
        for name in ("x4", *GUARDS):
            for a in ARMS:
                yield "admitted", layout, name, 0, a
    for i in range(12):
        for name in IMC:
            turn = i % len(ARMS)
            order = ARMS[turn:] + ARMS[:turn]
            for a in order[:: 1 if (i // len(ARMS)) % 2 else -1]:
                yield "imc", "default", name, i, a


def timing_plan(cells):
    """Balance surviving arms through permutations of the call order."""
    active = ["base"] + [a for a in ARMS[1:] if not gate(cells, a)[0]]
    if len(active) == 1:
        return
    orders = list(permutations(active))
    for i in range(48):
        for j, name in enumerate(("x4", *GUARDS)):
            if name != "x4" and i % 2:
                continue
            r = i if name == "x4" else i // 2
            for layout in LAYOUTS[:: 1 if (i + j + r // 2) % 2 else -1]:
                for a in orders[(r + 7 * j + LAYOUTS.index(layout) * 11) % len(orders)]:
                    yield "public", layout, name, r, a


def bounds(xs, ratio=False):
    """Return mean and two-sided limits on the original or ratio scale."""
    values = list(map(log, xs)) if ratio else xs
    m = mean(values)
    h = T[len(xs)] * stdev(values) / len(xs) ** 0.5
    return [(exp(v) if ratio else v) for v in (m, m - h, m + h)]


def imc(lines):
    """Decode one complete enabled pair of controller events into bytes."""
    units = {"B": 1, "KiB": 1024, "MiB": 2**20, "GiB": 2**30, "KB": 1000, "MB": 10**6, "GB": 10**9}
    fields = {}
    for line in lines:
        if not line.strip() or line.startswith("#"):
            continue
        p = [part.strip() for part in line.strip().split(",")]
        require(len(p) >= 5 and p[1] in units, "invalid perf line or unit")
        key = p[2].strip()
        require(
            key in ("uncore_imc/data_reads/", "uncore_imc/data_writes/") and key not in fields,
            "missing or duplicate IMC event",
        )
        n = float(p[0]) * units[p[1]]
        require(
            isfinite(n)
            and n > 0
            and 99 <= float(p[4]) <= 100
            and isfinite(float(p[3]))
            and float(p[3]) > 0,
            "dead or multiplexed counter",
        )
        fields[key] = n
    require(len(fields) == 2, "incomplete IMC")
    return [fields["uncore_imc/data_" + d + "/"] for d in ("reads", "writes")]


def plan(cells, gate_only):
    """Derive the timing schedule only after validating all gate records."""
    yield from gate_plan()
    if not gate_only:
        yield from timing_plan(cells)


def validate(row, key, bins):
    """Check a single receipt at collection time and again during replay."""
    phase, l, n, i, a = key
    for field in ("workers", "len", "cap", "major", "ut", "st"):
        require(type(row[field]) == int and row[field] >= 0, field)
    require(type(row["key"][3]) == int and row["key"] == list(key), "wrong order or duplicate")
    require(
        row["sha"] == INPUTS[n][0] and row["len"] == INPUTS[n][2] and row["cap"] == row["len"],
        "input/output mismatch",
    )
    sig = row["binary"]
    require(
        re.fullmatch("[a-f0-9]{64}", sig) and bins.setdefault((l, a), sig) == sig,
        "binary mismatch",
    )
    for field in ("ns", "peak", "faults", "free"):
        require(type(row[field]) == int and row[field] > 0, field)
    require(row["major"] == 0 and row["verified"] is True, "fault or validation")
    if phase == "admitted":
        require(
            1 <= row["workers"] <= 10
            and (n not in ("x4", "d1200", "trail", "x1") or row["workers"] == 10),
            "route refused",
        )
    else:
        require(row["workers"] == 0, "not public")
    require((phase == "imc") == ("perf" in row), "unexpected counter route")
    if phase == "imc":
        row["reads"], row["writes"] = imc(row["perf"])
        row["traffic"] = row["reads"] + row["writes"]


def read(path, gate_only=False, expected=None):
    """Validate every identity, route, ordering and metric before scoring."""
    rows = [json.loads(l) for l in path.read_text().splitlines()]
    cells = defaultdict(dict)
    bins = {} if expected is None else dict(expected)
    for key, row in zip(plan(cells, gate_only), rows, strict=True):
        phase, l, n, i, a = key
        validate(row, key, bins)
        cells[phase, l, n, i][a] = row
    require(len(set(bins.values())) == len(ARMS) * 2, "aliased binaries")
    return cells


def gate(cells, arm):
    """Test the traffic and fault predictions independently of elapsed time."""
    stops = []
    out = {}
    tape = "ring" in arm
    growth = "coverage" in arm
    for name in IMC:
        data = [cells["imc", "default", name, i] for i in range(12)]
        delta = {
            k: bounds([r[arm][k] - r["base"][k] for r in data])
            for k in ("reads", "writes", "traffic", "faults")
        }
        out["imc_" + name] = delta
        if (
            tape
            and name == "x4"
            and not (
                delta["reads"][2] < 0
                and delta["traffic"][0] <= -32e6
                and delta["faults"][0] <= -750
            )
        ):
            stops.append("x4 traffic or faults")
        if (
            growth
            and name == "trail"
            and not (delta["traffic"][2] < 0 and delta["faults"][0] <= -4096)
        ):
            stops.append("trail traffic or faults")
    return stops, out


def verdict(cells, arm):
    """Apply the guard and paired timing rules without ranking multiple winners."""
    stops, out = gate(cells, arm)
    if stops:
        return dict(verdict="STOP_AT_GATE", reasons=stops, metrics=out)
    tape = "ring" in arm
    growth = "coverage" in arm
    for n in ("x4", *GUARDS):
        count = 48 if n == "x4" else 24
        paired = [[cells["public", l, n, i] for l in LAYOUTS] for i in range(count)]

        def ratios(key):
            return [[d[arm][key] / d["base"][key] for d in pair] for pair in paired]

        times = ratios("ns")
        layouts = [bounds(col, True) for col in zip(*times)]
        pooled = bounds([(a * b) ** 0.5 for a, b in times], True)
        peak = max(median(col) for col in zip(*ratios("peak")))
        out[n] = {
            "wall": pooled,
            "layouts": layouts,
            "peak": peak,
            "drop": median(v for pair in ratios("free") for v in pair),
            "faults": median(v for pair in ratios("faults") for v in pair),
        }
        if peak > 1.05 or (pooled[1] > 1 and pooled[0] > 1.015):
            stops.append(n + " guard")
        if (tape and n == "x4") or (growth and n == "trail"):
            if (
                pooled[2] >= 1
                or pooled[0] > (0.99 if n == "x4" else 0.98)
                or any(m[0] >= 1 for m in layouts)
            ):
                stops.append(n + " paid gain")
    return dict(verdict="STOP" if stops else "REVIEW", reasons=stops, metrics=out)


def evidence(path):
    """Bind the score to the archived methods, host, executable and audit evidence."""
    run = path.parent
    folder = run.parent
    host = json.loads((run / "machine.json").read_text())
    require(host["mode"] == "i9" and "i9-10900K" in host["cpu"], "wrong host")
    require(
        host["pages"] == 4096 and "[madvise]" in host["thp"] and len(set(host["affinity"])) == 20,
        "memory or affinity",
    )
    for name, digest in [("manifest.json", MANIFEST), ("sources.json", SOURCES)]:
        require(hashlib.sha256((folder / name).read_bytes()).hexdigest() == digest, "wrong " + name)
    require(re.fullmatch("[a-f0-9]{40}", (folder / "commit.txt").read_text().strip()), "commit")
    require(
        "commit-hash: 58cf8f9c35b355199727627d07ae34a4e2846d67"
        in (folder / "rustc.txt").read_text(),
        "wrong compiler",
    )
    expected = [
        x
        for a in ARMS
        for l in LAYOUTS
        for x in (f"{a} {l}", "233 cases, 220 errors, 13 direct successes")
    ]
    require((run / "audit.txt").read_text().splitlines() == expected, "bad audit")
    files = {}
    for line in (folder / "binaries.sha256").read_text().splitlines():
        sig, name = line.split()
        require(re.fullmatch("[a-f0-9]{64}", sig) and name not in files, "bad executable record")
        files[name] = sig
    require(
        set(files)
        == {f"{a}/{l}/{k}" for a in ARMS for l in LAYOUTS for k in ("transfer", "transfer_audit")}
        and len(set(files.values())) == len(files),
        "missing or aliased executable",
    )
    return {(l, a): files[f"{a}/{l}/transfer"] for a in ARMS for l in LAYOUTS}


def replay(path):
    """Score an archived physical attempt only."""
    cells = read(path, expected=evidence(path))
    return {a: verdict(cells, a) for a in ARMS[1:]}


if __name__ == "__main__":
    print(json.dumps(replay(Path(sys.argv[1])), indent=2, allow_nan=False))
