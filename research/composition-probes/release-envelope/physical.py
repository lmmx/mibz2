"""Paid worker/credit interaction. Run from the repository root."""

import bz2
import gzip
import importlib.util
import json
import os
import random
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median

import build
from cuts import N, prices, schedule

spec = importlib.util.spec_from_file_location("sentinel", build.OLD / "physical.py")
old = importlib.util.module_from_spec(spec)
spec.loader.exec_module(old)
require = old.require
CELLS = ("C32", "T32", "C8", "T8")
SOURCE = Path("corpora/wikidata.bz2")


def plan(smoke=False):
    rng = random.Random(121243)
    for binary in ("paid", "ledger"):
        for cell in CELLS:
            yield binary, 0, cell
    for group in range(4):
        labels = list(CELLS)
        rng.shuffle(labels)
        for j, order in enumerate(("0132", "1203", "2310", "3021")):
            if smoke and (j or group in (1, 2)):
                continue
            for k in order:
                yield ("paid" if group < 3 else "ledger"), 4 * group + j + 1, labels[int(k)]


def validate(row, arm):
    binary, rnd, cell = arm
    require(
        (row["binary"], row["round"], row["mode"], row["route"])
        == (binary, rnd, cell[0], cell[1:]),
        "schedule",
    )
    require(row["window"] == int(cell[1:]), "window")
    require((row["workers"], row["lazy"], row["calls"]) == (8, "true", 932), "route")
    require(
        (row["bytes"], row["blocks"], row["fold"]) == (838800784, 1724, 2207528678264994632),
        "parity",
    )
    expected = (932, 106270324, True) if cell[0] == "T" else (0, 0, False)
    require(
        row["capacity"] >= 0 and (row["tours"], row["visits"], row["capacity"] > 0) == expected,
        "tour engagement",
    )
    require(0 < row["ms"] < 180000 and row["ticks"] > 0 and row["hwm"] > 0, "sample")


def ledger(lines, width):
    threads = defaultdict(list)
    spans = defaultdict(list)
    for line in lines:
        name, kind, place, ns, cpu, wait = line.split()
        mark = (int(ns), kind, int(place), int(cpu), int(wait))
        rows = threads[name]
        require(not rows or rows[-1][0] <= mark[0], "clock")
        rows.append(mark)
        spans[kind].append(mark)
    names = {"main", "mibz2-scan"} | {f"mibz2-{i}" for i in range(8)}
    require(set(threads) == names, "threads")
    result = {}
    for role, group in (
        ("scan", ["mibz2-scan"]),
        ("reader", ["main"]),
        ("workers", sorted(names - {"main", "mibz2-scan"})),
    ):
        for field, col in (("cpu", 3), ("runnable", 4)):
            total = 0
            for name in group:
                a, b = threads[name][0], threads[name][-1]
                require(a[1] == "ThreadStart" and b[1] == "ThreadEnd", "endpoints")
                require(0 <= a[col] <= b[col] < 2**64 - 1, "missing counter")
                total += b[col] - a[col]
            result[role + "_" + field] = total / 1e6
    s, d, c, actual = prices({"timeline": [{"marks": v} for v in threads.values()]}, width)
    lo, hi = schedule(s, d, c, width)
    require(all(x <= y for x, y in zip(lo, actual, strict=True)), "prefix bound")
    start, got, take = (spans[k] for k in ("SlotWait", "SlotGot", "Taken"))
    require(len(start) == len(got) == N + 1 and len(take) == N, "counts")
    forced = total = 0
    for i in range(N):
        require(take[i][2] == i and start[i][0] <= got[i][0], "slot order")
        total += got[i][0] - start[i][0]
        if i >= width:
            ready = take[i - width][0]
            require(ready <= got[i][0], "early credit")
            forced += max(0, ready - start[i][0])
    return dict(
        result,
        forced=forced / 1e6,
        slot=total / 1e6,
        scan=sum(s) / 1e6,
        decode=sum(d) / 1e6,
        turn=sum(c) / 1e6,
        lower=lo[-1] / 1e6,
        fifo=hi[-1] / 1e6,
    )


def run(out, smoke):
    out.mkdir(exist_ok=True, parents=True)
    data = SOURCE.read_bytes()
    require(old.sha(data) == old.INPUT, "input")
    raw = bz2.decompress(data)
    require(old.sha(raw) == old.RAW, "raw")
    build.build()
    binaries = ("paid", "ledger")
    host = dict(
        smoke=smoke,
        input=old.INPUT,
        raw=old.RAW,
        pin=old.call("git", "rev-parse", "HEAD"),
        dirty=old.call("git", "status", "--porcelain", "--untracked-files=no"),
        rust=old.call("rustc", "-vV"),
        cpus=sorted(os.sched_getaffinity(0)),
        tick_hz=os.sysconf("SC_CLK_TCK"),
    )
    for name in (*binaries, "paired", "stock"):
        host[name] = old.sha((build.BASE / name).read_bytes())
    for name, key in (("vendor", "vendor_id"), ("model", "model name")):
        host[name] = next(
            x.split(":", 1)[1].strip()
            for x in Path("/proc/cpuinfo").read_text().splitlines()
            if x.startswith(key)
        )
    if not smoke:
        old.check_host(host)
    (out / "host.json").write_text(json.dumps(host, indent=2) + "\n")
    ref = build.BASE / "credit.raw"
    ref.write_bytes(raw)
    del raw, data
    with (out / "rows.jsonl").open("x") as f:
        for binary, rnd, cell in plan(smoke):
            trace = out / f"{rnd}-{cell}"
            record = binary == "ledger" and rnd > 0
            temp = old.temperature()
            line = old.call(
                build.BASE / binary,
                cell[0],
                cell[1:],
                SOURCE,
                ref if not rnd else "-",
                trace if record else "-",
            )
            row = dict(zip(old.FIELDS, line.split("\t"), strict=True))
            for key in set(row) - {"mode", "route", "lazy", "ms"}:
                row[key] = int(row[key])
            row.update(binary=binary, round=rnd, before=temp, ms=float(row["ms"]))
            validate(row, (binary, rnd, cell))
            print(json.dumps(row), file=f, flush=True)
            if record:
                trace.with_suffix(".gz").write_bytes(gzip.compress(trace.read_bytes(), mtime=0))
                trace.unlink()
    ref.unlink()
    if smoke:
        for cell in CELLS:
            with gzip.open(out / f"13-{cell}.gz", "rt") as lines:
                ledger(lines, int(cell[1:]))
        print("SMOKE ONLY. All checks passed.")
    else:
        report = score(out)
        (out / "outcome.txt").write_text(report + "\n")
        print(report)


def band(xs):
    vals = sorted(xs)
    return [median(vals), vals[2], vals[9]]


def contrast(rows, key):
    def gain(width):
        return [rnd["C" + width][key] - rnd["T" + width][key] for rnd in rows]

    a, b = gain("8"), gain("32")
    return a, b, [x - y for x, y in zip(a, b, strict=True)]


def verdict(rows):
    a, b, interaction = map(band, contrast(rows, "ms"))
    cpu8, cpu32, _ = map(band, contrast(rows, "cpu_ms"))
    if interaction[0] >= 5 and interaction[1] > 0 and a[1] > 0:
        status = "supported"
    elif interaction[2] < 5:
        status = "unsupported"
    else:
        status = "unresolved"
    return dict(
        g8=a,
        g32=b,
        interaction=interaction,
        cpu8=cpu8,
        cpu32=cpu32,
        exposure=status,
        transport=cpu32[0] >= 60 and b[0] < 5,
    )


def medians(rows, fields):
    return {cell: {k: median(r[cell][k] for r in rows) for k in fields} for cell in CELLS}


def score(out):
    h = json.loads((out / "host.json").read_text())
    old.check_host(h)
    require((out / "commit.txt").read_text().strip() == h["pin"], "pin")
    require(
        set(h["cpus"]) == set(range(20))
        and h["paid"] != h["ledger"]
        and all(len(h[k]) == 64 for k in ("paid", "ledger")),
        "binary or cpu mismatch",
    )
    runs = [{} for _ in range(16)]
    data = (out / "rows.jsonl").read_text().splitlines()
    for line, arm in zip(data, plan(), strict=True):
        row = json.loads(line)
        validate(row, arm)
        binary, rnd, cell = arm
        if rnd:
            require(0 < row["before"] < 120, "temperature sensor")
            row["cpu_ms"] = row["ticks"] * 1000 / h["tick_hz"]
            runs[rnd - 1][cell] = row
    paid, traced = runs[:12], runs[12:]
    summary = medians(paid, ["ms", "cpu_ms", "before", "hwm", "capacity"])
    temps = [v["before"] for v in summary.values()]
    require(max(temps) - min(temps) <= 5, "temperature imbalance")
    for values in summary.values():
        values["over_target_ms"] = values["ms"] - 83.8801
    result = dict(pin=h["pin"], median=summary, **verdict(paid))
    ratios = {c: median(r[c]["ms"] for r in traced) / summary[c]["ms"] for c in CELLS}
    result["trace_ratios"] = ratios
    result["credit_mediation"] = "withheld"
    if all(0.90 <= x <= 1.10 for x in ratios.values()):
        try:
            for i, rnd in enumerate(traced, 13):
                for cell in CELLS:
                    with gzip.open(out / f"{i}-{cell}.gz", "rt") as lines:
                        details = ledger(lines, int(cell[1:]))
                    rnd[cell].update(details)
        except (OSError, EOFError, ValueError, IndexError, KeyError, TypeError) as exc:
            result["trace_error"] = str(exc)
        else:
            result["trace"] = medians(traced, list(details))
            g = median(contrast(traced, "ms")[0])
            f = median(contrast(traced, "forced")[0])
            excess = median(r["C8"]["forced"] - r["C32"]["forced"] for r in traced)
            result.update(
                traced_g8=g,
                forced_gain=f,
                forced_excess=excess,
                credit_mediation=result["exposure"] == "supported"
                and f > g / 2 > 0
                and excess >= 10,
            )
    return json.dumps(result, sort_keys=True, allow_nan=False)


if __name__ == "__main__":
    cmd, folder = sys.argv[1:]
    require(cmd in ("smoke", "run", "score"), "command")
    if cmd == "score":
        print(score(Path(folder)))
    else:
        run(Path(folder), cmd == "smoke")
